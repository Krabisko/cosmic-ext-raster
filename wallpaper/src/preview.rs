//! `--preview`: pictures and clips without a window.

use crate::gpu::{Gpu, instance};
use crate::metrics::{Gpu as Card, HISTORY, Memory, Metrics, Reader};
use crate::painter::{Data, Painter, Size};
use crate::steam::Game;
use crate::times::Season;
use crate::weather::{Place, Weather};
use crate::world::{COMET, LENS, OWN, SUPERNOVA};
use crate::worker::State;
use raster_common::Config;
use chrono::{DateTime, Local, Timelike};
use std::io::Write;
use std::process::{Command, Stdio};

pub fn run(out: &str, args: &[String]) -> Result<(), String> {
    let mut config = Config::load()?;
    let state = State::load();
    let mut now = Local::now();
    let (mut size, mut seconds, mut fps, mut crf, mut at) = ((1920, 1080), 6.0, 30.0, 21.0, 20.0);
    let (mut code, mut temp, mut wind) = (None, 8.0, 14.0);
    let mut sample = false;
    let mut second = None;
    let mut cursor: Option<[f32; 2]> = None;
    let mut event: Option<usize> = None;
    let game = state.seen.map(|s| Game { appid: s.appid, name: s.name, running: false });
    let mut data = Data { game, weather: state.weather.filter(|w| w.place.query == config.city), profile: Some("performance".into()), ..Data::default() };

    let mut args = args.iter();
    while let Some(key) = args.next() {
        if key == "--sample" {
            sample = true;
            continue;
        }
        let value = args.next().ok_or_else(|| format!("{key} needs a value"))?;
        let number = || value.parse::<f64>().map_err(|_| format!("{key} needs a number, not {value}"));
        match key.as_str() {
            "--scene" => {
                config.game_sync = false;
                config.scene = value.clone();
            }
            "--set" => {
                let (key, new) = value.split_once('=').ok_or("--set needs KEY=VALUE")?;
                let line = if matches!(new, "true" | "false") || new.parse::<f64>().is_ok_and(f64::is_finite) { value.clone() } else { format!("{key} = {new:?}") };
                // The settings in use, with this line on top.
                let mut text: toml_edit::DocumentMut = config.apply("").and_then(|t| t.parse()).map_err(|e| e.to_string())?;
                let new: toml_edit::DocumentMut = line.parse().map_err(|_| format!("--set {value}: not a setting"))?;
                if text.get(key).is_none() {
                    return Err(format!("--set: there is no setting {key}"));
                }
                text[key] = new[key].clone();
                config = Config::parse(&text.to_string()).map_err(|e| e.to_string())?;
            }
            "--hour" => {
                let h = number()?.rem_euclid(24.0);
                now = now.with_hour(h as u32).and_then(|t| t.with_minute((h.fract() * 60.0) as u32)).ok_or("--hour: no such time today")?;
            }
            "--season" => data.season = Some(Season::ALL.into_iter().find(|s| s.name() == value).ok_or("--season: winter, spring, summer or autumn")?),
            "--weather" => code = Some(number()? as i64),
            "--temp" => temp = number()?,
            "--wind" => wind = number()?,
            "--game" => data.game = Some(Game { appid: String::new(), name: value.clone(), running: true }),
            "--profile" => data.profile = Some(value.clone()),
            "--second" => second = Some(number()?.clamp(0.0, 59.999)),
            "--at" => at = number()?,
            "--event" => {
                let (kind, key) = match value.as_str() {
                    "comet" => (COMET, "animate_comet"),
                    "supernova" => (SUPERNOVA, "animate_supernova"),
                    "lens" => (LENS, "animate_lens"),
                    "own" => (OWN, ""),
                    _ => return Err("--event: comet, supernova, lens or own".into()),
                };
                event = Some(kind);
                config.on.set(key, true);
            }
            "--cursor" => {
                let place = value.split_once(',').and_then(|(x, y)| Some([x.parse().ok()?, y.parse().ok()?]));
                cursor = Some(place.ok_or("--cursor needs X,Y from 0 to 1, for example 0.5,0.45")?);
            }
            "--seconds" => seconds = number()?,
            "--fps" => fps = number()?.clamp(1.0, 120.0),
            "--crf" => crf = number()?,
            "--size" => {
                size = value.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))).ok_or("--size needs WxH, for example 2560x1440")?;
                if !(320..=7680).contains(&size.0) || !(180..=4320).contains(&size.1) {
                    return Err("--size: from 320x180 to 7680x4320".into());
                }
            }
            _ => return Err(format!("unknown option {key}; see --help")),
        }
    }
    // a still picture shows settled digits, not a change half way
    let s = second.unwrap_or(if out.ends_with(".mp4") { f64::from(now.second()) } else { f64::from(now.second().max(2)) });
    now = now.with_second(s as u32).and_then(|t| t.with_nanosecond((s.fract() * 1e9) as u32)).ok_or("--second: no such time")?;
    // a cursor with nothing that answers it would show nothing: then try the light
    if cursor.is_some() && !config.on.animate_stars {
        config.on.animate_cursor = true;
    }
    if config.scene.ends_with(".txt") || config.scene.contains('/') {
        // a file instead of a name
        if !std::path::Path::new(&config.scene).is_file() {
            return Err(format!("{}: no such file", config.scene));
        }
    } else if raster_common::find_scene(&config.scene).is_none() && !config.game_sync {
        return Err(format!("there is no scene {}; see --list", config.scene));
    }
    if let Some(code) = code {
        let hour = |h: f64| now.with_time(chrono::NaiveTime::MIN).single().map_or(0, |t| t.timestamp()) + (h * 3600.0) as i64;
        let place = Place { query: config.city.clone(), name: "Sampleville".into(), lat: 50.0, lon: 0.0 };
        data.weather = Some(Weather { place, at: now.timestamp(), code, temp, feels: temp - 2.0, wind, sunrise: hour(7.5), sunset: hour(17.0), utc_offset: Some(now.offset().local_minus_utc()) });
    }
    let mut reader = Reader::default();
    data.metrics = Some(if sample {
        made_up(at)
    } else {
        reader.read(&config.on);
        std::thread::sleep(std::time::Duration::from_millis(120));
        reader.read(&config.on)
    });

    let size = Size { width: size.0, height: size.1, logical_height: size.1 };
    let gpu = Gpu::new(instance(), None)?;
    let mut painter = Painter::new(size);
    // a picture shows the event at its height
    painter.force = event.map(|k| (k, if k == SUPERNOVA { 0.17 } else { 0.5 }));
    // The first picture tells the size: it depends on the scene.
    painter.draw(&gpu, &config, &data, now, at, true)?;
    let size = painter.grid;
    if let (Some([x, y]), false) = (cursor, out.ends_with(".mp4")) {
        // one second of swiping that ends at the cursor, so that the picture shows its wake
        for i in 0..=30 {
            let t = at - 1.0 + i as f64 / 30.0;
            painter.cursor = Some([x - 0.3 * (1.0 - i as f32 / 30.0), y]);
            painter.draw(&gpu, &config, &data, now, t, true)?;
        }
    }
    let mut frame = |data: &Data, now: DateTime<Local>, t: f64, mouse: Option<[f32; 2]>, force: Option<(usize, f32)>| -> Result<Vec<u8>, String> {
        painter.cursor = mouse;
        painter.force = force;
        painter.draw(&gpu, &config, data, now, t, true)?;
        gpu.read(painter.sheet.as_ref().unwrap())
    };
    if !out.ends_with(".mp4") {
        // the cursor stays where the swipe ended
        let pixels = frame(&data, now, at, cursor, event.map(|k| (k, if k == SUPERNOVA { 0.17 } else { 0.5 })))?;
        let stride = size.width as i32 * 4;
        let picture = cairo::ImageSurface::create_for_data(pixels, cairo::Format::Rgb24, size.width as i32, size.height as i32, stride);
        let mut file = std::fs::File::create(out).map_err(|e| format!("{out}: {e}"))?;
        // The settings app needs it to let people grab the panel.
        println!("system panel height: {}", painter.system_height);
        return picture.map_err(|e| e.to_string())?.write_to_png(&mut file).map_err(|e| e.to_string());
    }
    let mut ffmpeg = Command::new("ffmpeg")
        .args(["-loglevel", "error", "-y", "-f", "rawvideo", "-pix_fmt", "bgr0", "-s", &format!("{}x{}", size.width, size.height)])
        .args(["-r", &fps.to_string(), "-i", "-", "-pix_fmt", "yuv420p", "-crf", &crf.to_string(), "-movflags", "+faststart", out])
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|e| format!("ffmpeg: {e}"))?;
    let mut pipe = ffmpeg.stdin.take().unwrap();
    for i in 0..(seconds * fps).round() as u64 {
        let passed = i as f64 / fps;
        if sample && i % (fps as u64 / 2).max(1) == 0 {
            data.metrics = Some(made_up(at + passed));
            data.version += 1;
        }
        // circles around the given place, then rests elsewhere so that the disc can settle
        let mouse = cursor.filter(|_| passed < seconds * 0.6).map(|[x, y]| {
            let turn = passed as f32 * 2.5;
            [x + 0.12 * turn.cos(), y + 0.14 * turn.sin()]
        });
        // a clip shows the whole event, squeezed into its length
        let force = event.map(|k| (k, (passed / seconds) as f32));
        let pixels = frame(&data, now + chrono::Duration::milliseconds((passed * 1000.0) as i64), at + passed, mouse, force)?;
        pipe.write_all(&pixels).map_err(|e| format!("ffmpeg: {e}"))?;
    }
    drop(pipe);
    let done = ffmpeg.wait().map_err(|e| e.to_string())?;
    if done.success() { Ok(()) } else { Err("ffmpeg failed".into()) }
}

