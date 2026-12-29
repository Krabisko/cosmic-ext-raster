//! The moving picture: scene layers, sky, weather and seasons.
//!
//! Everything is a function of the time `t` in seconds, so frames need no history and the
//! animation can pause and resume anywhere. Speeds are in characters per second.
//!
//! `sky` is behind everything, `layers` draws the scene file, `seasons` dresses it,
//! `particles` and `weather` go on top.

mod deep;
mod extras;
mod layers;
mod particles;
mod seasons;
mod sky;
mod weather;

pub use extras::{COMET, Extras, LENS, OWN, SUPERNOVA};
pub use sky::tone;

use crate::canvas::{Canvas, Dice, mix, scale, times};
use crate::scene::{COLS, Cell, Kind, Layer, Rgb, SceneFile, hex, scene_rows};
use crate::times::{Phase, Season, ordinal};
use crate::weather::{Icon, Weather, describe, heaviness};
use chrono::NaiveDate;
use seasons::cover;
use sky::{Cloud, Star, make_cloud};
use weather::overcast;

/// Lit windows: they ignore the tint and shine at night.
fn is_lamp(rgb: Rgb) -> bool {
    rgb[0] > 240.0 && rgb[1] > 200.0 && rgb[2] < 140.0
}

#[derive(Clone)]
pub struct Conditions {
    pub phase: Phase,
    pub season: Season,
    pub weather: Option<Weather>,
    pub day: NaiveDate,
    pub hour: f64,
    /// Sunrise and sunset as hours.
    pub sun: (f64, f64),
    /// Seasonal plants, colours and animals.
    pub seasons: bool,
    pub particles: bool,
    pub pixels: bool,
    /// Light drifting along the arms of a turning disc, 0 = none.
    pub arms: f32,
    /// Seconds from one star flare to the next, 0 = none.
    pub flares: f64,
    /// Strength of the web, the nebulae and the dust behind a turning disc, 0 = none.
    pub deep: [f32; 3],
    /// Two layers: the cursor acts on the disc only, not on what is behind it.
    pub apart: bool,
    pub extra: Extras,
}

/// One scene under given conditions. `frame(canvas, t)` draws it at time t.
pub struct World {
    rows: i32,
    /// How much finer than the usual grid, and the height measured on that one.
    fine: f64,
    tall: f64,
    phase: Phase,
    season: Season,
    seasonal: bool,
    sky: bool,
    birds: bool,
    icon: Icon,
    amount: f32,
    wind: f64,
    tint: Rgb,
    lamps: f32,
    foliage: bool,
    arms: f32,
    flares: f64,
    apart: bool,
    /// Only a scene with a turning disc gets these.
    extra: Extras,
    layers: Vec<Layer>,
    still: Canvas,
    stars: Vec<Star>,
    disc: Vec<Cell>,
    disc_glow: f32,
    /// Middle of the sun, if it is up.
    sun: Option<(f64, f64)>,
    clouds: Vec<Cloud>,
    particles: Vec<(String, [f64; 2])>,
}

