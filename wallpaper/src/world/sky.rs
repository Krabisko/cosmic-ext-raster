//! Background, stars, sun, moon and clouds.

use super::{Conditions, World};
use crate::canvas::{Canvas, Dice, Ink, PLAIN, add, mix, scale, times};
use crate::scene::{COLS, Cell, Rgb};
use crate::times::{Phase, moon};
use crate::weather::Icon;
use std::f64::consts::{PI, TAU};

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

pub(super) struct Star {
    pub(super) r: i32,
    pub(super) c: i32,
    pub(super) ch: u8,
    pub(super) offset: f64,
    pub(super) rgb: Rgb,
}

pub(super) struct Cloud {
    pub(super) cells: Vec<(Cell, f32)>,
    pub(super) x: f64,
    pub(super) speed: f64,
}

/// Cells for a smooth shape: `color(half_row, column)` is asked for both halves of each character.
pub(super) fn halves(rows: std::ops::Range<i32>, cols: std::ops::Range<i32>, color: impl Fn(i32, i32) -> Option<Rgb>, ch: impl Fn(i32, i32) -> u8) -> Vec<Cell> {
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
pub(super) fn make_cloud(dice: &mut Dice, i: usize, count: usize, color: Rgb, light: f32, fine: f64) -> Cloud {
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
        let (y, x) = (half as f32 / 2.0 / fine as f32, c as f32 / fine as f32);
        let (mut body, mut lit) = (0.0, 0.0);
        for [cx, cy, rx, ry] in &puffs {
            let puff = 1.0 - ((x - cx) / rx).powi(2) - ((y - cy) / ry).powi(2);
            if puff > body {
                (body, lit) = (puff, 0.72 - 0.34 * (y - cy) / ry);
            }
        }
        (body * ((hf * 0.95 - y) / 1.2).clamp(0.0, 1.0), lit.clamp(0.32, 1.1))
    };
    let scaled = |v: i32| (v as f64 * fine).round() as i32;
    let shape = halves(0..scaled(h), 0..scaled(w), |r, c| Some(at(r, c)).filter(|p| p.0 > 0.03).map(|p| scale(color, p.1 * light)), |_, _| b'.');
    let down = scaled(dice.whole(0..if thick { 16 } else { 22 }));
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
    Cloud { cells, x: (i as f64 + dice.unit() as f64 * 0.8) / count as f64 * (COLS + 110) as f64, speed: dice.between(0.6, 1.5) as f64 }
}

