//! What falls from the sky: rain, snow, fog.

use super::particles::drops;
use super::World;
use crate::canvas::{Canvas, PLAIN, mist, scale, times};
use crate::scene::{COLS, Rgb};
use crate::times::Phase;
use crate::weather::Icon;

/// Number of clouds, tint, cloud brightness.
pub(super) fn overcast(icon: Icon) -> (usize, f32, f32) {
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

impl World {
    pub(super) fn falling(&self, canvas: &mut Canvas, t: f64) {
        let low = |r: usize| ((r as f32 / self.rows as f32 - 0.35) * 1.8).clamp(0.0, 1.0);
        let every = |canvas: &mut Canvas, rgb: Rgb, amount: &dyn Fn(usize, usize) -> f32| {
            for r in (0..self.rows as usize).filter(|r| low(*r) > 0.0) {
                for c in 0..canvas.cols {
                    mist(&mut canvas.cells[r * canvas.cols + c], amount(r, c), rgb);
                }
            }
        };
        if self.icon == Icon::Fog || self.phase == Phase::Dawn {
            let thick = if self.icon == Icon::Fog { 0.62 } else { 0.26 };
            every(canvas, times([188.0, 198.0, 210.0], self.tint), &|r, c| {
                let (y, x) = (r as f64 / self.fine, c as f64 / self.fine);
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

    pub(super) fn rain(&self, canvas: &mut Canvas, t: f64, amount: f32, rgb: Rgb) {
        let (rows, wide, slant) = (self.tall, COLS as f64, 0.3 * (self.wind - 0.5));
        for (near, count, speed, length) in [(0, 330.0, 34.0, 2), (1, 170.0, 62.0, 4)] {
            for [a, b, v] in drops((count * amount) as usize, 1 + near) {
                let y = (b * (rows + 8.0) + t * speed * (1.0 + 0.35 * v)).rem_euclid(rows + 8.0);
                for tail in 0..(length as f64 * self.fine) as i32 {
                    let tail = tail as f64 / self.fine;
                    let y = y - tail;
                    let light = (0.5 + 0.4 * near as f32 + 0.1 * v as f32) * (1.0 - tail as f32 / length as f32 * 0.7);
                    let c = (a * wide - y * slant).rem_euclid(wide);
                    canvas.dot(y, c, if self.wind > 1.1 { b'/' } else { b'|' }, scale(rgb, light), PLAIN);
                }
            }
        }
        for [a, b, v] in drops((110.0 * amount) as usize, 1000 + (t * 6.0) as u64) {
            // splashes
            canvas.dot(rows * (0.84 + 0.15 * b), a * wide, b".o'\""[(v * 4.0) as usize], scale(rgb, 1.05), PLAIN);
        }
    }

    pub(super) fn snow(&self, canvas: &mut Canvas, t: f64, amount: f32) {
        let (rows, wide) = (self.tall, COLS as f64);
        for (depth, (count, speed, chars)) in [(420.0, 4.0, b".."), (240.0, 7.0, b"+*"), (90.0, 11.0, b"*@")].into_iter().enumerate() {
            for [a, b, v] in drops((count * amount) as usize, 20 + depth as u64) {
                let y = (b * rows + t * speed * (1.0 + 0.4 * v)).rem_euclid(rows);
                let x = (a * wide - t * (self.wind - 0.4) * speed * 0.7 + (1.5 + depth as f64) * (t * 0.9 + a * 40.0).sin()).rem_euclid(wide);
                canvas.dot(y, x, chars[(v * 2.0) as usize], scale([248.0, 251.0, 255.0], 0.62 + 0.19 * depth as f32), PLAIN);
            }
        }
    }
}
