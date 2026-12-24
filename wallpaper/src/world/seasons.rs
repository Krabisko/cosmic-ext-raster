//! What a season changes: ground, trees, plants and animals.

use super::particles::drops;
use super::{World, is_lamp};
use crate::canvas::{Canvas, Dice, Ink, PLAIN, scale, times};
use crate::scene::{COLS, Cell, Kind, Layer, Rgb};
use crate::times::{Phase, Season};
use crate::weather::Icon;
use std::collections::HashSet;

/// Ground cover: characters, colours, share of surface cells.
pub(super) fn cover(season: Season) -> (&'static [u8; 3], [Rgb; 2], f32) {
    match season {
        Season::Winter => (b"*#%", [[240.0, 246.0, 255.0], [205.0, 222.0, 245.0]], 0.75),
        Season::Spring => (b"*,'", [[255.0, 170.0, 205.0], [170.0, 235.0, 130.0]], 0.20),
        Season::Summer => (b"'\",", [[235.0, 225.0, 110.0], [150.0, 220.0, 90.0]], 0.12),
        Season::Autumn => (b"*,~", [[240.0, 140.0, 50.0], [205.0, 80.0, 40.0]], 0.40),
    }
}

/// Small swaying plants: shapes from top to bottom, head colours, stem colour.
pub(super) fn plants(season: Season) -> (&'static [&'static [&'static str]], &'static [Rgb], Rgb) {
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

impl World {
    /// Seasonal colours: ground cover on still layers, leaves and snow on trees.
    pub(super) fn dress(&self, layer: &mut Layer, ground: Season, share: f32, seed: u64) {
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

    pub(super) fn plant_layer(&self, start: f32, ground: Season) -> Layer {
        let (shapes, heads, stem) = plants(ground);
        let mut dice = Dice::new(3);
        let mut layer = Layer { kind: Kind::Sway, dry: true, ..Layer::sky() };
        for (key, v) in [("amp", 1.3 * self.fine as f32), ("wave", 0.07 / self.fine as f32), ("fill", 0.0)] {
            layer.numbers.insert(key.into(), v);
        }
        for col in (2..self.still.cols as i32 - 3).step_by(3) {
            if dice.unit() > 0.62 {
                continue;
            }
            let col = col + dice.whole(-1..2);
            let (shape, head) = (*dice.pick(shapes), *dice.pick(heads));
            let foot = dice.whole((self.rows as f32 * start) as i32..self.rows - 1);
            // longer stems on a finer grid
            let more = if shape.len() > 1 { ((self.fine - 1.0) * 2.0).round() as usize } else { 0 };
            let lines: Vec<&str> = shape.iter().take(1).chain(std::iter::repeat_n(&shape[shape.len() / 2], more)).chain(&shape[1..]).copied().collect();
            for (i, line) in lines.iter().enumerate() {
                for (k, ch) in line.bytes().enumerate().filter(|(_, ch)| *ch != b' ') {
                    layer.cells.push(Cell {
                        r: foot - lines.len() as i32 + 1 + i as i32,
                        c: col + k as i32,
                        ch,
                        rgb: [self.tinted(if i == 0 { head } else { stem }); 2],
                        on: [true; 2],
                        up: (lines.len() - i) as f32 / (3 + more) as f32,
                        shine: false,
                    });
                }
            }
        }
        layer.cells.sort_by_key(|a| a.r);
        layer
    }

    /// Leaves, petals, fireflies and birds.
    pub(super) fn life(&self, canvas: &mut Canvas, t: f64) {
        if !self.seasonal {
            return;
        }
        let (rows, wide) = (self.tall, COLS as f64);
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
                canvas.dot(rows - 55.0 + y, x, ch, times(colors[(v * 3.0) as usize], self.tint), PLAIN);
            }
        }
        if self.season == Season::Summer && matches!(self.phase, Phase::Night | Phase::Dusk) && calm {
            for [a, b, v] in drops(70, 6) {
                let glow = (t * 1.3 + v * 50.0).sin();
                if glow > 0.15 {
                    let (r, c) = (rows * (0.62 + 0.3 * b) + 3.0 * (t * 0.5 + v * 9.0).sin(), a * wide + 8.0 * (t * 0.3 + b * 20.0).sin());
                    canvas.dot(r, c, b'*', scale([215.0, 255.0, 110.0], glow as f32), Ink { glow: 1.3, ..PLAIN });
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
                    canvas.text((y as i32 as f64 * self.fine) as i32 + dy, (x as f64 * self.fine) as i32 + dx, wings, rgb);
                }
            }
        }
    }
}