impl World {
    /// Smooth sky, or the scene's own colours from its `back` header.
    pub(super) fn backdrop(&mut self, mut stops: [Rgb; 3], back: Option<[Rgb; 3]>, shade: f32) {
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
            for c in 0..self.still.cols {
                let mut color = color;
                if self.sky && self.phase == Phase::Night && clear {
                    // Milky Way
                    let (y, x) = (half as f32 / 2.0 / self.fine as f32, c as f32 / self.fine as f32);
                    let band = (-((y * 2.1 + (x - 90.0) * 0.55 - 70.0) / 34.0).powi(2)).exp();
                    let wisps = 0.6 + 0.4 * (x * 0.09 + 2.0 * (y * 0.21).sin()).sin() * (y * 0.33 - x * 0.04).sin();
                    color = add(color, scale([24.0, 24.0, 44.0], band * wisps));
                }
                let cell = &mut self.still.cells[half / 2 * self.still.cols + c];
                *(if half % 2 == 0 { &mut cell.top } else { &mut cell.low }) = color;
            }
        }
    }

    pub(super) fn make_disc(&mut self, now: &Conditions, clear: bool) {
        let (sunrise, sunset) = now.sun;
        let up = (sunrise..=sunset).contains(&now.hour);
        let done = if up { (now.hour - sunrise) / (sunset - sunrise) } else { (now.hour - sunset).rem_euclid(24.0) / (24.0 - sunset + sunrise) };
        let (cx, cy) = (18.0 + done * (COLS - 36) as f64, self.tall * (0.42 - 0.30 * (PI * done).sin()));
        let lit = moon(now.day);
        let shade = if clear { 1.0 } else { 0.45 };
        self.sun = up.then_some((cy, cx));
        self.disc_glow = if up { 0.9 } else { 0.45 } * shade;
        let color = |r: i32, c: i32| -> Option<Rgb> {
            // r in half characters
            let (x, y) = ((c as f64 / self.fine - cx) / 11.5, ((r as f64 / 2.0 + 0.25) / self.fine - cy) / 5.75);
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
        let at = |v: i32| (v as f64 * self.fine).round() as i32;
        self.disc = halves(at(cy as i32 - 7)..at(cy as i32 + 8), at(cx as i32 - 14)..at(cx as i32 + 16), color, |r, c| if (r + c) % 3 == 0 { b'%' } else { b'@' });
    }

    pub(super) fn sky_layer(&self, canvas: &mut Canvas, t: f64) {
        for star in &self.stars {
            let glow = 0.45 + 0.4 * (t * 0.8 + star.offset * 7.0).sin() * (t * 0.31 + star.offset).sin();
            let rgb = scale(star.rgb, (glow + 0.2).clamp(0.15, 1.0) as f32);
            // A star never darkens the sky.
            if canvas.at(star.r, star.c).is_some_and(|sky| sky.low[1] > rgb[1]) {
                continue;
            }
            canvas.put(star.r, star.c, star.ch, rgb, Ink { glow: 0.25, ..PLAIN });
        }
        let (slot, into) = ((t / 23.0).floor(), t.rem_euclid(23.0)); // now and then a shooting star
        if !self.stars.is_empty() && (self.phase == Phase::Night || !self.sky) && into < 0.9 {
            let mut dice = Dice::new(slot as u64);
            let (x, y) = (dice.whole(60..290) as f64 - into * 70.0, dice.whole(3..18) as f64 + into * 14.0);
            for i in 0..(14.0 * self.fine) as i32 {
                let i = i as f64 / self.fine;
                let rgb = [255.0 * (1.0 - i as f32 / 15.0); 3];
                canvas.dot(y - i * 0.2, x + i, b'-', rgb, Ink { glow: 0.7, ..PLAIN });
            }
        }
        if let Some((sy, sx)) = self.sun.filter(|_| matches!(self.icon, Icon::Clear | Icon::Partly)) {
            // slowly turning rays
            let reach = 2.1 + 0.35 * (t * 0.7).sin();
            let far = |v: f64| (v * self.fine).round() as i32;
            for y in far(-15.0)..=far(15.0) {
                for x in far(-30.0)..=far(30.0) {
                    let (y, x) = (y as f64 / self.fine, x as f64 / self.fine);
                    let far = (x / 11.5).hypot(y / 5.75);
                    if far > 1.25 && far < reach && ((y * 2.0).atan2(x) * 9.0 + t * 0.25).sin() > 0.72 {
                        let rgb = scale([255.0, 220.0, 130.0], (1.3 - 0.4 * far) as f32);
                        canvas.dot(sy + y, sx + x, if far < 1.6 { b'+' } else { b'.' }, rgb, PLAIN);
                    }
                }
            }
        }
        for a in &self.disc {
            canvas.put_pair(a.r, a.c, a.ch, a.rgb, a.on, Ink { fill: 1.0, glow: self.disc_glow, body: 0.9, ..PLAIN });
        }
        let (slot, into) = ((t / 19.0).floor(), t.rem_euclid(19.0));
        let bolt = self.icon == Icon::Storm && into < 0.5;
        for cloud in &self.clouds {
            let x = (((cloud.x + t * cloud.speed * self.wind).rem_euclid((COLS + 110) as f64) - 96.0) * self.fine) as i32;
            let light = if bolt { 1.35 } else { 1.0 };
            for (a, fill) in &cloud.cells {
                canvas.put_pair(a.r, a.c + x, a.ch, a.rgb.map(|v| scale(v, light)), a.on, Ink { fill: *fill, body: 0.9, ..PLAIN });
            }
        }
        if bolt {
            let mut dice = Dice::new(slot as u64);
            let mut c = (dice.whole(30..COLS as i32 - 30) as f64 * self.fine) as i32;
            for r in (10.0 * self.fine) as i32..(42.0 * self.fine) as i32 {
                let step = dice.whole(-1..2);
                c += step;
                canvas.put(r, c, b"/|\\"[(step + 1) as usize], [235.0, 235.0, 255.0], Ink { glow: 2.6 * (1.0 - into as f32), ..PLAIN });
            }
        }
    }
}