impl World {
    pub fn new(rows: usize, file: &SceneFile, now: &Conditions) -> Self {
        let tone = tone(now.phase);
        let cols = file.cols();
        let sky = file.head("sky") != "off";
        let weather = now.weather.as_ref();
        let code = weather.map_or(1, |w| w.code);
        let (icon, _) = describe(code);
        let (count, mut shade, mut cloud_light) = overcast(icon);
        if now.phase == Phase::Night {
            // already dark enough
            (shade, cloud_light) = ((1.0 + shade) / 2.0, (1.0 + cloud_light) / 2.0);
        }
        // Under water and indoors only a hint of the outside light gets through.
        let tint = if file.head("tint") == "off" {
            [1.0; 3]
        } else if file.head("tint") == "weather" {
            [shade; 3]
        } else if sky {
            scale(tone.tint, shade)
        } else {
            tone.tint.map(|v| 0.55 + 0.45 * v * (1.0 + shade) / 2.0)
        };
        let ground = if icon == Icon::Snow { Season::Winter } else { now.season };
        let mild = ground == Season::Winter && icon != Icon::Snow && weather.map_or(0.0, |w| w.temp) > 3.0;
        let mut world = World {
            rows: rows as i32,
            fine: cols as f64 / COLS as f64,
            tall: rows as f64 * COLS as f64 / cols as f64,
            phase: now.phase,
            season: now.season,
            seasonal: now.seasons && file.head("season") != "off",
            sky,
            birds: file.head("birds") != "off",
            icon,
            amount: heaviness(code),
            wind: (0.5 + weather.map_or(10.0, |w| w.wind) / 28.0).clamp(0.5, 2.4),
            tint,
            lamps: tone.lamps,
            foliage: false,
            arms: now.arms,
            flares: now.flares,
            apart: now.apart && file.layers.iter().any(|l| l.kind == Kind::Spin),
            extra: if file.layers.iter().any(|l| l.kind == Kind::Spin) { now.extra } else { Extras::default() },
            layers: vec![],
            still: Canvas::new(rows, cols, now.pixels),
            stars: vec![],
            disc: vec![],
            disc_glow: 0.0,
            sun: None,
            clouds: vec![],
            particles: vec![],
        };
        if now.particles {
            world.particles = file
                .head("particles")
                .split_whitespace()
                .map(|spec| {
                    let (name, place) = spec.split_once('@').unwrap_or((spec, ""));
                    let mut at = place.split(',').filter_map(|v| v.parse().ok());
                    (name.to_owned(), [at.next().unwrap_or(0.0), at.next().unwrap_or(0.0)])
                })
                .collect();
        }

        let shift = rows as i32 - scene_rows(cols) as i32;
        let share = if mild { 0.22 } else { cover(ground).2 }; // mild winter: patches of snow
        for (i, layer) in file.layers.iter().enumerate() {
            let shown = match layer.words.get("when").map(String::as_str) {
                Some("dark") => now.phase != Phase::Day,
                Some("day") => now.phase == Phase::Day,
                Some("twilight") => matches!(now.phase, Phase::Dawn | Phase::Dusk),
                Some("night") => now.phase == Phase::Night,
                _ => true,
            };
            if !shown {
                continue;
            }
            let mut layer = layer.clone();
            if layer.kind != Kind::Sky {
                layer.r0 += shift;
                layer.cells.iter_mut().for_each(|a| a.r += shift);
                // The screen is a little higher than a scene: go on upwards with what touches the top.
                // Not on upright monitors, where that would draw long streaks.
                if shift as f64 <= 4.0 * world.fine && matches!(layer.kind, Kind::Static | Kind::Shimmer | Kind::Swirl | Kind::Pulse | Kind::Flicker) {
                    let edge: Vec<Cell> = layer.cells.iter().filter(|a| a.r == shift).cloned().collect();
                    for up in 1..=shift {
                        layer.cells.extend(edge.iter().map(|a| Cell { r: shift - up, ..a.clone() }));
                    }
                }
                if let (Kind::Type, Some(line)) = (layer.kind, layer.get("line")) {
                    // painted letters are several cells high: write them line by line
                    layer.cells.sort_by_key(|a| ((a.r - layer.r0) / (line as i32).max(1), a.c));
                }
                if layer.kind == Kind::Spin && layer.get("fill") != Some(0.0) {
                    layer.picture = vec![[0.0; 3]; (layer.w * layer.h * 2) as usize];
                    for a in &layer.cells {
                        for half in (0..2).filter(|h| a.on[*h]) {
                            let row = (a.r - layer.r0) * 2 + half as i32;
                            layer.picture[(row * layer.w + a.c - layer.c0) as usize] = a.rgb[half];
                        }
                    }
                    if now.extra.detail {
                        layers::dust_lanes(&mut layer);
                    }
                    if now.arms > 0.0 {
                        layer.wave = layers::arm_wave(&layer);
                    }
                }
                world.foliage |= layer.is("foliage", "leaf");
                world.dress(&mut layer, ground, share, i as u64);
            }
            world.layers.push(layer);
        }
        if world.seasonal
            && let Some(start) = file.head("plants").parse().ok().filter(|v| (0.0..=1.0).contains(v))
        {
            world.layers.push(world.plant_layer(start, ground));
        }

        let back: Vec<Rgb> = file.head("back").split_whitespace().filter_map(hex).collect();
        let back = <[Rgb; 3]>::try_from(back).ok();
        world.backdrop(tone.sky, back, shade);
        // Drawing all still layers before the first moving one only once saves most of the work.
        let mut still = std::mem::replace(&mut world.still, Canvas::new(0, 0, false));
        while world.layers.first().is_some_and(|l| l.kind == Kind::Static && l.get("n").is_none() && l.get("every").is_none()) {
            let layer = world.layers.remove(0);
            world.scene_layer(&mut still, &layer, 0.0);
        }
        if file.layers.iter().any(|l| l.kind == Kind::Spin) {
            if now.deep != [0.0; 3] {
                deep::paint(&mut still, now.deep);
            }
            if now.extra.detail {
                deep::far_things(&mut still);
            }
        }
        world.still = still;

        let mut dice = Dice::new(ordinal(now.day));
        let clear = matches!(icon, Icon::Clear | Icon::Partly);
        let stars = match file.head("stars").parse::<u16>() {
            Ok(n) => n.min(2000),
            Err(_) if sky && clear => match now.phase {
                Phase::Night => 420,
                Phase::Day => 0,
                _ => 90,
            },
            Err(_) => 0,
        };
        let deep = if sky { 0.7 } else { 1.0 };
        let (tall, fine) = (world.tall as f32, world.fine);
        world.stars = (0..stars)
            .map(|_| Star {
                r: (dice.whole(if sky { 2 } else { 0 }..(tall * deep) as i32) as f64 * fine) as i32,
                c: (dice.whole(0..COLS as i32) as f64 * fine) as i32,
                ch: *dice.pick(b"......''+*"),
                offset: dice.unit() as f64 * 40.0,
                own: 0.0,
                rgb: *dice.pick(&[[205.0, 220.0, 255.0], [255.0; 3], [255.0, 225.0, 190.0], [170.0, 200.0, 255.0]]),
            })
            .collect();
        if world.extra.detail {
            world.stars.iter_mut().enumerate().for_each(|(n, star)| star.colour(n));
        }
        if sky {
            if file.head("moons") != "own" {
                world.make_disc(now, clear);
            }
            let mut color = tone.cloud;
            if back.is_some() {
                // clouds pick up an alien sky
                color = mix(color, world.still.cells[rows * 6 / 10 * cols].top, 0.4).map(|v| v.min(235.0));
            }
            // A scene with its own clouds gets more only when the sky is covered.
            let count = if clear && file.head("clouds") == "own" { 0 } else { count };
            world.clouds = (0..count).map(|i| make_cloud(&mut dice, i, count, color, cloud_light, fine)).collect();
        }
        world
    }

