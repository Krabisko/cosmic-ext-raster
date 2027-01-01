//! The shapes of the big digits and how one turns into the next. Everything is in cells of the 5 by 7 digit grid,
//! so every change works with every style.

use chrono::{DateTime, Local, Timelike};
use raster_common::Config;
use std::f64::consts::PI;

/// Milliseconds a change takes, at the start of each minute.
const TAKES: u32 = 1400;

/// A lit cell: column, row and size (1 = a whole cell).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    pub x: f64,
    pub y: f64,
    pub size: f64,
}

/// How far the change of digits is, 0..1, while there is one to see.
pub fn progress(config: &Config, now: &DateTime<Local>, moving: bool) -> Option<f64> {
    let ms = now.nanosecond() / 1_000_000;
    let since = now.second() * 1000 + ms;
    (moving && config.on.show_clock && config.clock_change != "none" && since < TAKES).then(|| f64::from(since) / f64::from(TAKES))
}

pub fn digit(ch: char, style: &str) -> Vec<(f64, f64)> {
    let rows = if style == "segments" && ch.is_ascii_digit() { segments(ch as usize - '0' as usize) } else { font(ch).map(String::from) };
    let mut out = Vec::new();
    for (r, bits) in rows.iter().enumerate() {
        out.extend(bits.bytes().enumerate().filter(|(_, b)| *b == b'1').map(|(c, _)| (c as f64, r as f64)));
    }
    out
}

/// Width in cells.
pub fn wide(ch: char) -> f64 {
    font(ch)[0].len() as f64
}

fn font(ch: char) -> [&'static str; 7] {
    match ch {
        '0' => ["01110", "10001", "10001", "10001", "10001", "10001", "01110"],
        '1' => ["00100", "01100", "00100", "00100", "00100", "00100", "01110"],
        '2' => ["01110", "10001", "00001", "00110", "01000", "10000", "11111"],
        '3' => ["11110", "00001", "00001", "01110", "00001", "00001", "11110"],
        '4' => ["00010", "00110", "01010", "10010", "11111", "00010", "00010"],
        '5' => ["11111", "10000", "11110", "00001", "00001", "10001", "01110"],
        '6' => ["00110", "01000", "10000", "11110", "10001", "10001", "01110"],
        '7' => ["11111", "00001", "00010", "00100", "01000", "01000", "01000"],
        '8' => ["01110", "10001", "10001", "01110", "10001", "10001", "01110"],
        '9' => ["01110", "10001", "10001", "01111", "00001", "00010", "01100"],
        _ => ["000", "010", "010", "000", "010", "010", "000"],
    }
}

/// A calculator digit on the same grid. Bits: top, upper right, lower right, bottom, lower left, upper left, middle.
fn segments(n: usize) -> [String; 7] {
    let on = [0x3f, 0x06, 0x5b, 0x4f, 0x66, 0x6d, 0x7d, 0x07, 0x7f, 0x6f][n];
    let has = |bit: u8| on & (1 << bit) != 0;
    let flat = |bit| if has(bit) { "01110" } else { "00000" }.to_string();
    let sides = |left, right| format!("{}000{}", u8::from(has(left)), u8::from(has(right)));
    [flat(0), sides(5, 1), sides(5, 1), flat(6), sides(4, 2), sides(4, 2), flat(3)]
}

/// A number from 0 to 1 that is always the same for the same piece.
fn dice(k: usize, salt: usize) -> f64 {
    let h = (k as u32 + 1).wrapping_mul(0x9e37_79b1) ^ (salt as u32).wrapping_mul(0x85eb_ca6b);
    f64::from((h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d) >> 16) / 65535.0
}

type Cell = (f64, f64);

