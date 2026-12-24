//! The grid of characters a frame is drawn on, and small number helpers.

use crate::scene::{COLS, Rgb};
use std::ops::Range;

/// Brightness of the colour behind a solid character.
pub const BODY: f32 = 0.62;

/// One character as the shader reads it.
#[repr(C)]
#[derive(Clone, Copy, Default, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Glyph {
    pub fg: Rgb,
    pub ch: f32,
    /// Colour behind the upper and lower half.
    pub top: Rgb,
    pub pad0: f32,
    pub low: Rgb,
    pub pad1: f32,
    pub light: Rgb,
    /// Row of the waterline, 0 = dry.
    pub water: f32,
}

#[derive(Clone)]
pub struct Canvas {
    pub rows: usize,
    pub cols: usize,
    /// Draw coloured squares, two per cell, instead of characters.
    pub pixels: bool,
    pub cells: Vec<Glyph>,
}

/// Which halves of a cell a lone character fills as pixels, and how solidly.
fn dot(ch: u8) -> ([bool; 2], f32) {
    match ch {
        b'.' | b',' | b'_' | b'-' | b'v' => ([false, true], 0.9),
        b'\'' | b'"' | b'+' | b'~' | b'o' | b':' => ([true, false], 0.9),
        b'|' | b'/' => ([true; 2], 0.45), // rain
        _ => ([true; 2], 0.9),
    }
}

/// How a character is put on the canvas.
#[derive(Clone, Copy)]
pub struct Ink {
    /// 0 = only the character, 1 = solid, between = see-through.
    pub fill: f32,
    /// Light given off.
    pub glow: f32,
    pub water: i32,
    pub body: f32,
    /// Meant to be read, so it stays a character among pixels.
    pub text: bool,
}

pub const PLAIN: Ink = Ink { fill: 0.0, glow: 0.0, water: 0, body: BODY, text: false };

impl Canvas {
    pub fn new(rows: usize, cols: usize, pixels: bool) -> Self {
        Self { rows, cols, pixels, cells: vec![Glyph::default(); rows * cols] }
    }

    /// How much finer than the usual grid this one is.
    pub fn fine(&self) -> f64 {
        self.cols as f64 / COLS as f64
    }

    /// One small thing at a place on the usual grid. It gets smaller on a fine grid, but shines the same.
    pub fn dot(&mut self, r: f64, c: f64, ch: u8, rgb: Rgb, ink: Ink) {
        let fine = self.fine();
        self.put((r * fine).floor() as i32, (c * fine).floor() as i32, ch, rgb, Ink { glow: ink.glow * (fine * fine) as f32, ..ink });
    }

    pub fn copy_from(&mut self, other: &Canvas) {
        self.cells.copy_from_slice(&other.cells);
    }

    #[inline]
    pub fn at(&mut self, r: i32, c: i32) -> Option<&mut Glyph> {
        let inside = r >= 0 && c >= 0 && (r as usize) < self.rows && (c as usize) < self.cols;
        inside.then(|| &mut self.cells[r as usize * self.cols + c as usize])
    }

    /// One colour for the whole character.
    #[inline]
    pub fn put(&mut self, r: i32, c: i32, ch: u8, rgb: Rgb, ink: Ink) {
        self.put_pair(r, c, ch, [rgb; 2], [true; 2], ink);
    }

    /// Separate colours for the upper and lower half; `on` says which halves exist.
    #[inline]
    pub fn put_pair(&mut self, r: i32, c: i32, ch: u8, pair: [Rgb; 2], on: [bool; 2], ink: Ink) {
        let (mut ch, mut pair, mut on, mut ink) = (ch, pair, on, ink);
        if self.pixels && !ink.text {
            if ink.fill == 0.0 {
                let (halves, fill) = dot(ch);
                on = [on[0] && halves[0], on[1] && halves[1]];
                ink.fill = fill;
                ink.water = self.at(r, c).map_or(0, |cell| cell.water as i32);
            }
            (ch, ink.body) = (0, 0.95);
            pair = pair.map(|rgb| rgb.map(|v| v.clamp(0.0, 255.0))); // moving light can be brighter than white
        }
        let Some(cell) = self.at(r, c) else { return };
        let rgb = match on {
            [true, false] => pair[0],
            [false, true] => pair[1],
            _ => mix(pair[0], pair[1], 0.5),
        };
        cell.ch = ch as f32;
        cell.fg = rgb.map(|v| v * 1.08 + 8.0);
        if ink.fill > 0.0 {
            for (back, (color, on)) in [&mut cell.top, &mut cell.low].into_iter().zip(pair.into_iter().zip(on)) {
                if on {
                    *back = add(scale(*back, 1.0 - ink.fill), scale(color, ink.body * ink.fill));
                }
            }
            if on[0] || on[1] {
                cell.light = scale(cell.light, 1.0 - ink.fill);
            }
            cell.water = ink.water as f32;
        }
        if ink.glow != 0.0 {
            cell.light = add(cell.light, scale(rgb, ink.glow));
        }
    }