/// A computer that is always a little busy.
pub fn made_up(t: f64) -> Metrics {
    let wave = |t: f64, seed: f64| (0.5 + 0.28 * (t * 0.9 + seed).sin() + 0.2 * (t * 2.3 + seed * 1.7).sin()).clamp(0.02, 1.0);
    let past = |seed: f64, size: f64| (0..HISTORY).map(|i| wave(t - (HISTORY - 1 - i) as f64 * 0.5, seed) * size).collect::<Vec<_>>();
    let (cpu_past, gpu_past, ram_past) = (past(0.0, 70.0), past(2.0, 90.0), past(4.0, 20.0).iter().map(|v| 30.0 + v).collect::<Vec<_>>());
    Metrics {
        cpu: cpu_past[HISTORY - 1],
        cpu_temp: Some(48.0 + cpu_past[HISTORY - 1] * 0.3),
        cpu_mhz: Some(4600.0 + 900.0 * wave(t, 1.0)),
        waiting: Some(1.0 + 3.0 * wave(t * 0.2, 5.0)),
        cores: (0..16).map(|i| wave(t, i as f64 * 1.9) * 100.0).collect(),
        gpu: Some(Card {
            load: gpu_past[HISTORY - 1],
            temp: Some(46.0 + gpu_past[HISTORY - 1] * 0.25),
            memory: Memory { used: 5.0 + 2.0 * wave(t * 0.3, 7.0), total: 16.0 },
            watts: Some(60.0 + 1.9 * gpu_past[HISTORY - 1]),
            mhz: Some(1500.0 + 1000.0 * wave(t, 2.0)),
            fan: Some(38.0),
        }),
        ram: Memory { used: ram_past[HISTORY - 1] * 0.32, total: 32.0 },
        ram_temp: Some(41.0),
        swap: Memory { used: 0.4, total: 8.0 },
        disk: Some(Memory { used: 412.0, total: 931.0 }),
        disk_read: 90e6 * wave(t, 3.0).powi(3),
        disk_write: 25e6 * wave(t, 8.0).powi(2),
        net_down: 11e6 * wave(t, 6.0).powi(2),
        net_up: 1.4e6 * wave(t, 9.0),
        uptime: 191_520.0 + t,
        cpu_past,
        gpu_past,
        ram_past,
    }
}
