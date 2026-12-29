//! Faint things far behind a turning disc: the threads of the cosmic web, nebulae and dust.
//! Painted once onto the still background, so they cost nothing while the picture moves.

use crate::canvas::{Canvas, add, mix, scale};
use crate::scene::Rgb;

/// A repeatable number 0..1 for a place on the grid.
fn hash(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca77) ^ seed.wrapping_mul(0xc2b2_ae3d);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    ((h ^ (h >> 15)) >> 8) as f32 / (1 << 24) as f32
}

/// Smooth noise 0..1, with detail down to a sixteenth of its size.
pub(super) fn noise(x: f32, y: f32, seed: u32) -> f32 {
    let (mut sum, mut size, mut x, mut y) = (0.0, 0.5, x, y);
    for octave in 0..5 {
        let (ix, iy) = (x.floor() as i32, y.floor() as i32);
        let ease = |f: f32| f * f * (3.0 - 2.0 * f);
        let (fx, fy) = (ease(x - x.floor()), ease(y - y.floor()));
        let at = |dx: i32, dy: i32| hash(ix + dx, iy + dy, seed + octave);
        let (top, low) = (at(0, 0) + (at(1, 0) - at(0, 0)) * fx, at(0, 1) + (at(1, 1) - at(0, 1)) * fx);
        sum += size * (top + (low - top) * fy);
        (x, y, size) = (x * 2.0, y * 2.0, size * 0.5);
    }
    sum / 0.96875
}

/// 1 on the borders between scattered points, falling to 0 inside: a net of threads.
fn threads(x: f32, y: f32) -> f32 {
    let (ix, iy) = (x.floor() as i32, y.floor() as i32);
    let (mut near, mut next) = (9.0f32, 9.0f32);
    for (dx, dy) in (-1..=1).flat_map(|dy| (-1..=1).map(move |dx| (dx, dy))) {
        let (px, py) = (ix + dx, iy + dy);
        let far = (px as f32 + hash(px, py, 1) - x).hypot(py as f32 + hash(px, py, 2) - y);
        if far < near {
            (near, next) = (far, near);
        } else {
            next = next.min(far);
        }
    }
    (1.0 - (next - near) / 0.22).max(0.0).powi(2)
}

/// Add the three of them, each as strong as given; 1 is the usual strength, 0 leaves it out.
pub(super) fn paint(canvas: &mut Canvas, [web, nebula, dust]: [f32; 3]) {
    let fine = canvas.fine() as f32;
    let (cols, pixels) = (canvas.cols, canvas.pixels);
    for (i, cell) in canvas.cells.iter_mut().enumerate() {
        // places on the usual grid, where half a cell is square
        let (x, row) = ((i % cols) as f32 / fine, (i / cols) as f32);
        let halves = [0.0, 1.0].map(|half| (2.0 * row + half) / fine);
        let colour = halves.map(|y| {
            let mut out: Rgb = [0.0; 3];
            // bent by noise, so that nothing looks ruled
            let (bx, by) = (x + 60.0 * (noise(x / 40.0, y / 40.0, 11) - 0.5), y + 60.0 * (noise(x / 40.0, y / 40.0, 23) - 0.5));
            if web > 0.0 {
                // threads are stronger in some regions and gone in others
                let there = ((noise(x / 70.0, y / 70.0, 31) - 0.48) * 4.0).clamp(0.0, 1.0);
                out = add(out, scale([14.0, 17.0, 36.0], web * there * threads(bx / 46.0, by / 46.0) * (0.2 + 1.6 * noise(x / 7.0, y / 7.0, 37))));
            }
            if nebula > 0.0 {
                let cloud = ((noise(bx / 62.0, by / 46.0, 41) - 0.52) * 3.4).clamp(0.0, 1.0);
                let hue = mix([14.0, 26.0, 56.0], [48.0, 14.0, 46.0], ((noise(x / 80.0, y / 80.0, 53) - 0.4) * 4.0).clamp(0.0, 1.0));
                out = add(out, scale(hue, nebula * cloud * (0.5 + noise(bx / 9.0, by / 9.0, 61))));
            }
            out
        });
        let lane = if dust > 0.0 { ((noise(x / 34.0 + 7.0, halves[0] / 20.0, 71) - 0.56) * 4.0).clamp(0.0, 1.0) } else { 0.0 };
        // dark dust in front of the glow
        let shade = 1.0 - (0.45 * dust * lane).min(0.8);
        if nebula > 0.0 {
            // whole regions take the desktop's second colour
            let y = halves[0];
            let cloud = ((noise(x / 62.0, y / 46.0, 41) - 0.46) * 4.0).clamp(0.0, 1.0);
            cell.pad0 = cloud * ((noise(x / 80.0, y / 80.0, 53) - 0.44) * 6.0).clamp(0.0, 1.0);
        }
        cell.top = add(scale(cell.top, shade), colour[0]).map(|v| v.min(255.0));
        cell.low = add(scale(cell.low, shade), colour[1]).map(|v| v.min(255.0));
        let both = mix(colour[0], colour[1], 0.5);
        let lit = both[0] * 0.3 + both[1] * 0.55 + both[2] * 0.15;
        let speck = dust > 0.0 && hash(i as i32, 0, 83) < 0.014 * dust * (0.3 + 2.0 * lane);
        if speck {
            let rgb = scale([120.0, 112.0, 150.0], 0.5 + hash(i as i32, 1, 89));
            if pixels {
                cell.low = mix(cell.low, rgb, 0.45);
            } else {
                (cell.ch, cell.fg) = (if hash(i as i32, 2, 97) < 0.7 { b'.' } else { b':' } as f32, rgb);
            }
        } else if !pixels && lit > 9.0 {
            let ramp = b".':;~=+*";
            let step = ((lit - 9.0) / 9.0 + hash(i as i32, 3, 101)) as usize;
            (cell.ch, cell.fg) = (ramp[step.min(ramp.len() - 1)] as f32, add(scale(both, 1.5), cell.low).map(|v| v.min(255.0)));
        } else {
            cell.fg = scale(cell.fg, shade);
        }
    }
}