/// Which cell goes where. Cells both digits have stay put, the others take the shortest way,
/// so pieces do not cross each other for nothing. Every old and every new cell is in at least one pair.
fn pairs(old: &[Cell], new: &[Cell]) -> Vec<(Cell, Cell)> {
    let far = |a: Cell, b: Cell| (a.0 - b.0).powi(2) + (a.1 - b.1).powi(2);
    let nearest = |to: Cell, list: &[Cell]| list.iter().copied().min_by(|&a, &b| far(a, to).total_cmp(&far(b, to)));
    let mut out: Vec<(Cell, Cell)> = new.iter().filter(|c| old.contains(c)).map(|&c| (c, c)).collect();
    let mut left: Vec<Cell> = old.iter().copied().filter(|c| !new.contains(c)).collect();
    for &to in new.iter().filter(|c| !old.contains(c)) {
        // none left over: one splits off a cell of the old digit
        if let Some(from) = nearest(to, &left).or_else(|| nearest(to, old)) {
            left.retain(|&c| c != from);
            out.push((from, to));
        }
    }
    // and what is still left over melts into its nearest neighbour
    out.extend(left.into_iter().filter_map(|from| Some((from, nearest(from, new)?))));
    out
}

fn smooth(t: f64) -> f64 {
    t * t * (3.0 - 2.0 * t)
}

/// The own progress of a piece that starts `late` (0..1) after the first one; all arrive in time.
fn after(p: f64, late: f64, spread: f64) -> f64 {
    ((p - late * spread) / (1.0 - spread)).clamp(0.0, 1.0)
}