    fn tinted(&self, rgb: Rgb) -> Rgb {
        if is_lamp(rgb) { rgb } else { times(rgb, self.tint) }
    }

    // -- one frame --

    /// The background on its own, if the cursor is to leave it alone.
    pub fn behind(&self) -> Option<&Canvas> {
        self.apart.then_some(&self.still)
    }

    pub fn frame(&self, canvas: &mut Canvas, t: f64) {
        canvas.copy_from(&self.still);
        self.lens(canvas);
        self.comet(canvas);
        for layer in &self.layers {
            if layer.kind == Kind::Sky {
                self.sky_layer(canvas, t);
            } else if let Some(t) = self.layer_time(canvas, layer, t) {
                self.scene_layer(canvas, layer, t);
            }
        }
        for (name, at) in &self.particles {
            self.particles(canvas, t, name, *at);
        }
        if self.sky {
            self.life(canvas, t);
        }
        self.reflect(canvas, t);
        if self.sky {
            self.falling(canvas, t);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::parse;
    use std::{fs, path::Path};

    fn file(name: &str) -> SceneFile {
        // the lake is not installed: an example for scene authors, and what most of these tests draw
        let folder = if name.ends_with("lake") { "examples" } else { "scenes" };
        parse(&fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../{folder}/{name}.txt"))).unwrap())
    }

    fn rows(file: &SceneFile) -> usize {
        file.cols() * 90 / COLS
    }

    fn make(file: &SceneFile, now: &Conditions) -> World {
        World::new(rows(file), file, now)
    }

    fn all() -> Vec<String> {
        ["milkyway", "pixels/milkyway", "lake", "pixels/lake"].map(str::to_owned).to_vec()
    }

    fn conditions(phase: Phase, season: Season, code: i64, wind: f64) -> Conditions {
        let weather = Weather { code, wind, temp: 8.0, ..Weather::default() };
        let day = NaiveDate::from_ymd_opt(2026, 10, 12).unwrap();
        Conditions { phase, season, weather: Some(weather), day, hour: 12.0, sun: (7.0, 18.0), seasons: true, particles: true, pixels: false, arms: 0.0, flares: 0.0, deep: [0.0; 3], apart: false, extra: Extras::default() }
    }

    fn usual() -> Conditions {
        conditions(Phase::Day, Season::Summer, 1, 12.0)
    }

    fn picture(w: &World, t: f64) -> Canvas {
        let mut c = Canvas::new(w.still.rows, w.still.cols, w.still.pixels);
        w.frame(&mut c, t);
        c
    }

    fn changed(a: &Canvas, b: &Canvas) -> usize {
        a.cells.iter().zip(&b.cells).filter(|(a, b)| a.ch != b.ch || a.top != b.top).count()
    }

    #[test]
    fn every_scene_in_every_condition() {
        std::thread::scope(|s| {
            for name in all() {
                s.spawn(move || {
                    let file = file(&name);
                    for season in Season::ALL {
                        for phase in Phase::ALL {
                            for code in [0, 2, 3, 45, 63, 73, 95] {
                                let now = Conditions { pixels: code % 2 == 1, ..conditions(phase, season, code, 12.0) };
                                let w = World::new(rows(&file), &file, &now);
                                for t in [0.0, 19.2, 86400.0 * 30.0] {
                                    let ok = |v: &Rgb| v.iter().all(|x| x.is_finite() && (0.0..=256.0).contains(x));
                                    let c = picture(&w, t);
                                    assert!(c.cells.iter().all(|x| ok(&x.top) && ok(&x.low)), "{name} {season:?} {phase:?} {code} {t}");
                                }
                            }
                        }
                    }
                });
            }
        });
    }

    #[test]
    fn every_scene_moves() {
        for name in all() {
            let w = make(&file(&name), &usual());
            assert!(changed(&picture(&w, 1.0), &picture(&w, 3.0)) > 50, "{name}");
        }
    }

    #[test]
    fn trees_sway_at_the_top_and_stand_at_the_bottom() {
        let mut file = file("lake");
        file.layers.retain(|l| l.is("foliage", "pine"));
        file.layers.truncate(1);
        file.head.insert("sky".into(), "off".into());
        let w = World::new(rows(&file), &file, &conditions(Phase::Day, Season::Summer, 1, 40.0));
        let frames: Vec<Canvas> = (0..20).map(|t| picture(&w, t as f64 / 2.0)).collect();
        let row = |c: &Canvas, r: i32| c.cells[r as usize * c.cols..][..c.cols].iter().map(|x| x.ch as u8).collect::<Vec<_>>();
        let shift = (rows(&file) - scene_rows(file.cols())) as i32;
        let (top, bottom) = (file.layers[0].r0 + shift, file.layers[0].r0 + shift - 1 + file.layers[0].h);
        assert!(frames.iter().any(|f| row(f, top) != row(&frames[0], top)));
        assert!(frames.iter().all(|f| row(f, bottom) == row(&frames[0], bottom)));
    }

    #[test]
    fn weather_and_season_change_the_picture() {
        let file = file("lake");
        let base = picture(&World::new(rows(&file), &file, &usual()), 5.0);
        let day = Phase::Day;
        for now in [
            conditions(day, Season::Summer, 63, 12.0),
            conditions(day, Season::Summer, 73, 12.0),
            conditions(day, Season::Summer, 45, 12.0),
            conditions(day, Season::Winter, 1, 12.0),
            conditions(day, Season::Autumn, 1, 12.0),
        ] {
            assert!(changed(&base, &picture(&World::new(rows(&file), &file, &now), 5.0)) > 100);
        }
    }

    #[test]
    fn water_mirrors_the_scene() {
        let c = picture(&make(&file("lake"), &usual()), 3.0);
        assert!(c.cells.iter().filter(|x| x.water > 0.0).count() > 500);
    }

    #[test]
    fn absurd_numbers_do_not_crash() {
        let kinds = ["sway amp=1e30", "bob amp=1e30 period=0", "orbit rx=-1e30 period=0", "fly speed=-1e20 span=1e20", "drop speed=1e30 gap=-1e30", "scroll speed=-1e20",
            "flow speed=-1e20", "fall speed=1e30", "swirl squash=0 arms=1e9 speed=1e20", "spin squash=0 period=0", "spin cx=1e30 cy=-1e30 squash=1e30 tilt=1e30", "spin fill=0 period=1e-30 squash=0", "shimmer amp=1e30", "pulse period=0", "blink period=0 off=-5", "type speed=-5 hold=-9",
            "static n=0 i=-1 fps=1e30", "static r=1e12 c=-1e12", "static r=-1e12 c=1e12", "static every=1e38 lasts=-1", "static every=-1 lasts=1e38"];
        for words in kinds {
            let text = format!("stars: 2000000000\nplants: -1e20\nparticles: smoke@1e30,-1e30 smoke rain snow\n--- layer {words}\nab\ncd\n");
            crate::scene::check(&text);
            let w = make(&parse(&text), &usual());
            for t in [-1e-17, 0.0, 3.3, 1e7] {
                picture(&w, t);
            }
        }
    }

    #[test]
    fn a_rare_layer_is_there_only_now_and_then() {
        let text = "sky: off\n--- layer every=60 lasts=10 r=0 c=0\n#\n";
        assert_eq!(crate::scene::check(text), []);
        let w = make(&parse(text), &usual());
        let seen = |clock: f64, force| {
            let mut c = Canvas::new(w.still.rows, w.still.cols, false);
            (c.clock, c.force) = (clock, force);
            w.frame(&mut c, 1.0);
            c.cells.iter().any(|x| x.ch == f32::from(b'#'))
        };
        let times = (0..7200).filter(|s| seen(1.7e9 + *s as f64, None)).count();
        assert!((1..=30).contains(&times), "{times}");
        assert!(seen(0.0, Some((extras::OWN, 0.5))));
    }

    #[test]
    fn layers_for_a_time_of_day() {
        let text = "sky: off\ntint: off\ncolors: d=#010000 t=#020000 n=#030000\n--- layer when=day r=0 c=0\n#\n--- keys\nd\n--- layer when=twilight r=0 c=0\n#\n--- keys\nt\n--- layer when=night r=0 c=0\n#\n--- keys\nn\n";
        assert_eq!(crate::scene::check(text), []);
        let seen = [Phase::Night, Phase::Dawn, Phase::Day, Phase::Dusk].map(|phase| {
            let c = picture(&make(&parse(text), &conditions(phase, Season::Summer, 1, 12.0)), 1.0);
            (c.cells[2 * 320].low[0] / 0.62).round()
        });
        assert_eq!(seen, [3.0, 2.0, 1.0, 2.0]);
    }

    #[test]
    fn every_kind_moves_its_layer() {
        for words in [
            "bob amp=3", "orbit rx=9 ry=5 period=5", "fly speed=9", "drop speed=9", "drop speed=-9", "scroll", "swirl speed=4", "spin period=5", "spin period=5 fill=0", "shimmer",
            "pulse period=3", "flicker", "blink period=2 off=1", "type speed=5 hold=2",
        ] {
            for cols in [320, 480, 640] {
            let text = format!("cols: {cols}\nsky: off\ncolors: a=#ff00ff b=#00ffff\n--- layer {words} r=40 c=100\nabcdefghij\nabcdefghij\n--- keys\nababababab\nbababababa\n");
            let w = make(&parse(&text), &usual());
            let first = picture(&w, 0.3);
            assert!((1..9).any(|t| changed(&first, &picture(&w, t as f64 * 0.7)) > 0), "{words}");
            }
        }
    }
}