/// A few small tilted galaxies and tight clusters of stars, out in the open sky: away from the
/// disc, the clock at the top and the ground.
pub(super) fn far_things(canvas: &mut Canvas) {
    let fine = canvas.fine() as f32;
    let free = |x: f32, y: f32| ((x - 160.0) / 118.0).powi(2) + ((y - 52.0) / 42.0).powi(2) > 1.0 && !(105.0..215.0).contains(&x) && y < 70.0;
    let (mut n, mut placed) = (0, 0);
    while placed < 14 && n < 400 {
        n += 1;
        let (x, y) = (hash(n, 0, 107) * 320.0, 3.0 + hash(n, 1, 109) * 66.0);
        if !free(x, y) {
            continue;
        }
        placed += 1;
        let cluster = placed > 10;
        let (size, turn) = (1.3 + 1.7 * hash(n, 2, 113), hash(n, 3, 127) * std::f32::consts::PI);
        let (s, c) = turn.sin_cos();
        let thin = if cluster { 1.0 } else { 0.3 + 0.3 * hash(n, 4, 131) };
        let rgb = if cluster { [190.0, 170.0, 150.0] } else if hash(n, 5, 137) < 0.5 { [110.0, 125.0, 190.0] } else { [165.0, 140.0, 140.0] };
        let span = (size * fine).ceil() as i32;
        for dr in -span..=span {
            for dc in -2 * span..=2 * span {
                // half cells are square: a row is two of them
                let (u, v) = (dc as f32 / fine / 1.6, dr as f32 * 2.0 / fine / 1.6);
                let (a, b) = ((u * c + v * s) / size, (v * c - u * s) / (size * thin));
                let glow = 1.0 - (a * a + b * b);
                if glow <= 0.0 || (cluster && hash(dc + n * 31, dr, 139) > glow * 0.8) {
                    continue;
                }
                let (r, col) = ((y * fine) as i32 + dr, (x * fine) as i32 + dc);
                let pixels = canvas.pixels;
                let Some(cell) = canvas.at(r, col) else { continue };
                let lit = scale(rgb, 0.45 * glow);
                cell.light = add(cell.light, scale(lit, 0.12));
                if pixels {
                    (cell.top, cell.low) = (add(cell.top, scale(lit, 0.6)), add(cell.low, scale(lit, 0.6)));
                } else {
                    cell.ch = if cluster { b'.' } else if glow > 0.75 { b'*' } else if glow > 0.45 { b'-' } else if glow > 0.2 { b':' } else { b'.' } as f32;
                    cell.fg = lit.map(|v| (v * 1.3).min(255.0));
                    cell.pad1 = 0.7;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn faint_repeatable_and_off_means_untouched() {
        let painted = |k: [f32; 3]| {
            let mut c = Canvas::new(135, 480, false);
            paint(&mut c, k);
            c.cells
        };
        let empty = painted([0.0; 3]);
        assert!(empty == Canvas::new(135, 480, false).cells);
        for k in [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]] {
            let a = painted(k);
            assert!(a == painted(k));
            let changed = a.iter().zip(&empty).filter(|(a, b)| a != b).count();
            assert!(changed > 300, "{k:?} {changed}");
        }
        let all = painted([2.0; 3]);
        assert!(all.iter().all(|c| c.top.iter().chain(&c.low).chain(&c.fg).all(|v| (0.0..=255.0).contains(v))));
        assert!(all.iter().map(|c| c.low[1]).sum::<f32>() / (all.len() as f32) < 45.0);
    }
}
