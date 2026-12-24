//! Small things in the air that a scene asks for by name.

use super::World;
use crate::canvas::{Canvas, Dice, Ink, PLAIN, scale, times};
use crate::scene::{COLS, scene_rows};

/// `n` places as three random numbers from 0 to 1, the same ones for the same seed.
pub(super) fn drops(n: usize, seed: u64) -> impl Iterator<Item = [f64; 3]> {
    let mut dice = Dice::new(seed + 77);
    (0..n).map(move |_| [dice.unit() as f64, dice.unit() as f64, dice.unit() as f64])
}

impl World {
    pub(super) fn particles(&self, canvas: &mut Canvas, t: f64, name: &str, at: [f64; 2]) {
        let (rows, wide) = (self.tall, COLS as f64);
        let glowing = |glow: f32| Ink { glow, ..PLAIN };
        match name {
            "smoke" => {
                let (puffs, beside) = ((26.0 * self.fine) as i32, self.fine.round() as i32);
                for i in 0..puffs {
                    let age = (t * 0.16 + i as f64 / puffs as f64).rem_euclid(1.0);
                    let r = rows - scene_rows(COLS) as f64 + at[1] - age * 19.0;
                    // steady at the chimney
                    let c = at[0] + age.powf(1.3) * 18.0 * self.wind + 1.6 * (age * 4.0).min(1.0) * (age * 9.0 + t * 0.6).sin();
                    let rgb = scale(times([205.0, 205.0, 215.0], self.tint), 1.0 - 0.6 * age as f32);
                    for dx in -beside..=beside {
                        let dx = dx as f64 / beside as f64;
                        let ink = Ink { fill: 0.5 * (1.0 - age as f32), ..PLAIN };
                        canvas.dot(r + 0.4 * dx, c + dx * (1.0 + age), b"O0oo*~.."[((age * 8.0) as usize).min(7)], rgb, ink);
                    }
                }
            }
            "bubbles" => {
                for [a, b, v] in drops(110, 8) {
                    let y = (b * rows - t * (3.0 + 5.0 * v)).rem_euclid(rows);
                    let x = (a * wide + 1.6 * (t * 1.4 + a * 40.0).sin()).rem_euclid(wide);
                    canvas.dot(y, x, b".oO"[(v * 3.0) as usize], scale([165.0, 225.0, 245.0], 0.5 + 0.5 * v as f32), glowing(0.15));
                }
            }
            "plankton" => {
                for [a, b, v] in drops(120, 12) {
                    let blink = (t * 0.9 + v * 40.0).sin().max(0.0) as f32;
                    let x = (a * wide + t * (0.6 + v)).rem_euclid(wide);
                    canvas.dot(rows * b + 2.0 * (t * 0.3 + a * 20.0).sin(), x, b'.', scale([150.0, 255.0, 230.0], 0.25 + 0.75 * blink), glowing(0.8));
                }
            }
            "embers" => {
                for [a, b, v] in drops(190, 9) {
                    let y = (b * rows - t * (3.5 + 6.0 * v)).rem_euclid(rows);
                    let x = (a * wide + 3.0 * (t * 0.9 + b * 30.0).sin()).rem_euclid(wide);
                    let light = (0.45 + y / rows * 0.7).clamp(0.0, 1.0) as f32;
                    canvas.dot(y, x, b".*'"[(v * 3.0) as usize], scale([255.0, 150.0, 50.0], light), glowing(0.9));
                }
            }
            "spores" => {
                for [a, b, v] in drops(95, 10) {
                    let x = (a * wide + t * self.wind * (0.8 + v)).rem_euclid(wide);
                    let y = rows * (0.5 + 0.42 * b) + 2.0 * (t * 0.4 + a * 20.0).sin();
                    canvas.dot(y, x, b'.', scale([255.0, 225.0, 140.0], (0.55 + 0.45 * (t + v * 30.0).sin()) as f32), glowing(0.7));
                }
            }
            "dust" => {
                for [a, b, v] in drops(150, 11) {
                    let x = (a * wide + t * self.wind * (8.0 + 12.0 * v)).rem_euclid(wide);
                    let rgb = scale(times([225.0, 150.0, 100.0], self.tint), 0.5 + 0.5 * v as f32);
                    canvas.dot(rows * (0.62 + 0.36 * b), x, if v < 0.5 { b'.' } else { b'-' }, rgb, PLAIN);
                }
            }
            "meteor" => {
                let (slot, into) = ((t / 31.0).floor(), t.rem_euclid(31.0));
                if into < 1.6 {
                    let mut dice = Dice::new(slot as u64);
                    let (x, y) = (dice.whole(160..300) as f64 - into * 70.0, dice.whole(3..10) as f64 + into * 17.0);
                    for i in 0..(24.0 * self.fine) as i32 {
                        let i = i as f64 / self.fine;
                        let rgb = scale([255.0, 190.0, 110.0], 1.0 - i as f32 / 26.0);
                        canvas.dot(y - i * 0.24, x + i, if i < 2.0 { b'@' } else { b'=' }, rgb, glowing(1.4));
                    }
                }
            }
            "rain" => self.rain(canvas, t, 0.7, [140.0, 190.0, 255.0]),
            "snow" => self.snow(canvas, t, 0.7),
            _ => {}
        }
    }
}
