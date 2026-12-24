//! The moving picture: scene layers, sky, weather and seasons.
//!
//! Everything is a function of the time `t` in seconds, so frames need no history and the
//! animation can pause and resume anywhere. Speeds are in characters per second.

use crate::canvas::{BODY, Canvas, Dice, Ink, PLAIN, add, mist, mix, scale, times};
use crate::scene::{COLS, Cell, Kind, Layer, Rgb, SCENE_ROWS, SceneFile, hex};
use crate::times::{Phase, Season, moon, ordinal};
use crate::weather::{Icon, Weather, describe, heaviness};
use chrono::NaiveDate;
use std::collections::HashSet;
use std::f64::consts::{PI, TAU};

const WIDE: i32 = COLS as i32;

/// Colours of a time of day.
pub struct Tone {
    /// Sky at the top, in the middle and at the horizon.
    pub sky: [Rgb; 3],
    pub text: Rgb,
    pub accent: Rgb,
    pub tint: Rgb,
    pub cloud: Rgb,
    /// How much lamps shine.
    pub lamps: f32,
}

pub fn tone(phase: Phase) -> Tone {
    match phase {
        Phase::Night => Tone {
            sky: [[3.0, 5.0, 17.0], [9.0, 15.0, 42.0], [28.0, 38.0, 78.0]],
            text: [200.0, 212.0, 255.0],
            accent: [110.0, 160.0, 255.0],
            tint: [0.55, 0.62, 0.92],
            cloud: [74.0, 84.0, 124.0],
            lamps: 1.0,
        },
        Phase::Dawn => Tone {
            sky: [[30.0, 30.0, 78.0], [118.0, 72.0, 118.0], [236.0, 150.0, 118.0]],
            text: [255.0, 232.0, 220.0],
            accent: [255.0, 165.0, 170.0],
            tint: [1.0, 0.84, 0.82],
            cloud: [246.0, 176.0, 176.0],
            lamps: 0.6,
        },
        Phase::Day => Tone {
            sky: [[13.0, 42.0, 92.0], [32.0, 84.0, 140.0], [96.0, 148.0, 176.0]],
            text: [240.0, 247.0, 255.0],
            accent: [130.0, 205.0, 255.0],
            tint: [1.0; 3],
            cloud: [226.0, 236.0, 248.0],
            lamps: 0.25,
        },
        Phase::Dusk => Tone {
            sky: [[26.0, 20.0, 62.0], [128.0, 54.0, 92.0], [244.0, 128.0, 72.0]],
            text: [255.0, 224.0, 200.0],
            accent: [255.0, 150.0, 90.0],
            tint: [1.0, 0.76, 0.68],
            cloud: [242.0, 134.0, 112.0],
            lamps: 0.7,
        },
    }
}

/// Ground cover: characters, colours, share of surface cells.
fn cover(season: Season) -> (&'static [u8; 3], [Rgb; 2], f32) {
    match season {
        Season::Winter => (b"*#%", [[240.0, 246.0, 255.0], [205.0, 222.0, 245.0]], 0.75),
        Season::Spring => (b"*,'", [[255.0, 170.0, 205.0], [170.0, 235.0, 130.0]], 0.20),
        Season::Summer => (b"'\",", [[235.0, 225.0, 110.0], [150.0, 220.0, 90.0]], 0.12),
        Season::Autumn => (b"*,~", [[240.0, 140.0, 50.0], [205.0, 80.0, 40.0]], 0.40),
    }
}

/// Small swaying plants: shapes from top to bottom, head colours, stem colour.
fn plants(season: Season) -> (&'static [&'static [&'static str]], &'static [Rgb], Rgb) {
    match season {
        Season::Spring => (
            &[&["@", "|"], &["*", "|", "|"], &["\\|/"]],
            &[[255.0, 130.0, 170.0], [255.0, 225.0, 110.0], [245.0, 245.0, 255.0], [200.0, 140.0, 255.0]],
            [110.0, 210.0, 100.0],
        ),
        Season::Summer => (
            &[&["(@)", " | ", "\\|/"], &["*", "|", "|"], &["\\|/"]],
            &[[255.0, 205.0, 60.0], [255.0, 120.0, 90.0], [250.0, 250.0, 250.0]],
            [105.0, 195.0, 80.0],
        ),
        Season::Autumn => (
            &[&["\\|/"], &[",;,", " | "], &["_n_"]],
            &[[225.0, 150.0, 60.0], [200.0, 90.0, 50.0], [190.0, 160.0, 90.0]],
            [165.0, 125.0, 70.0],
        ),
        Season::Winter => (&[&["\\ /", " Y "], &["*", "|"], &["'|,"]], &[[225.0, 235.0, 250.0], [170.0, 190.0, 220.0]], [140.0, 125.0, 120.0]),
    }
}

/// Number of clouds, tint, cloud brightness.
fn overcast(icon: Icon) -> (usize, f32, f32) {
    match icon {
        Icon::Clear => (4, 1.0, 1.0),
        Icon::Partly => (7, 0.97, 1.0),
        Icon::Cloud => (17, 0.82, 0.8),
        Icon::Fog => (8, 0.78, 0.75),
        Icon::Rain => (18, 0.76, 0.65),
        Icon::Snow => (16, 0.88, 0.85),
        Icon::Storm => (20, 0.66, 0.5),
    }
}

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
}

struct Star {
    r: i32,
    c: i32,
    ch: u8,
    offset: f64,
    rgb: Rgb,
}

struct Cloud {
    cells: Vec<(Cell, f32)>,
    x: f64,
    speed: f64,
}

