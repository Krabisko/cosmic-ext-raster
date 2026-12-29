//! What a turning disc can have on top, each on its own switch: rare events that go by the clock
//! on the wall, and stars hidden until the cursor's light finds them.

use super::World;
use crate::canvas::{Canvas, Dice, Glyph, Ink, PLAIN, mix};
use crate::scene::{Cell, Kind, Layer, Rgb, scene_rows};
use std::f32::consts::PI;
use std::f64::consts::TAU;

#[derive(Clone, Copy, Debug)]
pub struct Extras {
    pub detail: bool,
    pub variables: bool,
    pub reveal: bool,
    /// Seconds from one shooting star to the next.
    pub shoot: f64,
    /// Seconds from one comet, supernova and lens to the next, 0 = none.
    pub events: [f64; 3],
}

impl Default for Extras {
    fn default() -> Self {
        Self { detail: false, variables: false, reveal: false, shoot: 23.0, events: [0.0; 3] }
    }
}

pub const COMET: usize = 0;
pub const SUPERNOVA: usize = 1;
pub const LENS: usize = 2;
/// Layers of a scene file with `every=`.
pub const OWN: usize = 3;
/// How long each lasts, in seconds.
const LASTS: [f64; 3] = [1200.0, 1800.0, 180.0];

/// Which time round an event is in and how far along it is, 0..1. It starts at a different
/// moment each time, and the same clock always gives the same answer.
pub(super) fn when(kind: usize, clock: f64, every: f64) -> Option<(u64, f32)> {
    occurrence(kind, clock, every, LASTS[kind])
}

/// `when`, for something that lasts `lasts` seconds.
fn occurrence(seed: usize, clock: f64, every: f64, lasts: f64) -> Option<(u64, f32)> {
    if every <= 0.0 {
        return None;
    }
    let slot = (clock / every).floor();
    let lasts = lasts.clamp(0.1, every * 0.8);
    let mut dice = Dice::new(slot as i64 as u64 ^ ((seed as u64) << 48));
    let along = (clock - slot * every - dice.unit() as f64 * (every - lasts)) / lasts;
    (0.0..1.0).contains(&along).then_some((slot as i64 as u64, along as f32))
}

/// Colour kept as it is, whatever the desktop's colours are.
fn own(canvas: &mut Canvas, r: i32, c: i32, ch: u8, rgb: Rgb, ink: Ink) {
    canvas.put(r, c, ch, rgb, ink);
    if let Some(cell) = canvas.at(r, c) {
        cell.pad1 = 1.0;
    }
}

impl World {
    /// The time to draw a layer at. One with `every=` (minutes) and `lasts=` (seconds) is only there
    /// now and then, and counts its time from the moment it appeared.
    pub(super) fn layer_time(&self, canvas: &Canvas, a: &Layer, t: f64) -> Option<f64> {
        let Some(every) = a.get("every") else { return Some(t) };
        let every = (every as f64 * 60.0).max(1.0);
        let lasts = (a.or("lasts", 30.0) as f64).clamp(0.1, every * 0.8);
        let along = match canvas.force {
            Some((OWN, along)) => along,
            // layers with the same `every` and `lasts` come and go together
            _ => occurrence((every as usize).wrapping_add(4), canvas.clock, every, lasts)?.1,
        };
        Some(along as f64 * lasts)
    }

    pub(super) fn event(&self, canvas: &Canvas, kind: usize) -> Option<(u64, f32)> {
        match canvas.force {
            Some((forced, along)) if forced == kind => Some((7, along)),
            _ => when(kind, canvas.clock, self.extra.events[kind]),
        }
    }

    /// A small comet crossing the open sky above, with a straight blue tail and a curved pale one,
    /// both pointing away from a sun far below.
    pub(super) fn comet(&self, canvas: &mut Canvas) {
        let Some((slot, along)) = self.event(canvas, COMET) else { return };
        let mut dice = Dice::new(slot ^ 0xc0);
        let left = dice.unit() < 0.5;
        // places on the usual grid, away from the clock in the middle
        let (c0, r0) = (dice.between(14.0, 40.0) + if left { 0.0 } else { 205.0 }, dice.between(20.0, 32.0));
        let (c, r) = (c0 + 55.0 * along, r0 - 6.0 * along);
        let bright = (along * PI).sin().powf(0.4);
        let fine = self.fine as f32;
        let mut put = |x: f32, y: f32, ch: u8, rgb: Rgb, glow: f32| {
            own(canvas, (y * fine).round() as i32, (x * fine).round() as i32, ch, rgb.map(|v| v * bright), Ink { glow: glow * bright, ..PLAIN });
        };
        let steps = (22.0 * fine) as i32;
        for i in (1..=steps).rev() {
            let f = i as f32 / steps as f32;
            let fade = (1.0 - f).powf(0.7);
            // ion tail: straight
            put(c - 26.0 * f, r - 9.0 * f, if f < 0.4 { b'=' } else { b'-' }, [110.0, 150.0, 255.0].map(|v| v * fade), 0.4 * fade);
            // dust tail: bends back the way it came
            let ch = if f < 0.35 { b':' } else { b'.' };
            put(c - 16.0 * f - 6.0 * f * f, r - 10.0 * f + 4.0 * f * f, ch, [215.0, 190.0, 145.0].map(|v| v * fade), 0.25 * fade);
        }
        put(c, r, b'@', [235.0, 245.0, 255.0], 2.0);
    }