    pub fn text(&mut self, r: i32, c: i32, text: &str, rgb: Rgb) {
        for (i, ch) in text.bytes().enumerate() {
            self.put(r, c + i as i32, ch, rgb, PLAIN);
        }
    }
}

/// Fade a character towards a colour.
#[inline]
pub fn mist(cell: &mut Glyph, amount: f32, rgb: Rgb) {
    cell.fg = mix(cell.fg, rgb, amount);
    cell.top = mix(cell.top, rgb, amount);
    cell.low = mix(cell.low, rgb, amount);
}

#[inline]
pub fn scale(a: Rgb, f: f32) -> Rgb {
    [a[0] * f, a[1] * f, a[2] * f]
}

#[inline]
pub fn add(a: Rgb, b: Rgb) -> Rgb {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

#[inline]
pub fn times(a: Rgb, b: Rgb) -> Rgb {
    [a[0] * b[0], a[1] * b[1], a[2] * b[2]]
}

#[inline]
pub fn mix(a: Rgb, b: Rgb, f: f32) -> Rgb {
    [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f, a[2] + (b[2] - a[2]) * f]
}

/// Small repeatable random numbers (SplitMix64).
pub struct Dice(u64);

impl Dice {
    pub fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ 0x5bf0_3635)
    }

    pub fn bits(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let z = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// 0 up to, not including, 1.
    pub fn unit(&mut self) -> f32 {
        (self.bits() >> 40) as f32 / (1u64 << 24) as f32
    }

    pub fn between(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.unit()
    }

    pub fn whole(&mut self, range: Range<i32>) -> i32 {
        range.start + (self.bits() % (range.end - range.start).max(1) as u64) as i32
    }

    pub fn pick<'a, T>(&mut self, list: &'a [T]) -> &'a T {
        &list[(self.bits() % list.len() as u64) as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solid_covers_and_glass_does_not() {
        let mut c = Canvas::new(2, 320, false);
        c.put(0, 0, b'#', [100.0; 3], Ink { fill: 1.0, glow: 1.0, ..PLAIN });
        assert_eq!((c.cells[0].top, c.cells[0].light), ([62.0; 3], [100.0; 3]));
        c.put_pair(0, 0, b'x', [[0.0; 3], [200.0; 3]], [false, true], Ink { fill: 0.5, ..PLAIN });
        assert_eq!((c.cells[0].top, c.cells[0].low, c.cells[0].light), ([62.0; 3], [93.0; 3], [50.0; 3]));
        c.put(5, 400, b'x', [1.0; 3], PLAIN); // outside: ignored
    }

    #[test]
    fn pixels_have_no_characters_but_text_stays() {
        let mut c = Canvas::new(1, 320, true);
        c.put(0, 0, b'#', [100.0; 3], Ink { fill: 1.0, ..PLAIN });
        c.put(0, 1, b'.', [100.0; 3], PLAIN);
        c.put(0, 2, b'A', [100.0; 3], Ink { text: true, ..PLAIN });
        assert_eq!([0, 1, 2].map(|i| c.cells[i].ch as u8), [0, 0, b'A']);
        assert_eq!([c.cells[0].top, c.cells[1].top, c.cells[1].low].map(|v| v[0].floor()), [95.0, 0.0, 85.0]);
        assert_eq!(c.cells[2].low, [0.0; 3]);
    }

    #[test]
    fn dice_repeat_and_stay_in_range() {
        let (mut a, mut b) = (Dice::new(4), Dice::new(4));
        for _ in 0..1000 {
            let v = a.unit();
            assert!((0.0..1.0).contains(&v) && v == b.unit());
            assert!((3..9).contains(&a.whole(3..9)) && (3..9).contains(&b.whole(3..9)));
        }
    }
}