/// One scene under given conditions. `frame(canvas, t)` draws it at time t.
pub struct World {
    rows: i32,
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
        } else if sky {
            scale(tone.tint, shade)
        } else {
            tone.tint.map(|v| 0.55 + 0.45 * v * (1.0 + shade) / 2.0)
        };
        let ground = if icon == Icon::Snow { Season::Winter } else { now.season };
        let mild = ground == Season::Winter && icon != Icon::Snow && weather.map_or(0.0, |w| w.temp) > 3.0;
        let mut world = World {
            rows: rows as i32,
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
            layers: vec![],
            still: Canvas::new(rows),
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

        let shift = rows as i32 - SCENE_ROWS as i32;
        let share = if mild { 0.22 } else { cover(ground).2 }; // mild winter: patches of snow
        for (i, layer) in file.layers.iter().enumerate() {
            if layer.is("when", "dark") && now.phase == Phase::Day {
                continue;
            }
            let mut layer = layer.clone();
            if layer.kind != Kind::Sky {
                layer.r0 += shift;
                layer.cells.iter_mut().for_each(|a| a.r += shift);
                // The screen is a little higher than a scene: go on upwards with what touches the top.
                // Not on upright monitors, where that would draw long streaks.
                if shift <= 4 && matches!(layer.kind, Kind::Static | Kind::Shimmer | Kind::Swirl | Kind::Pulse | Kind::Flicker) {
                    let edge: Vec<Cell> = layer.cells.iter().filter(|a| a.r == shift).cloned().collect();
                    for up in 1..=shift {
                        layer.cells.extend(edge.iter().map(|a| Cell { r: shift - up, ..a.clone() }));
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
        let mut still = std::mem::replace(&mut world.still, Canvas::new(0));
        while world.layers.first().is_some_and(|l| l.kind == Kind::Static && l.get("n").is_none()) {
            let layer = world.layers.remove(0);
            world.scene_layer(&mut still, &layer, 0.0);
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
        world.stars = (0..stars)
            .map(|_| Star {
                r: dice.whole(if sky { 2 } else { 0 }..(rows as f32 * deep) as i32),
                c: dice.whole(0..WIDE),
                ch: *dice.pick(b"......''+*"),
                offset: dice.unit() as f64 * 40.0,
                rgb: *dice.pick(&[[205.0, 220.0, 255.0], [255.0; 3], [255.0, 225.0, 190.0], [170.0, 200.0, 255.0]]),
            })
            .collect();
        if sky {
            if file.head("moons") != "own" {
                world.make_disc(now, clear);
            }
            let mut color = tone.cloud;
            if back.is_some() {
                // clouds pick up an alien sky
                color = mix(color, world.still.cells[rows * 6 / 10 * COLS].top, 0.4).map(|v| v.min(235.0));
            }
            world.clouds = (0..count).map(|i| make_cloud(&mut dice, i, count, color, cloud_light)).collect();
        }
        world
    }

    // -- preparation --

    /// Smooth sky, or the scene's own colours from its `back` header.
    fn backdrop(&mut self, mut stops: [Rgb; 3], back: Option<[Rgb; 3]>, shade: f32) {
        let clear = matches!(self.icon, Icon::Clear | Icon::Partly);
        if let Some(own) = back {
            stops = own;
            if self.sky {
                let dark = if self.phase == Phase::Night { 0.4 } else { 1.0 };
                stops = stops.map(|s| scale(times(s, self.tint), dark));
            }
        } else if !clear {
            // grey sky
            stops = stops.map(|s| {
                let grey = (s[0] + s[1] + s[2]) / 3.0;
                scale(mix(s, [grey * 0.92, grey, grey * 1.1], 0.65), shade)
            });
        }
        let halves = self.still.rows * 2;
        for half in 0..halves {
            let y = half as f32 / (halves - 1) as f32;
            let color = if y < 0.38 { mix(stops[0], stops[1], y / 0.38) } else { mix(stops[1], stops[2], ((y - 0.38) / 0.36).min(1.0)) };
            for c in 0..COLS {
                let mut color = color;
                if self.sky && self.phase == Phase::Night && clear {
                    // Milky Way
                    let (y, x) = (half as f32 / 2.0, c as f32);
                    let band = (-((y * 2.1 + (x - 90.0) * 0.55 - 70.0) / 34.0).powi(2)).exp();
                    let wisps = 0.6 + 0.4 * (x * 0.09 + 2.0 * (y * 0.21).sin()).sin() * (y * 0.33 - x * 0.04).sin();
                    color = add(color, scale([24.0, 24.0, 44.0], band * wisps));
                }
                let cell = &mut self.still.cells[half / 2 * COLS + c];
                *(if half % 2 == 0 { &mut cell.top } else { &mut cell.low }) = color;
            }
        }
    }

    fn tinted(&self, rgb: Rgb) -> Rgb {
        if is_lamp(rgb) { rgb } else { times(rgb, self.tint) }
    }

    /// Seasonal colours: ground cover on still layers, leaves and snow on trees.
    fn dress(&self, layer: &mut Layer, ground: Season, share: f32, seed: u64) {
        let mut dice = Dice::new(seed + 1);
        let taken: HashSet<(i32, i32)> = layer.cells.iter().map(|a| (a.r, a.c)).collect();
        let (chars, colors, _) = cover(ground);
        let leaf = layer.is("foliage", "leaf");
        let tree = leaf || layer.is("foliage", "pine");
        let still = layer.kind == Kind::Static && !layer.is("cover", "off");
        let autumn = *dice.pick(&[[255.0, 150.0, 50.0], [235.0, 95.0, 45.0], [250.0, 195.0, 70.0]]);
        let spring = *dice.pick(&[[255.0, 165.0, 205.0], [250.0, 235.0, 245.0]]);
        let (r0, h, rows) = (layer.r0, layer.h, self.rows as f32);
        layer.cells.retain_mut(|a| {
            let (roll, pick) = (dice.unit(), dice.whole(0..6) as usize);
            let top = !taken.contains(&(a.r - 1, a.c));
            if self.seasonal && tree {
                // The trunk is the brown part; everything else is crown.
                let brown = a.rgb.iter().all(|v| v[0] > v[1] * 1.12 && v[1] > v[2]);
                let crown = !brown || ((a.r - r0) as f32) < h as f32 * 0.45;
                let light = |v: Rgb| v[0].max(v[1]).max(v[2]) / 255.0;
                if leaf && crown {
                    match self.season {
                        Season::Autumn => a.rgb = a.rgb.map(|v| scale(autumn, 0.3 + 0.8 * light(v))),
                        Season::Spring if roll < 0.4 => {
                            a.rgb = a.rgb.map(|v| scale(spring, 0.4 + 0.65 * light(v)));
                            if roll < 0.2 {
                                a.ch = b'*';
                            }
                        }
                        Season::Winter => {
                            // bare, frosted branches
                            if roll >= 0.55 {
                                return false;
                            }
                            a.rgb = a.rgb.map(|v| scale([190.0, 205.0, 225.0], 0.35 + 0.6 * light(v)));
                            a.ch = b"\\/|Y,'"[pick];
                        }
                        _ => {}
                    }
                }
                if ground == Season::Winter && share > 0.3 && top && roll < share {
                    a.rgb = [[238.0, 244.0, 255.0]; 2];
                }
            } else if self.seasonal && still {
                let r = a.r as f32;
                if (top && r > rows * 0.45 && roll < share) || (r > rows * 0.88 && roll < share * 0.3) {
                    a.ch = chars[pick % 3];
                    a.rgb = [colors[pick % 2]; 2];
                }
            }
            a.shine = !tree && !layer.numbers.contains_key("glow") && a.rgb.iter().any(|v| is_lamp(*v));
            a.rgb = a.rgb.map(|v| if tree { times(v, self.tint) } else { self.tinted(v) });
            a.up = ((r0 + h - 1 - a.r) as f32 / (h - 1).max(1) as f32).max(0.0).powf(1.4);
            true
        });
    }

    fn plant_layer(&self, start: f32, ground: Season) -> Layer {
        let (shapes, heads, stem) = plants(ground);
        let mut dice = Dice::new(3);
        let mut layer = Layer { kind: Kind::Sway, dry: true, ..Layer::sky() };
        for (key, v) in [("amp", 1.3), ("wave", 0.07), ("fill", 0.0)] {
            layer.numbers.insert(key.into(), v);
        }
        for col in (2..WIDE - 3).step_by(3) {
            if dice.unit() > 0.62 {
                continue;
            }
            let col = col + dice.whole(-1..2);
            let (shape, head) = (*dice.pick(shapes), *dice.pick(heads));
            let foot = dice.whole((self.rows as f32 * start) as i32..self.rows - 1);
            for (i, line) in shape.iter().enumerate() {
                for (k, ch) in line.bytes().enumerate().filter(|(_, ch)| *ch != b' ') {
                    layer.cells.push(Cell {
                        r: foot - shape.len() as i32 + 1 + i as i32,
                        c: col + k as i32,
                        ch,
                        rgb: [self.tinted(if i == 0 { head } else { stem }); 2],
                        on: [true; 2],
                        up: (shape.len() - i) as f32 / 3.0,
                        shine: false,
                    });
                }
            }
        }
        layer.cells.sort_by_key(|a| a.r);
        layer
    }

    fn make_disc(&mut self, now: &Conditions, clear: bool) {
        let (sunrise, sunset) = now.sun;
        let up = (sunrise..=sunset).contains(&now.hour);
        let done = if up { (now.hour - sunrise) / (sunset - sunrise) } else { (now.hour - sunset).rem_euclid(24.0) / (24.0 - sunset + sunrise) };
        let (cx, cy) = (18.0 + done * (WIDE - 36) as f64, self.rows as f64 * (0.42 - 0.30 * (PI * done).sin()));
        let lit = moon(now.day);
        let shade = if clear { 1.0 } else { 0.45 };
        self.sun = up.then_some((cy, cx));
        self.disc_glow = if up { 0.9 } else { 0.45 } * shade;
        let color = |r: i32, c: i32| -> Option<Rgb> {
            // r in half characters
            let (x, y) = ((c as f64 - cx) / 11.5, (r as f64 / 2.0 + 0.25 - cy) / 5.75);
            let d = x.hypot(y);
            if d > 1.0 {
                return None;
            }
            let rgb = if up {
                scale([255.0, 232.0, 140.0], (1.08 - 0.25 * d * d) as f32)
            } else {
                let edge = (TAU * lit).cos() * (1.0 - y * y).max(0.0).sqrt();
                if if lit < 0.5 { x > edge } else { x < -edge } {
                    let crater: f64 = [(-0.3, -0.2, 0.05), (0.35, 0.35, 0.03), (0.1, -0.55, 0.02), (-0.45, 0.4, 0.02)]
                        .iter()
                        .map(|(a, b, s)| (-((x - a).powi(2) + (y - b).powi(2)) / s).exp())
                        .sum();
                    scale([238.0, 238.0, 220.0], (1.0 - 0.3 * crater.min(1.0)) as f32)
                } else {
                    [52.0, 58.0, 84.0]
                }
            };
            Some(scale(rgb, shade))
        };
        self.disc = halves(cy as i32 - 7..cy as i32 + 8, cx as i32 - 14..cx as i32 + 16, color, |r, c| if (r + c) % 3 == 0 { b'%' } else { b'@' });
    }

    // -- one frame --

    pub fn frame(&self, canvas: &mut Canvas, t: f64) {
        canvas.copy_from(&self.still);
        for layer in &self.layers {
            if layer.kind == Kind::Sky { self.sky_layer(canvas, t) } else { self.scene_layer(canvas, layer, t) }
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

    fn scene_layer(&self, canvas: &mut Canvas, a: &Layer, t: f64) {
        let num = |key: &str, usual: f64| a.get(key).map_or(usual, f64::from);
        let phase = num("phase", 0.0);
        if let (Some(n), Some(i)) = (a.get("n"), a.get("i"))
            && (t * num("fps", 4.0)) as i64 % (n as i64).max(1) != i as i64
        {
            return;
        }
        let ink = Ink {
            fill: a.or("fill", if a.kind == Kind::Shimmer { 0.4 } else { 1.0 }),
            glow: a.or("glow", 0.0),
            water: if a.get("mirror").is_some() { a.r0 } else { 0 },
            body: BODY,
        };
        let shine = Ink { glow: 0.9 * self.lamps, ..PLAIN };
        // Draw one cell moved by (dr, dc), with its brightness changed.
        let mut draw = |cell: &Cell, look: &Cell, r: i32, c: i32, light: f32| {
            if a.dry && canvas.at(r.clamp(0, self.rows - 1), c.clamp(0, WIDE - 1)).is_some_and(|x| x.water > 0.0) {
                return;
            }
            let rgb = look.rgb.map(|v| scale(v, light));
            canvas.put_pair(r, c, look.ch, rgb, cell.on, ink);
            if cell.shine {
                canvas.put_pair(r, c, look.ch, rgb, cell.on, shine);
            }
        };
        match a.kind {
            Kind::Sway => {
                let (wave, amp) = (num("wave", 0.02), num("amp", 1.6) * self.wind.min(1.7));
                let gust = 0.45 * (t * 0.23 + phase * 0.3).sin() * self.wind;
                let turn = t * (0.9 + 0.35 * self.wind) + phase;
                for x in &a.cells {
                    let moved = amp * x.up as f64 * ((turn + x.c as f64 * wave).sin() + gust);
                    draw(x, x, x.r, x.c.saturating_add(moved.round() as i32), 1.0);
                }
            }
            Kind::Bob | Kind::Orbit => {
                let turn = TAU * t / num("period", if a.kind == Kind::Bob { 6.0 } else { 40.0 }) + phase;
                let (dr, dc) = if a.kind == Kind::Bob {
                    (num("amp", 1.0) * turn.sin(), 0.0)
                } else {
                    (num("ry", 4.0) * turn.sin(), num("rx", 12.0) * turn.cos())
                };
                for x in &a.cells {
                    draw(x, x, x.r.saturating_add(dr.round() as i32), x.c.saturating_add(dc.round() as i32), 1.0);
                }
            }
            Kind::Fly => {
                // x and span are shared by all pictures of one figure
                let (c0, w, speed) = (num("x", a.c0 as f64), num("span", a.w as f64), num("speed", 8.0));
                let span = WIDE as f64 + w + num("gap", 40.0);
                let start = if speed > 0.0 { c0 + w } else { WIDE as f64 - c0 };
                let moved = (start + speed.abs() * t).rem_euclid(span.max(1.0));
                let left = if speed > 0.0 { moved - w } else { WIDE as f64 - moved }.floor();
                let up = (num("bob", 0.0) * (t * 0.8 + phase).sin()).round();
                let (wiggle, wave) = (num("wiggle", 0.0), num("wave", 0.15));
                let way = if speed < 0.0 { 3.0 } else { -3.0 };
                for x in &a.cells {
                    let along = x.c as f64 - c0;
                    let swim = if wiggle != 0.0 { (wiggle * (along * wave + t * way + phase).sin()).round() } else { 0.0 };
                    draw(x, x, x.r.saturating_add((up + swim) as i32), (along + left) as i32, 1.0);
                }
            }
            Kind::Drop => {
                // like fly, but down (or up with a negative speed)
                let (h, speed) = (a.h as f64, num("speed", 6.0));
                let span = self.rows as f64 + h + num("gap", 10.0);
                let start = if speed > 0.0 { a.r0 as f64 + h } else { (self.rows - a.r0) as f64 };
                let moved = (start + speed.abs() * t).rem_euclid(span.max(1.0));
                let top = if speed > 0.0 { moved - h } else { self.rows as f64 - moved }.floor() as i32;
                let side = (num("bob", 0.0) * (t * 0.8 + phase).sin()).round() as i32;
                for x in &a.cells {
                    draw(x, x, (x.r - a.r0).saturating_add(top), x.c.saturating_add(side), 1.0);
                }
            }
            Kind::Scroll => {
                let moved = (t * num("speed", 4.0)).floor();
                for x in &a.cells {
                    draw(x, x, x.r, wrap(x.c as f64 - moved, WIDE), 1.0);
                }
            }
            Kind::Flow | Kind::Fall => {
                // each cell shows what is upstream of it
                let (w, h) = (a.w.max(1), a.h.max(1));
                let mut grid = vec![u32::MAX; (w * h) as usize];
                for (i, x) in a.cells.iter().enumerate() {
                    grid[((x.r - a.r0) * w + x.c - a.c0) as usize] = i as u32;
                }
                let speed = num("speed", if a.kind == Kind::Flow { 3.0 } else { 14.0 });
                for x in &a.cells {
                    let (row, col) = (x.r - a.r0, x.c - a.c0);
                    let (from_row, from_col) = if a.kind == Kind::Flow {
                        let y = row as f64;
                        let drift = t * speed * (0.75 + 0.5 * (y * 2.4).sin().abs()) + 1.5 * (t * 0.7 + y).sin();
                        (row, wrap(col as f64 - drift.trunc(), w))
                    } else {
                        let drift = t * speed * (0.8 + 0.4 * (col as f64 * 2.4).sin().abs());
                        (wrap(row as f64 - drift.trunc(), h), col)
                    };
                    let source = a.cells.get(grid[(from_row * w + from_col) as usize] as usize).unwrap_or(x);
                    let light = 0.88 + 0.16 * (col as f64 * 0.35 - t * 1.6 + row as f64).sin();
                    draw(x, source, x.r, x.c, light as f32);
                }
            }
            Kind::Swirl => {
                // light turning around a middle point: discs of dust, galaxies, whirlpools
                let (cx, cy) = (num("cx", a.c0 as f64 + a.w as f64 / 2.0), a.get("cy").map_or(a.r0 as f64 + a.h as f64 / 2.0, |v| v as f64 + (self.rows - SCENE_ROWS as i32) as f64));
                let (squash, arms, twist, speed) = (num("squash", 1.0).max(0.01), num("arms", 3.0).round(), num("twist", 3.0), num("speed", 1.0));
                for x in &a.cells {
                    let (dx, dy) = ((x.c as f64 - cx) / 2.0, (x.r as f64 - cy) / squash);
                    let far = dx.hypot(dy).max(0.5);
                    let turn = dy.atan2(dx) * arms + twist * far.ln() - t * speed;
                    let light = 0.66 + 0.36 * turn.sin() + 0.16 * (turn * 2.0 + far * 0.7 + t * speed * 0.6).sin();
                    draw(x, x, x.r, x.c, light.max(0.12) as f32);
                }
            }
            Kind::Shimmer => {
                let (speed, amp) = (num("speed", 1.0), num("amp", 0.0));
                for x in &a.cells {
                    let (r, c) = (x.r as f64, x.c as f64);
                    let wave = (c * 0.13 + r * 0.1 - t * speed).sin() * (c * 0.05 + t * 0.37 * speed).sin();
                    let up = if amp != 0.0 { (amp * (c * 0.06 + t * 0.5).sin()).round() as i32 } else { 0 };
                    draw(x, x, x.r.saturating_add(up), x.c, (0.72 + 0.38 * wave) as f32);
                }
            }
            Kind::Pulse => {
                let beat = 0.5 + 0.5 * (TAU * t / num("period", 4.0) + phase).sin();
                let light = 1.0 - num("amp", 0.5) * (1.0 - beat);
                a.cells.iter().for_each(|x| draw(x, x, x.r, x.c, light.max(0.0) as f32));
            }
            Kind::Flicker => {
                let storm = if self.icon == Icon::Storm && (t * 1.9 + phase).sin() > 0.93 { 0.35 } else { 0.0 };
                let light = 0.88 + 0.1 * (t * 5.3 + phase).sin() + 0.08 * (t * 13.7 + phase * 2.0).sin() - storm;
                a.cells.iter().for_each(|x| draw(x, x, x.r, x.c, light as f32));
            }
            Kind::Blink => {
                if (t + phase).rem_euclid(num("period", 6.0).max(0.01)) >= num("off", 0.3) {
                    a.cells.iter().for_each(|x| draw(x, x, x.r, x.c, 1.0));
                }
            }
            Kind::Type => {
                // written out character by character, then shown for `hold` seconds
                let speed = num("speed", 20.0).max(0.1);
                let round = a.cells.len() as f64 / speed + num("hold", 8.0);
                let shown = (((t + phase).rem_euclid(round.max(0.1))) * speed) as usize;
                a.cells.iter().take(shown).for_each(|x| draw(x, x, x.r, x.c, 1.0));
            }
            Kind::Static | Kind::Sky => a.cells.iter().for_each(|x| draw(x, x, x.r, x.c, 1.0)),
        }
    }

    /// Water mirrors what stands above its waterline, broken up by ripples.
    fn reflect(&self, canvas: &mut Canvas, t: f64) {
        let mut seen = Vec::new();
        for (i, cell) in canvas.cells.iter().enumerate().filter(|(_, cell)| cell.water > 0.0) {
            let (r, c, line) = ((i / COLS) as f64, (i % COLS) as f64, cell.water as f64);
            let depth = r - line;
            let up = (line - 1.0 - (depth * 2.2 + (depth * 1.7 + t * 2.1).sin()).trunc()).clamp(0.0, (self.rows - 1) as f64) as usize;
            let side = (c + ((1.0 + depth * 0.12) * (depth * 1.3 - t * 1.8 + c * 0.05).sin()).round()).clamp(0.0, (COLS - 1) as f64) as usize;
            let from = &canvas.cells[up * COLS + side];
            seen.push((i, 0.62 - 0.012 * depth.clamp(0.0, 25.0) as f32, from.low, from.top, from.light));
        }
        for (i, glint, top, low, light) in seen {
            let cell = &mut canvas.cells[i];
            cell.top = add(scale(cell.top, 1.0 - glint), scale(top, glint * 0.9));
            cell.low = add(scale(cell.low, 1.0 - glint), scale(low, glint * 0.9));
            cell.fg = add(scale(cell.fg, 1.0 - glint), mix(top, low, 0.5).map(|v| (v * 1.35 + 14.0) * glint));
            cell.light = add(cell.light, scale(light, 0.45));
        }
    }

    fn sky_layer(&self, canvas: &mut Canvas, t: f64) {
        for star in &self.stars {
            let glow = 0.45 + 0.4 * (t * 0.8 + star.offset * 7.0).sin() * (t * 0.31 + star.offset).sin();
            canvas.put(star.r, star.c, star.ch, scale(star.rgb, (glow + 0.2).clamp(0.15, 1.0) as f32), Ink { glow: 0.25, ..PLAIN });
        }
        let (slot, into) = ((t / 23.0).floor(), t.rem_euclid(23.0)); // now and then a shooting star
        if !self.stars.is_empty() && (self.phase == Phase::Night || !self.sky) && into < 0.9 {
            let mut dice = Dice::new(slot as u64);
            let (x, y) = (dice.whole(60..290) as f64 - into * 70.0, dice.whole(3..18) as f64 + into * 14.0);
            for i in 0..14 {
                let rgb = [255.0 * (1.0 - i as f32 / 15.0); 3];
                canvas.put((y - i as f64 * 0.2) as i32, (x + i as f64) as i32, b'-', rgb, Ink { glow: 0.7, ..PLAIN });
            }
        }
        if let Some((sy, sx)) = self.sun.filter(|_| matches!(self.icon, Icon::Clear | Icon::Partly)) {
            // slowly turning rays
            let reach = 2.1 + 0.35 * (t * 0.7).sin();
            for y in -15..16 {
                for x in -30..31 {
                    let far = (x as f64 / 11.5).hypot(y as f64 / 5.75);
                    if far > 1.25 && far < reach && ((y as f64 * 2.0).atan2(x as f64) * 9.0 + t * 0.25).sin() > 0.72 {
                        let rgb = scale([255.0, 220.0, 130.0], (1.3 - 0.4 * far) as f32);
                        canvas.put((sy + y as f64) as i32, (sx + x as f64) as i32, if far < 1.6 { b'+' } else { b'.' }, rgb, PLAIN);
                    }
                }
            }
        }
        for a in &self.disc {
            canvas.put_pair(a.r, a.c, a.ch, a.rgb, a.on, Ink { fill: 1.0, glow: self.disc_glow, water: 0, body: 0.9 });
        }
        let (slot, into) = ((t / 19.0).floor(), t.rem_euclid(19.0));
        let bolt = self.icon == Icon::Storm && into < 0.5;
        for cloud in &self.clouds {
            let x = ((cloud.x + t * cloud.speed * self.wind).rem_euclid((WIDE + 110) as f64) - 96.0) as i32;
            let light = if bolt { 1.35 } else { 1.0 };
            for (a, fill) in &cloud.cells {
                canvas.put_pair(a.r, a.c + x, a.ch, a.rgb.map(|v| scale(v, light)), a.on, Ink { fill: *fill, body: 0.9, ..PLAIN });
            }
        }
        if bolt {
            let mut dice = Dice::new(slot as u64);
            let mut c = dice.whole(30..WIDE - 30);
            for r in 10..42 {
                let step = dice.whole(-1..2);
                c += step;
                canvas.put(r, c, b"/|\\"[(step + 1) as usize], [235.0, 235.0, 255.0], Ink { glow: 2.6 * (1.0 - into as f32), ..PLAIN });
            }
        }
    }

    fn falling(&self, canvas: &mut Canvas, t: f64) {
        let low = |r: usize| ((r as f32 / self.rows as f32 - 0.35) * 1.8).clamp(0.0, 1.0);
        let every = |canvas: &mut Canvas, rgb: Rgb, amount: &dyn Fn(usize, usize) -> f32| {
            for r in (0..self.rows as usize).filter(|r| low(*r) > 0.0) {
                for c in 0..COLS {
                    mist(&mut canvas.cells[r * COLS + c], amount(r, c), rgb);
                }
            }
        };
        if self.icon == Icon::Fog || self.phase == Phase::Dawn {
            let thick = if self.icon == Icon::Fog { 0.62 } else { 0.26 };
            let a: Vec<f64> = (0..COLS).map(|c| c as f64).collect();
            every(canvas, times([188.0, 198.0, 210.0], self.tint), &|r, c| {
                let (y, x) = (r as f64, a[c]);
                let waves = (x * 0.022 - t * 0.09 * self.wind + y * 0.05).sin() + (x * 0.051 + y * 0.17 - t * 0.14).sin() + (y * 0.31 + x * 0.013 + t * 0.06).sin();
                (thick * low(r) * (0.75 + 0.22 * waves as f32)).clamp(0.0, 0.85)
            });
        }
        match self.icon {
            Icon::Rain | Icon::Storm => {
                every(canvas, times([120.0, 140.0, 165.0], self.tint), &|r, _| low(r) * 0.2);
                self.rain(canvas, t, self.amount, [165.0, 205.0, 250.0]);
            }
            Icon::Snow => {
                every(canvas, times([205.0, 215.0, 232.0], self.tint), &|r, _| low(r) * 0.14);
                self.snow(canvas, t, self.amount);
            }
            _ => {}
        }
    }

    fn rain(&self, canvas: &mut Canvas, t: f64, amount: f32, rgb: Rgb) {
        let (rows, slant) = (self.rows as f64, 0.3 * (self.wind - 0.5));
        for (near, count, speed, length) in [(0, 330.0, 34.0, 2), (1, 170.0, 62.0, 4)] {
            for [a, b, v] in drops((count * amount) as usize, 1 + near) {
                let y = (b * (rows + 8.0) + t * speed * (1.0 + 0.35 * v)).rem_euclid(rows + 8.0);
                for tail in 0..length {
                    let y = y - tail as f64;
                    let light = (0.5 + 0.4 * near as f32 + 0.1 * v as f32) * (1.0 - tail as f32 / length as f32 * 0.7);
                    let c = (a * WIDE as f64 - y * slant).rem_euclid(WIDE as f64);
                    canvas.put(y.floor() as i32, c as i32, if self.wind > 1.1 { b'/' } else { b'|' }, scale(rgb, light), PLAIN);
                }
            }
        }
        for [a, b, v] in drops((110.0 * amount) as usize, 1000 + (t * 6.0) as u64) {
            // splashes
            canvas.put((rows * (0.84 + 0.15 * b)) as i32, (a * WIDE as f64) as i32, b".o'\""[(v * 4.0) as usize], scale(rgb, 1.05), PLAIN);
        }
    }

    fn snow(&self, canvas: &mut Canvas, t: f64, amount: f32) {
        let (rows, wide) = (self.rows as f64, WIDE as f64);
        for (depth, (count, speed, chars)) in [(420.0, 4.0, b".."), (240.0, 7.0, b"+*"), (90.0, 11.0, b"*@")].into_iter().enumerate() {
            for [a, b, v] in drops((count * amount) as usize, 20 + depth as u64) {
                let y = (b * rows + t * speed * (1.0 + 0.4 * v)).rem_euclid(rows);
                let x = (a * wide - t * (self.wind - 0.4) * speed * 0.7 + (1.5 + depth as f64) * (t * 0.9 + a * 40.0).sin()).rem_euclid(wide);
                canvas.put(y as i32, x as i32, chars[(v * 2.0) as usize], scale([248.0, 251.0, 255.0], 0.62 + 0.19 * depth as f32), PLAIN);
            }
        }
    }

    /// Leaves, petals, fireflies and birds.
    fn life(&self, canvas: &mut Canvas, t: f64) {
        if !self.seasonal {
            return;
        }
        let (rows, wide) = (self.rows as f64, WIDE as f64);
        let calm = matches!(self.icon, Icon::Clear | Icon::Partly | Icon::Cloud);
        if self.foliage && matches!(self.season, Season::Autumn | Season::Spring) {
            let autumn = self.season == Season::Autumn;
            let colors: [Rgb; 3] = if autumn {
                [[245.0, 150.0, 50.0], [215.0, 85.0, 45.0], [245.0, 200.0, 80.0]]
            } else {
                [[255.0, 175.0, 210.0], [255.0, 225.0, 240.0], [250.0, 160.0, 195.0]]
            };
            for [a, b, v] in drops(if autumn { 95 } else { 60 }, 5) {
                let y = (b * 54.0 + t * (2.2 + 2.2 * v)).rem_euclid(54.0);
                let x = (a * wide + t * self.wind * (2.0 + 2.6 * v) + 4.0 * (t * 1.1 + a * 30.0).sin()).rem_euclid(wide);
                let ch = if (t * 3.0 + v * 20.0).sin() > 0.0 { b'*' } else if autumn { b'~' } else { b'\'' };
                canvas.put((rows - 55.0 + y) as i32, x as i32, ch, times(colors[(v * 3.0) as usize], self.tint), PLAIN);
            }
        }
        if self.season == Season::Summer && matches!(self.phase, Phase::Night | Phase::Dusk) && calm {
            for [a, b, v] in drops(70, 6) {
                let glow = (t * 1.3 + v * 50.0).sin();
                if glow > 0.15 {
                    let (r, c) = (rows * (0.62 + 0.3 * b) + 3.0 * (t * 0.5 + v * 9.0).sin(), a * wide + 8.0 * (t * 0.3 + b * 20.0).sin());
                    canvas.put(r as i32, c as i32, b'*', scale([215.0, 255.0, 110.0], glow as f32), Ink { glow: 1.3, ..PLAIN });
                }
            }
        }
        if self.phase != Phase::Night && calm && self.birds && self.season != Season::Winter {
            let rgb = if self.phase == Phase::Day { [170.0, 185.0, 205.0] } else { [150.0, 125.0, 140.0] };
            for flock in 0..2 {
                let x = (t * 7.5 + flock as f64 * 230.0).rem_euclid(wide + 200.0) as i32 - 20;
                let y = 17.0 + flock as f64 * 9.0 + 2.0 * (t * 0.2 + flock as f64).sin();
                for (i, (dx, dy)) in [(0, 0), (-4, 1), (-4, -1), (-8, 2), (-8, -2)].into_iter().take(5 - 2 * flock).enumerate() {
                    let wings = if ((t * 3.0) as i64 + i as i64) % 2 == 1 { "\\v/" } else { "-v-" };
                    canvas.text(y as i32 + dy, x + dx, wings, rgb);
                }
            }
        }
    }

    fn particles(&self, canvas: &mut Canvas, t: f64, name: &str, at: [f64; 2]) {
        let (rows, wide) = (self.rows as f64, WIDE as f64);
        let glowing = |glow: f32| Ink { glow, ..PLAIN };
        match name {
            "smoke" => {
                for i in 0..26 {
                    let age = (t * 0.16 + i as f64 / 26.0).rem_euclid(1.0);
                    let r = rows - SCENE_ROWS as f64 + at[1] - age * 19.0;
                    // steady at the chimney
                    let c = at[0] + age.powf(1.3) * 18.0 * self.wind + 1.6 * (age * 4.0).min(1.0) * (age * 9.0 + t * 0.6).sin();
                    let rgb = scale(times([205.0, 205.0, 215.0], self.tint), 1.0 - 0.6 * age as f32);
                    for dx in [-1.0, 0.0, 1.0] {
                        let ink = Ink { fill: 0.5 * (1.0 - age as f32), ..PLAIN };
                        canvas.put((r + 0.4 * dx) as i32, (c + dx * (1.0 + age)) as i32, b"O0oo*~.."[((age * 8.0) as usize).min(7)], rgb, ink);
                    }
                }
            }
            "bubbles" => {
                for [a, b, v] in drops(110, 8) {
                    let y = (b * rows - t * (3.0 + 5.0 * v)).rem_euclid(rows);
                    let x = (a * wide + 1.6 * (t * 1.4 + a * 40.0).sin()).rem_euclid(wide);
                    canvas.put(y as i32, x as i32, b".oO"[(v * 3.0) as usize], scale([165.0, 225.0, 245.0], 0.5 + 0.5 * v as f32), glowing(0.15));
                }
            }
            "plankton" => {
                for [a, b, v] in drops(120, 12) {
                    let blink = (t * 0.9 + v * 40.0).sin().max(0.0) as f32;
                    let x = (a * wide + t * (0.6 + v)).rem_euclid(wide);
                    canvas.put((rows * b + 2.0 * (t * 0.3 + a * 20.0).sin()) as i32, x as i32, b'.', scale([150.0, 255.0, 230.0], 0.25 + 0.75 * blink), glowing(0.8));
                }
            }
            "embers" => {
                for [a, b, v] in drops(190, 9) {
                    let y = (b * rows - t * (3.5 + 6.0 * v)).rem_euclid(rows);
                    let x = (a * wide + 3.0 * (t * 0.9 + b * 30.0).sin()).rem_euclid(wide);
                    let light = (0.45 + y / rows * 0.7).clamp(0.0, 1.0) as f32;
                    canvas.put(y as i32, x as i32, b".*'"[(v * 3.0) as usize], scale([255.0, 150.0, 50.0], light), glowing(0.9));
                }
            }
            "spores" => {
                for [a, b, v] in drops(95, 10) {
                    let x = (a * wide + t * self.wind * (0.8 + v)).rem_euclid(wide);
                    let y = rows * (0.5 + 0.42 * b) + 2.0 * (t * 0.4 + a * 20.0).sin();
                    canvas.put(y as i32, x as i32, b'.', scale([255.0, 225.0, 140.0], (0.55 + 0.45 * (t + v * 30.0).sin()) as f32), glowing(0.7));
                }
            }
            "dust" => {
                for [a, b, v] in drops(150, 11) {
                    let x = (a * wide + t * self.wind * (8.0 + 12.0 * v)).rem_euclid(wide);
                    let rgb = scale(times([225.0, 150.0, 100.0], self.tint), 0.5 + 0.5 * v as f32);
                    canvas.put((rows * (0.62 + 0.36 * b)) as i32, x as i32, if v < 0.5 { b'.' } else { b'-' }, rgb, PLAIN);
                }
            }
            "meteor" => {
                let (slot, into) = ((t / 31.0).floor(), t.rem_euclid(31.0));
                if into < 1.6 {
                    let mut dice = Dice::new(slot as u64);
                    let (x, y) = (dice.whole(160..300) as f64 - into * 70.0, dice.whole(3..10) as f64 + into * 17.0);
                    for i in 0..24 {
                        let rgb = scale([255.0, 190.0, 110.0], 1.0 - i as f32 / 26.0);
                        canvas.put((y - i as f64 * 0.24) as i32, (x + i as f64) as i32, if i < 2 { b'@' } else { b'=' }, rgb, glowing(1.4));
                    }
                }
            }
            "rain" => self.rain(canvas, t, 0.7, [140.0, 190.0, 255.0]),
            "snow" => self.snow(canvas, t, 0.7),
            _ => {}
        }
    }
}

/// The whole number `v` brought into 0..n.
fn wrap(v: f64, n: i32) -> i32 {
    (v.rem_euclid(n as f64) as i32).min(n - 1)
}

/// `n` places as three random numbers from 0 to 1, the same ones for the same seed.
fn drops(n: usize, seed: u64) -> impl Iterator<Item = [f64; 3]> {
    let mut dice = Dice::new(seed + 77);
    (0..n).map(move |_| [dice.unit() as f64, dice.unit() as f64, dice.unit() as f64])
}

/// Cells for a smooth shape: `color(half_row, column)` is asked for both halves of each character.
fn halves(rows: std::ops::Range<i32>, cols: std::ops::Range<i32>, color: impl Fn(i32, i32) -> Option<Rgb>, ch: impl Fn(i32, i32) -> u8) -> Vec<Cell> {
    let mut out = Vec::new();
    for r in rows {
        for c in cols.clone() {
            let pair = [color(2 * r, c), color(2 * r + 1, c)];
            if pair != [None, None] {
                out.push(Cell { r, c, ch: ch(r, c), rgb: pair.map(Option::unwrap_or_default), on: pair.map(|p| p.is_some()), up: 0.0, shine: false });
            }
        }
    }
    out
}

/// A heap of round puffs with a flat base, lit from above.
fn make_cloud(dice: &mut Dice, i: usize, count: usize, color: Rgb, light: f32) -> Cloud {
    let thick = count > 12;
    let (w, h) = (dice.whole(40..if thick { 92 } else { 72 }), dice.whole(9..if thick { 15 } else { 13 }));
    let (wf, hf) = (w as f32, h as f32);
    let puffs: Vec<[f32; 4]> = (0..16)
        .map(|_| {
            let (cx, rx) = (dice.between(0.14, 0.86) * wf, (dice.between(0.07, 0.17) * wf).min(hf * 0.72));
            let ry = rx * 0.5 * dice.between(0.8, 1.2);
            let cy = (hf * 0.86 - ry * 0.4 - dice.unit() * hf * 0.6 * (1.0 - (cx / wf - 0.5).abs() * 2.0)).max(ry + 0.3);
            [cx, cy, rx, ry]
        })
        .collect();
    // how solid the cloud is at a place, and how bright
    let at = |half: i32, c: i32| {
        let (y, x) = (half as f32 / 2.0, c as f32);
        let (mut body, mut lit) = (0.0, 0.0);
        for [cx, cy, rx, ry] in &puffs {
            let puff = 1.0 - ((x - cx) / rx).powi(2) - ((y - cy) / ry).powi(2);
            if puff > body {
                (body, lit) = (puff, 0.72 - 0.34 * (y - cy) / ry);
            }
        }
        (body * ((hf * 0.95 - y) / 1.2).clamp(0.0, 1.0), lit.clamp(0.32, 1.1))
    };
    let shape = halves(0..h, 0..w, |r, c| Some(at(r, c)).filter(|p| p.0 > 0.03).map(|p| scale(color, p.1 * light)), |_, _| b'.');
    let down = dice.whole(0..if thick { 16 } else { 22 });
    let cells = shape
        .into_iter()
        .map(|mut a| {
            let (one, two) = (at(2 * a.r, a.c), at(2 * a.r + 1, a.c));
            let bright = (one.1 + two.1) / 2.0;
            a.ch = b".,:;~+=xoO"[(bright * 9.0).clamp(0.0, 9.0) as usize];
            a.r += down;
            let edge = if a.on == [true; 2] { 1.0 } else { 0.5 };
            (a, (one.0.max(two.0) * 3.5).clamp(0.25, 0.94) * edge)
        })
        .collect();
    Cloud { cells, x: (i as f64 + dice.unit() as f64 * 0.8) / count as f64 * (WIDE + 110) as f64, speed: dice.between(0.6, 1.5) as f64 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::parse;
    use std::{fs, path::Path};

    fn file(name: &str) -> SceneFile {
        parse(&fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../scenes/{name}.txt"))).unwrap())
    }

    fn all() -> Vec<String> {
        let dir = fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../scenes")).unwrap();
        dir.map(|e| e.unwrap().path().file_stem().unwrap().to_str().unwrap().to_owned()).collect()
    }

    fn conditions(phase: Phase, season: Season, code: i64, wind: f64) -> Conditions {
        let weather = Weather { code, wind, temp: 8.0, ..Weather::default() };
        let day = NaiveDate::from_ymd_opt(2026, 10, 12).unwrap();
        Conditions { phase, season, weather: Some(weather), day, hour: 12.0, sun: (7.0, 18.0), seasons: true, particles: true }
    }

    fn usual() -> Conditions {
        conditions(Phase::Day, Season::Summer, 1, 12.0)
    }

    fn picture(w: &World, t: f64) -> Canvas {
        let mut c = Canvas::new(90);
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
                                let w = World::new(90, &file, &conditions(phase, season, code, 12.0));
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
            let w = World::new(90, &file(&name), &usual());
            assert!(changed(&picture(&w, 1.0), &picture(&w, 3.0)) > 50, "{name}");
        }
    }

    #[test]
    fn trees_sway_at_the_top_and_stand_at_the_bottom() {
        let mut file = file("489830");
        file.layers.retain(|l| l.is("foliage", "pine"));
        file.layers.truncate(1);
        file.head.insert("sky".into(), "off".into());
        let w = World::new(90, &file, &conditions(Phase::Day, Season::Summer, 1, 40.0));
        let frames: Vec<Canvas> = (0..20).map(|t| picture(&w, t as f64 / 2.0)).collect();
        let row = |c: &Canvas, r: i32| c.cells[r as usize * COLS..][..COLS].iter().map(|x| x.ch as u8).collect::<Vec<_>>();
        let (top, bottom) = (file.layers[0].r0 + 2, file.layers[0].r0 + 1 + file.layers[0].h);
        assert!(frames.iter().any(|f| row(f, top) != row(&frames[0], top)));
        assert!(frames.iter().all(|f| row(f, bottom) == row(&frames[0], bottom)));
    }

    #[test]
    fn weather_and_season_change_the_picture() {
        let file = file("413150");
        let base = picture(&World::new(90, &file, &usual()), 5.0);
        let day = Phase::Day;
        for now in [
            conditions(day, Season::Summer, 63, 12.0),
            conditions(day, Season::Summer, 73, 12.0),
            conditions(day, Season::Summer, 45, 12.0),
            conditions(day, Season::Winter, 1, 12.0),
            conditions(day, Season::Autumn, 1, 12.0),
        ] {
            assert!(changed(&base, &picture(&World::new(90, &file, &now), 5.0)) > 100);
        }
    }

    #[test]
    fn water_mirrors_the_scene() {
        let c = picture(&World::new(90, &file("default"), &usual()), 3.0);
        assert!(c.cells.iter().filter(|x| x.water > 0.0).count() > 500);
    }

    #[test]
    fn absurd_numbers_do_not_crash() {
        let kinds = ["sway amp=1e30", "bob amp=1e30 period=0", "orbit rx=-1e30 period=0", "fly speed=-1e20 span=1e20", "drop speed=1e30 gap=-1e30", "scroll speed=-1e20",
            "flow speed=-1e20", "fall speed=1e30", "swirl squash=0 arms=1e9 speed=1e20", "shimmer amp=1e30", "pulse period=0", "blink period=0 off=-5", "type speed=-5 hold=-9",
            "static n=0 i=-1 fps=1e30", "static r=1e12 c=-1e12", "static r=-1e12 c=1e12"];
        for words in kinds {
            let text = format!("stars: 2000000000\nplants: -1e20\nparticles: smoke@1e30,-1e30 smoke rain snow\n--- layer {words}\nab\ncd\n");
            crate::scene::check(&text);
            let w = World::new(90, &parse(&text), &usual());
            for t in [-1e-17, 0.0, 3.3, 1e7] {
                picture(&w, t);
            }
        }
    }

    #[test]
    fn every_kind_moves_its_layer() {
        for words in [
            "bob amp=3", "orbit rx=9 ry=5 period=5", "fly speed=9", "drop speed=9", "drop speed=-9", "scroll", "swirl speed=4", "shimmer",
            "pulse period=3", "flicker", "blink period=2 off=1", "type speed=5 hold=2",
        ] {
            let text = format!("sky: off\ncolors: a=#ff00ff b=#00ffff\n--- layer {words} r=40 c=100\nabcdefghij\nabcdefghij\n--- keys\nababababab\nbababababa\n");
            let w = World::new(90, &parse(&text), &usual());
            let first = picture(&w, 0.3);
            assert!((1..9).any(|t| changed(&first, &picture(&w, t as f64 * 0.7)) > 0), "{words}");
        }
    }
}