    /// One star of the disc brightens over minutes and cools from blue-white to amber.
    pub(super) fn supernova(&self, canvas: &Canvas) -> Option<(&Layer, &Cell, Rgb, f32)> {
        let (slot, along) = self.event(canvas, SUPERNOVA)?;
        let (layer, cell) = self.bright_star(slot ^ 0x5a)?;
        let light = if along < 0.15 { (along / 0.15 * PI / 2.0).sin().powi(2) } else if along < 0.2 { 1.0 } else { (-(along - 0.2) * 4.0).exp() * (1.0 - along) / 0.8 };
        let rgb = mix([175.0, 200.0, 255.0], [255.0, 185.0, 110.0], ((along - 0.2) * 2.5).clamp(0.0, 1.0));
        Some((layer, cell, rgb, light))
    }

    /// A bright star of the disc, not in the white core.
    pub(super) fn bright_star(&self, seed: u64) -> Option<(&Layer, &Cell)> {
        let stars: Vec<&Layer> = self.layers.iter().filter(|a| a.kind == Kind::Spin && a.picture.is_empty() && !a.cells.is_empty()).collect();
        if stars.is_empty() {
            return None;
        }
        let mut dice = Dice::new(seed);
        let all: Vec<(&Layer, &Cell)> = stars
            .iter()
            .flat_map(|&a| a.cells.iter().map(move |x| (a, x)))
            .filter(|(a, x)| {
                let rgb = x.rgb[usize::from(!x.on[0])];
                rgb[1] > 100.0 && (x.c - a.c0 - a.w / 2).abs() as f32 > 0.1 * a.w as f32
            })
            .collect();
        (!all.is_empty()).then(|| *dice.pick(&all))
    }

    /// Where the passing mass is now; the shader does the bending.
    pub(super) fn lens(&self, canvas: &mut Canvas) {
        canvas.lens = [0.0; 4];
        let Some((slot, along)) = self.event(canvas, LENS) else { return };
        // open sky near the small galaxies, where there is something to bend
        const SPOTS: [[f32; 2]; 5] = [[38.0, 34.0], [280.0, 26.0], [50.0, 60.0], [272.0, 62.0], [252.0, 14.0]];
        let [c, r] = SPOTS[(slot % 5) as usize];
        let fine = self.fine as f32;
        let drift = (along - 0.5) * 24.0;
        canvas.lens = [(c + drift) * fine, r * fine, 9.0 * fine, (along * PI).sin().powf(0.7)];
    }

    /// Faint stars of the disc that only the cursor's light shows. They turn with the disc.
    pub(super) fn hidden_stars(&self, canvas: &mut Canvas, a: &Layer, t: f64) {
        let Some([lc, lr, bright]) = canvas.lamp.filter(|_| self.extra.reveal) else { return };
        let num = |key: &str, usual: f64| a.get(key).map_or(usual, f64::from);
        let (squash, (ts, tc)) = (num("squash", 1.0), num("tilt", 0.0).to_radians().sin_cos());
        let period = num("period", 300.0).abs().max(0.1);
        let cx = a.get("cx").map_or(a.c0 as f64 + a.w as f64 / 2.0, f64::from);
        let above = (self.rows - scene_rows(canvas.cols) as i32) as f64;
        let cy = 2.0 * a.get("cy").map_or(a.r0 as f64 + a.h as f64 / 2.0, |v| v as f64 + above);
        let reach = 34.0 * self.fine as f32;
        let mut dice = Dice::new(0x41d);
        for _ in 0..(4000.0 * self.fine) as usize {
            let (far, angle) = ((dice.unit() as f64).sqrt() * a.w as f64 / 2.0, dice.unit() as f64 * TAU + TAU * t / period);
            let kind = dice.unit();
            let (y, x) = angle.sin_cos();
            let (x, y) = (x * far, y * far * squash);
            let (c, r) = (cx + x * tc - y * ts, (cy + x * ts + y * tc) / 2.0);
            let near = 1.0 - ((c as f32 - lc).powi(2) + ((r as f32 - lr) * 2.0).powi(2)) / (reach * reach);
            if near <= 0.0 {
                continue;
            }
            let rgb = [200.0, 215.0, 255.0].map(|v| v * bright * near * (0.45 + 0.55 * kind));
            let ch = if kind > 0.92 { b'+' } else if kind > 0.5 { b'\'' } else { b'.' };
            // never darker than what is there
            if canvas.at(r.floor() as i32, c.floor() as i32).is_some_and(|x: &mut Glyph| rgb[1] > x.low[1]) {
                canvas.put(r.floor() as i32, c.floor() as i32, ch, rgb, Ink { glow: 0.3 * near, ..PLAIN });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_go_by_the_clock() {
        for kind in 0..3 {
            assert_eq!(when(kind, 1e9, 0.0), None);
            let seen: Vec<bool> = (0..86_400).step_by(30).map(|t| when(kind, 1.7e9 + t as f64, 14_400.0).is_some()).collect();
            let share = seen.iter().filter(|s| **s).count() as f64 / seen.len() as f64;
            assert!(share > 0.0 && share < 0.2, "{kind} {share}");
            assert_eq!(when(kind, 1.7e9, 60.0), when(kind, 1.7e9, 60.0));
        }
    }
}