/// The pieces of one digit on the way from `old` to `new`.
pub fn change(old: &[Cell], new: &[Cell], kind: &str, p: f64) -> Vec<Piece> {
    let piece = |(x, y): Cell, size: f64| Piece { x, y, size };
    let whole = |cells: &[Cell]| cells.iter().map(|&c| piece(c, 1.0)).collect();
    if p >= 1.0 || old == new || kind == "none" || old.is_empty() || new.is_empty() {
        return whole(new);
    }
    let mix = |a: Cell, b: Cell, t: f64| (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
    // The first half takes the old digit away, the second brings the new one.
    let (half, q) = if p < 0.5 { (false, p * 2.0) } else { (true, p * 2.0 - 1.0) };
    let centre = (2.0, 3.0);
    // from the top row (0) to the bottom row (1)
    let down = |c: Cell| c.1 / 6.0;
    match kind {
        "morph" => pairs(old, new).into_iter().map(|(a, b)| piece(mix(a, b, smooth(after(p, down(b), 0.25))), 1.0)).collect(),
        // every piece on its own arc
        "swirl" => pairs(old, new)
            .into_iter()
            .map(|(a, b)| {
                let t = smooth(after(p, down(a), 0.3));
                let (x, y) = mix(a, b, t);
                let (sin, cos) = ((t * PI).sin() * PI / 3.0).sin_cos();
                let (dx, dy) = (x - centre.0, y - centre.1);
                piece((centre.0 + dx * cos - dy * sin * 0.6, centre.1 + dx * sin * 0.6 + dy * cos), 1.0)
            })
            .collect(),
        // the bottom goes first and everything drops into a low heap, then builds up again from the ground
        "debris" => pairs(old, new)
            .into_iter()
            .enumerate()
            .map(|(k, (a, b))| {
                let floor = (mix(a, b, 0.5).0 + dice(k, 1) * 3.4 - 1.7, 6.2 - dice(k, 2) * 1.8);
                let at = if half {
                    let t = after(q, 1.0 - down(b), 0.4);
                    mix(floor, b, smooth(t))
                } else {
                    let t = after(q, 1.0 - down(a), 0.4);
                    // sideways evenly, downwards faster and faster, with one small hop on landing
                    let fall = (t / 0.8).min(1.0).powi(2);
                    let hop = if t > 0.8 { ((t - 0.8) / 0.2 * PI).sin() * 0.35 } else { 0.0 };
                    (mix(a, floor, t).0, mix(a, floor, fall).1 - hop)
                };
                piece(at, 1.0)
            })
            .collect(),
        "rain" => {
            let falls = old.iter().map(|&(x, y)| {
                let t = after(p / 0.65, 1.0 - down((x, y)), 0.4);
                piece((x, y + 3.0 * t * t), 1.0 - t)
            });
            let lands = new.iter().map(|&(x, y)| {
                let t = after((p - 0.35) / 0.65, 1.0 - down((x, y)), 0.4);
                piece((x, y - 3.0 * (1.0 - t) * (1.0 - t)), t)
            });
            falls.chain(lands).collect()
        }
        "explode" => {
            let (cells, t) = if half { (new, 1.0 - q) } else { (old, q) };
            let t = smooth(t);
            cells.iter().map(|&(x, y)| piece((x + (x - centre.0) * 0.5 * t, y + (y - centre.1) * 0.3 * t), 1.0 - t)).collect()
        }
        // a soft wave from top to bottom
        "dissolve" => {
            let turn = |c: Cell| smooth(after(p, down(c), 0.55));
            let stays = old.iter().filter(|c| new.contains(c)).map(|&c| piece(c, 1.0));
            let goes = old.iter().filter(|c| !new.contains(c)).map(|&c| piece(c, 1.0 - turn(c)));
            let comes = new.iter().filter(|c| !old.contains(c)).map(|&c| piece(c, turn(c)));
            stays.chain(goes).chain(comes).collect()
        }
        // like a counter: the old one leaves upwards, the new one follows with a gap
        "roll" => {
            const STEP: f64 = 9.0;
            let e = smooth(p) * STEP;
            let seen = |y: f64| (1.0 + y.min(0.0)).min(1.0 - (y - 6.0).max(0.0)).clamp(0.0, 1.0);
            let up = old.iter().map(|&(x, y)| piece((x, y - e), seen(y - e)));
            let follow = new.iter().map(|&(x, y)| piece((x, y + STEP - e), seen(y + STEP - e)));
            up.chain(follow).collect()
        }
        _ => whole(new),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use raster_common::CLOCK_CHANGES;

    /// Every change starts as the old digit, ends as the new one and never leaves the numbers.
    #[test]
    fn every_change_between_every_digit() {
        let seen = |pieces: &[Piece]| {
            let mut out: Vec<_> = pieces.iter().filter(|p| p.size > 0.5).map(|p| ((p.x * 100.0).round() as i64, (p.y * 100.0).round() as i64)).collect();
            out.sort_unstable();
            out.dedup();
            out
        };
        let whole = |cells: &[(f64, f64)]| seen(&cells.iter().map(|&(x, y)| Piece { x, y, size: 1.0 }).collect::<Vec<_>>());
        for style in ["blocks", "segments"] {
            for (a, b) in ('0'..='9').flat_map(|a| ('0'..='9').map(move |b| (a, b))) {
                let (old, new) = (digit(a, style), digit(b, style));
                for (kind, _) in CLOCK_CHANGES {
                    for i in 0..=20 {
                        let out = change(&old, &new, kind, f64::from(i) / 20.0);
                        assert!(out.iter().all(|p| p.x.is_finite() && p.y.is_finite() && (0.0..=1.0).contains(&p.size)), "{kind} {a}{b} {i}");
                    }
                    if *kind != "none" {
                        assert_eq!(seen(&change(&old, &new, kind, 0.0)), whole(&old), "{kind} {a}{b} start");
                    }
                    assert_eq!(seen(&change(&old, &new, kind, 1.0)), whole(&new), "{kind} {a}{b} end");
                }
            }
        }
    }

    #[test]
    fn only_at_the_start_of_a_minute() {
        use chrono::TimeZone;
        let at = |s| Local.with_ymd_and_hms(2026, 10, 12, 10, 0, s).unwrap();
        let mut config = Config::default();
        assert_eq!(progress(&config, &at(0), true), None);
        config.clock_change = "morph".into();
        assert_eq!(progress(&config, &at(0), true), Some(0.0));
        assert_eq!((progress(&config, &at(2), true), progress(&config, &at(0), false)), (None, None));
    }
}
