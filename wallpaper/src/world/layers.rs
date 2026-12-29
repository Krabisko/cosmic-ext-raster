//! The layers of a scene file, each moving in its own way.

use super::World;
use crate::canvas::{BODY, Canvas, Ink, PLAIN, add, mix, scale};
use crate::scene::{Cell, Kind, Layer, Rgb, scene_rows};
use crate::weather::Icon;
use std::f64::consts::TAU;

/// The whole number `v` brought into 0..n.
pub(super) fn wrap(v: f64, n: i32) -> i32 {
    (v.rem_euclid(n as f64) as i32).min(n - 1)
}

/// Seconds the light takes from one crest to the next, and a flare from start to end.
const ARM_PERIOD: f64 = 24.0;
const FLARE_TIME: f64 = 8.0;

/// For each place of a disc's picture: sine and cosine of where it is in the wave, fading out
/// towards the core. The painted arms follow `angle = 2.99 ln r`, so the wave runs outwards along them.
pub(super) fn arm_wave(a: &Layer) -> Vec<[f32; 2]> {
    let squash = a.or("squash", 1.0).clamp(0.02, 50.0);
    let (ts, tc) = a.or("tilt", 0.0).to_radians().sin_cos();
    let (mx, my) = (a.w as f32 / 2.0, a.h as f32);
    let place = |i: i32| {
        let (x, y) = ((i % a.w) as f32 + 0.5 - mx, (i / a.w) as f32 + 0.5 - my);
        let (x, y) = (x * tc + y * ts, (y * tc - x * ts) / squash);
        let far = x.hypot(y) / mx;
        let (sin, cos) = (y.atan2(x) + 3.0 * far.max(0.05).ln()).sin_cos();
        let fade = ((far - 0.15) / 0.2).clamp(0.0, 1.0);
        [sin * fade, cos * fade]
    };
    (0..a.w * a.h * 2).map(place).collect()
}

/// Dark lanes along the inner edges of the painted arms: dimmed and reddened where the picture
/// gets brighter further out. Painted into the picture, so that they turn with it.
pub(super) fn dust_lanes(a: &mut Layer) {
    let (w, h) = (a.w, a.h * 2);
    let original = a.picture.clone();
    let (mx, my) = (w as f32 / 2.0, a.h as f32);
    let squash = a.or("squash", 1.0).clamp(0.02, 50.0);
    let (ts, tc) = a.or("tilt", 0.0).to_radians().sin_cos();
    let light = |x: f32, y: f32| {
        let (x, y) = ((x as i32).clamp(0, w - 1), (y as i32).clamp(0, h - 1));
        let v = original[(y * w + x) as usize];
        v[0] * 0.3 + v[1] * 0.55 + v[2] * 0.15
    };
    for (i, v) in a.picture.iter_mut().enumerate() {
        let (x, y) = ((i as i32 % w) as f32 + 0.5 - mx, (i as i32 / w) as f32 + 0.5 - my);
        let far = (x * tc + y * ts).hypot((y * tc - x * ts) / squash) / mx;
        if far < 0.2 {
            continue; // the core stays as it is
        }
        let rise = light(mx + x * 1.07, my + y * 1.07) - light(mx + x * 0.99, my + y * 0.99);
        let broken = ((super::deep::noise(x / 9.0, y / 5.0, 131) - 0.35) * 3.0).clamp(0.0, 1.0);
        let lane = (rise / 22.0).clamp(0.0, 1.0) * broken * ((far - 0.2) * 5.0).min(1.0);
        *v = [v[0] * (1.0 - 0.35 * lane), v[1] * (1.0 - 0.55 * lane), v[2] * (1.0 - 0.6 * lane)];
    }
}

impl World {
    /// The star that flares at time `t`, and how brightly, 0..1. The same time gives the same star.
    fn flare(&self, t: f64) -> Option<(&Layer, &Cell, f32)> {
        if self.flares <= 0.0 {
            return None;
        }
        let into = t.rem_euclid(self.flares) as f32;
        if into >= FLARE_TIME as f32 {
            return None;
        }
        let (a, cell) = self.bright_star((t / self.flares).floor() as i64 as u64)?;
        let light = if into < 1.5 { (into / 1.5 * std::f32::consts::FRAC_PI_2).sin() } else { ((FLARE_TIME as f32 - into) / 6.5).powi(2) };
        Some((a, cell, light))
    }

    pub(super) fn scene_layer(&self, canvas: &mut Canvas, a: &Layer, t: f64) {
        let num = |key: &str, usual: f64| a.get(key).map_or(usual, f64::from);
        // Usual distances grow with the grid; those in the file are meant for its own.
        let far = |key: &str, usual: f64| num(key, usual * self.fine);
        let phase = num("phase", 0.0);
        let wide = canvas.cols as i32;
        let fine = self.fine;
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
            // Lone characters that stand still are writing, on signs and screens.
            text: a.get("fill") == Some(0.0) && matches!(a.kind, Kind::Static | Kind::Type),
        };
        let shine = Ink { glow: 0.9 * self.lamps, ..PLAIN };
        // Draw one cell moved by (dr, dc), with its brightness changed.
        let mut draw = |cell: &Cell, look: &Cell, r: i32, c: i32, light: f32| {
            if a.dry && canvas.at(r.clamp(0, self.rows - 1), c.clamp(0, wide - 1)).is_some_and(|x| x.water > 0.0) {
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
                let (wave, amp) = (num("wave", 0.02 / fine), far("amp", 1.6) * self.wind.min(1.7));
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
                    (far("amp", 1.0) * turn.sin(), 0.0)
                } else {
                    (far("ry", 4.0) * turn.sin(), far("rx", 12.0) * turn.cos())
                };
                for x in &a.cells {
                    draw(x, x, x.r.saturating_add(dr.round() as i32), x.c.saturating_add(dc.round() as i32), 1.0);
                }
            }
            Kind::Fly => {
                // x and span are shared by all pictures of one figure
                let (c0, w, speed) = (num("x", a.c0 as f64), num("span", a.w as f64), far("speed", 8.0));
                let span = wide as f64 + w + far("gap", 40.0);
                let start = if speed > 0.0 { c0 + w } else { wide as f64 - c0 };
                let moved = (start + speed.abs() * t).rem_euclid(span.max(1.0));
                let left = if speed > 0.0 { moved - w } else { wide as f64 - moved }.floor();
                let up = (num("bob", 0.0) * (t * 0.8 + phase).sin()).round();
                let (wiggle, wave) = (num("wiggle", 0.0), num("wave", 0.15 / fine));
                let way = if speed < 0.0 { 3.0 } else { -3.0 };
                for x in &a.cells {
                    let along = x.c as f64 - c0;
                    let swim = if wiggle != 0.0 { (wiggle * (along * wave + t * way + phase).sin()).round() } else { 0.0 };
                    draw(x, x, x.r.saturating_add((up + swim) as i32), (along + left) as i32, 1.0);
                }
            }
            Kind::Drop => {
                // like fly, but down (or up with a negative speed)
                let (h, speed) = (a.h as f64, far("speed", 6.0));
                let span = self.rows as f64 + h + far("gap", 10.0);
                let start = if speed > 0.0 { a.r0 as f64 + h } else { (self.rows - a.r0) as f64 };
                let moved = (start + speed.abs() * t).rem_euclid(span.max(1.0));
                let top = if speed > 0.0 { moved - h } else { self.rows as f64 - moved }.floor() as i32;
                let side = (num("bob", 0.0) * (t * 0.8 + phase).sin()).round() as i32;
                for x in &a.cells {
                    draw(x, x, (x.r - a.r0).saturating_add(top), x.c.saturating_add(side), 1.0);
                }
            }
            Kind::Scroll => {
                let moved = (t * far("speed", 4.0)).floor();
                for x in &a.cells {
                    draw(x, x, x.r, wrap(x.c as f64 - moved, wide), 1.0);
                }
            }
            Kind::Flow | Kind::Fall => {
                // each cell shows what is upstream of it
                let (w, h) = (a.w.max(1), a.h.max(1));
                let mut grid = vec![u32::MAX; (w * h) as usize];
                for (i, x) in a.cells.iter().enumerate() {
                    grid[((x.r - a.r0) * w + x.c - a.c0) as usize] = i as u32;
                }
                let speed = far("speed", if a.kind == Kind::Flow { 3.0 } else { 14.0 });
                for x in &a.cells {
                    let (row, col) = (x.r - a.r0, x.c - a.c0);
                    let (from_row, from_col) = if a.kind == Kind::Flow {
                        let y = row as f64 / fine;
                        let drift = t * speed * (0.75 + 0.5 * (y * 2.4).sin().abs()) + 1.5 * fine * (t * 0.7 + y).sin();
                        (row, wrap(col as f64 - drift.trunc(), w))
                    } else {
                        let drift = t * speed * (0.8 + 0.4 * (col as f64 / fine * 2.4).sin().abs());
                        (wrap(row as f64 - drift.trunc(), h), col)
                    };
                    let source = a.cells.get(grid[(from_row * w + from_col) as usize] as usize).unwrap_or(x);
                    let light = 0.88 + 0.16 * (col as f64 / fine * 0.35 - t * 1.6 + row as f64 / fine).sin();
                    draw(x, source, x.r, x.c, light as f32);
                }
            }
            Kind::Swirl => {
                // light turning around a middle point: discs of dust, galaxies, whirlpools
                let (cx, cy) = (num("cx", a.c0 as f64 + a.w as f64 / 2.0), a.get("cy").map_or(a.r0 as f64 + a.h as f64 / 2.0, |v| v as f64 + (self.rows - scene_rows(wide as usize) as i32) as f64));
                let (squash, arms, twist, speed) = (num("squash", 1.0).max(0.01), num("arms", 3.0).round(), num("twist", 3.0), num("speed", 1.0));
                for x in &a.cells {
                    let (dx, dy) = ((x.c as f64 - cx) / 2.0, (x.r as f64 - cy) / squash);
                    let far = dx.hypot(dy).max(0.5);
                    let turn = dy.atan2(dx) * arms + twist * far.ln() - t * speed;
                    let light = 0.66 + 0.36 * turn.sin() + 0.16 * (turn * 2.0 + far / fine * 0.7 + t * speed * 0.6).sin();
                    draw(x, x, x.r, x.c, light.max(0.12) as f32);
                }
            }
            Kind::Spin => self.spin(canvas, a, t),
            Kind::Shimmer => {
                let (speed, amp) = (num("speed", 1.0), num("amp", 0.0));
                for x in &a.cells {
                    let (r, c) = (x.r as f64 / fine, x.c as f64 / fine);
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

    /// A shining disc that turns in perspective, for example a galaxy. The art shows it as it looks at the start,
    /// around the middle of the art; it adds its light to what is behind it. With `fill=0` every cell is a star.
    fn spin(&self, canvas: &mut Canvas, a: &Layer, t: f64) {
        let num = |key: &str, usual: f64| a.get(key).map_or(usual, f64::from);
        let (squash, (ts, tc)) = (num("squash", 1.0).clamp(0.02, 50.0), num("tilt", 0.0).to_radians().sin_cos());
        let period = num("period", 300.0);
        let (s, c) = (TAU * t / if period.abs() < 0.1 { 0.1 } else { period } + num("phase", 0.0)).sin_cos();
        // Places are counted in half cells, which are square. Undo tilt and perspective, turn, and put both back.
        let flat = |x: f64, y: f64| (x * tc + y * ts, (y * tc - x * ts) / squash);
        let seen = |x: f64, y: f64| (x * tc - y * squash * ts, x * ts + y * squash * tc);
        let turned = |x: f64, y: f64, s: f64| {
            let (x, y) = flat(x, y);
            seen(x * c - y * s, x * s + y * c)
        };
        let (mx, my) = (a.w as f64 / 2.0, a.h as f64); // middle of the art
        let above = (self.rows - scene_rows(canvas.cols) as i32) as f64;
        let cx = a.get("cx").map_or(a.c0 as f64 + mx, f64::from);
        let cy = 2.0 * a.get("cy").map_or(a.r0 as f64 + a.h as f64 / 2.0, |v| v as f64 + above);
        let glow = a.or("glow", 0.0);
        if a.picture.is_empty() {
            let place = |x: &Cell| {
                let half = if x.on[0] { 0.0 } else { 1.0 };
                let (px, py) = turned((x.c - a.c0) as f64 + 0.5 - mx, ((x.r - a.r0) * 2) as f64 + half + 0.5 - my, s);
                ((cx + px).floor() as i32, (cy + py).floor() as i32)
            };
            let id = self.layers.iter().position(|l| std::ptr::eq(l, a)).unwrap_or(0);
            let mut moved = canvas.stars.take();
            for (n, x) in a.cells.iter().enumerate() {
                let (px, py) = place(x);
                let [dx, dy] = moved.as_mut().map_or([0.0; 2], |m| m.moved(id, a.cells.len(), n, [px as f32, py as f32]));
                let (px, py) = (px + dx.round() as i32, py + dy.round() as i32);
                let lit = crate::physics::lit([dx, dy]);
                let twinkle = 0.8 + 0.2 * (t * 1.7 + x.c as f64 * 2.3 + x.r as f64).sin();
                let rgb = scale(x.rgb[usize::from(!x.on[0])], twinkle as f32 * lit);
                canvas.put(py.div_euclid(2), px, if py.rem_euclid(2) == 0 { b'\'' } else { b'.' }, rgb, Ink { glow: glow * lit, ..PLAIN });
            }
            if let Some((_, star, rgb, light)) = self.supernova(canvas).filter(|s| std::ptr::eq(s.0, a)) {
                let (px, py) = place(star);
                let r = py.div_euclid(2);
                // a soft ball of light that grows with it
                for (dr, dc, ch, part) in [(0, 0, b'@', 1.0), (0, -1, b'*', 0.7), (0, 1, b'*', 0.7), (0, -2, b'-', 0.45), (0, 2, b'-', 0.45), (0, -3, b'.', 0.2), (0, 3, b'.', 0.2), (-1, 0, b'|', 0.5), (1, 0, b'|', 0.5), (-1, -1, b'\'', 0.3), (-1, 1, b'\'', 0.3), (1, -1, b'.', 0.3), (1, 1, b'.', 0.3)] {
                    let part = part * light;
                    let lit = rgb.map(|v| v * part);
                    if canvas.at(r + dr, px + dc).is_some_and(|x| lit[1] > x.fg[1].max(x.low[1]) * 0.7) {
                        canvas.put(r + dr, px + dc, ch, lit, Ink { glow: 3.0 * part, ..PLAIN });
                        if let Some(cell) = canvas.at(r + dr, px + dc) {
                            cell.pad1 = 1.0;
                        }
                    }
                }
            }
            if let Some((_, star, light)) = self.flare(t).filter(|f| std::ptr::eq(f.0, a)) {
                let n = a.cells.iter().position(|x| std::ptr::eq(x, star)).unwrap_or(0);
                let ((px, py), [dx, dy]) = (place(star), moved.as_ref().map_or([0.0; 2], |m| m.at(id, n)));
                let (px, py) = (px + dx.round() as i32, py + dy.round() as i32);
                let (r, rgb) = (py.div_euclid(2), star.rgb[usize::from(!star.on[0])]);
                // a small cross, dimmer outwards
                for (dr, dc, ch, part) in [(0, 0, b'+', 1.0), (0, -1, b'-', 0.55), (0, 1, b'-', 0.55), (0, -2, b'.', 0.25), (0, 2, b'.', 0.25), (-1, 0, b'\'', 0.4), (1, 0, b'\'', 0.4)] {
                    let part = part * light;
                    let lit = mix(rgb, [255.0; 3], 0.6).map(|v| v * part);
                    let brighter = canvas.at(r + dr, px + dc).is_some_and(|x| lit[1] > x.fg[1].max(x.low[1]));
                    if brighter {
                        canvas.put(r + dr, px + dc, ch, lit, Ink { glow: 2.0 * part, ..PLAIN });
                    }
                }
            }
            canvas.stars = moved;
            return;
        }
        // The way back is the same for every step, so it only has to be worked out once.
        let ((ax, ay), (bx, by)) = (turned(1.0, 0.0, -s), turned(0.0, 1.0, -s));
        let light = |x: i32, y: i32| -> Rgb {
            let inside = x >= 0 && y >= 0 && x < a.w && y < a.h * 2;
            if inside { a.picture[(y * a.w + x) as usize] } else { [0.0; 3] }
        };
        let body = if canvas.pixels { 0.95 } else { BODY };
        let cols = canvas.cols;
        let (swell_s, swell_c) = (TAU * t / ARM_PERIOD).sin_cos();
        let swell = [(self.arms as f64 * swell_c) as f32, (self.arms as f64 * swell_s) as f32];
        // with the cursor at work, a third of the disc's characters are loose grains
        let mut loose = Vec::new();
        let scattering = canvas.stars.is_some();
        for (i, cell) in canvas.cells.iter_mut().enumerate() {
            let (dx, dy) = ((i % cols) as f64 + 0.5 - cx, (i / cols * 2) as f64 + 0.5 - cy);
            let mut both = [[0.0f32; 3]; 2];
            for (half, out) in both.iter_mut().enumerate() {
                let dy = dy + half as f64;
                let (x, y) = (mx + dx * ax + dy * bx - 0.5, my + dx * ay + dy * by - 0.5);
                if x <= -1.0 || y <= -1.0 || x >= a.w as f64 || y >= (a.h * 2) as f64 {
                    continue;
                }
                let (x0, y0) = (x.floor(), y.floor());
                let (fx, fy, x0, y0) = ((x - x0) as f32, (y - y0) as f32, x0 as i32, y0 as i32);
                *out = mix(mix(light(x0, y0), light(x0 + 1, y0), fx), mix(light(x0, y0 + 1), light(x0 + 1, y0 + 1), fx), fy);
                if !a.wave.is_empty() {
                    let (x, y) = ((x0 + i32::from(fx >= 0.5)).clamp(0, a.w - 1), (y0 + i32::from(fy >= 0.5)).clamp(0, a.h * 2 - 1));
                    let [sin, cos] = a.wave[(y * a.w + x) as usize];
                    *out = scale(*out, 1.0 + sin * swell[0] - cos * swell[1]);
                }
            }
            let rgb = mix(both[0], both[1], 0.5);
            let bright = rgb[0] * 0.3 + rgb[1] * 0.55 + rgb[2] * 0.15;
            if bright < 1.0 {
                continue;
            }
            if scattering && bright > 9.0 && (i.wrapping_mul(2_654_435_761) >> 8).is_multiple_of(3) {
                loose.push(i);
            }
            cell.top = add(cell.top, scale(both[0], body)).map(|v| v.min(255.0));
            cell.low = add(cell.low, scale(both[1], body)).map(|v| v.min(255.0));
            cell.light = add(cell.light, scale(rgb, glow));
            // the disc is in front: its own colour, not that of a nebula behind it
            cell.pad0 *= 1.0 - (bright / 60.0).min(1.0);
            if !canvas.pixels && bright > 9.0 {
                let ramp = b".',:;~+=icvzxunXaeoZOQ0#%&8@";
                cell.ch = ramp[((bright / 255.0).powf(0.7) * (ramp.len() - 1) as f32) as usize] as f32;
                cell.fg = add(scale(rgb, 1.08), cell.low).map(|v| v.min(255.0));
                cell.pad1 = 0.0;
            }
        }
        self.scatter(canvas, a, &loose);
        self.hidden_stars(canvas, a, t);
    }

    /// The grains of a disc that the cursor has knocked loose: taken from their places and put where
    /// they fly. The glow of the disc stays where it is, so the galaxy keeps its shape.
    fn scatter(&self, canvas: &mut Canvas, a: &Layer, loose: &[usize]) {
        let Some(mut stars) = canvas.stars.take() else { return };
        let id = self.layers.iter().position(|l| std::ptr::eq(l, a)).unwrap_or(0);
        let (cols, count, pixels) = (canvas.cols, canvas.cells.len(), canvas.pixels);
        // all are copied first, so that none is picked up again where it has just landed
        let mut flying = Vec::new();
        for &i in loose {
            let home = [(i % cols) as f32, (i / cols * 2) as f32];
            let off = stars.moved(id, count, i, home);
            if off != [0.0; 2] {
                flying.push((home, off, canvas.cells[i], i));
            }
        }
        for &(_, off, _, i) in &flying {
            let cell = &mut canvas.cells[i];
            let gone = (off[0].hypot(off[1]) / 3.0).min(1.0);
            let left = 1.0 - 0.7 * gone;
            if let Some(behind) = self.behind() {
                // two layers: where a grain has left, the background shows through
                let back = behind.cells[i];
                (cell.fg, cell.light) = (mix(cell.fg, back.fg, gone), mix(cell.light, back.light, 0.5 * gone));
                (cell.top, cell.low) = (mix(cell.top, back.top, 0.7 * gone), mix(cell.low, back.low, 0.7 * gone));
                if gone >= 0.5 {
                    cell.ch = back.ch;
                }
                continue;
            }
            cell.fg = scale(cell.fg, left);
            if pixels {
                (cell.top, cell.low) = (scale(cell.top, 0.5 + 0.5 * left), scale(cell.low, 0.5 + 0.5 * left));
            }
        }
        for (home, off, grain, _) in flying {
            let (r, c) = (((home[1] + off[1]).round() as i32).div_euclid(2), (home[0] + off[0]).round() as i32);
            let lit = crate::physics::lit(off);
            if let Some(cell) = canvas.at(r, c) {
                cell.ch = grain.ch;
                cell.fg = scale(grain.fg, lit).map(|v| v.min(255.0));
                if pixels {
                    (cell.top, cell.low) = (scale(grain.top, lit).map(|v| v.min(255.0)), scale(grain.low, lit).map(|v| v.min(255.0)));
                }
            }
        }
        canvas.stars = Some(stars);
    }

    /// Water mirrors what stands above its waterline, broken up by ripples.
    pub(super) fn reflect(&self, canvas: &mut Canvas, t: f64) {
        let (cols, fine) = (canvas.cols, self.fine);
        let mut seen = Vec::new();
        for (i, cell) in canvas.cells.iter().enumerate().filter(|(_, cell)| cell.water > 0.0) {
            let (r, c, line) = ((i / cols) as f64, (i % cols) as f64, cell.water as f64);
            let depth = r - line;
            let up = (line - 1.0 - (depth * 2.2 + fine * (depth / fine * 1.7 + t * 2.1).sin()).trunc()).clamp(0.0, (self.rows - 1) as f64) as usize;
            let side = (c + ((fine + depth * 0.12) * (depth / fine * 1.3 - t * 1.8 + c / fine * 0.05).sin()).round()).clamp(0.0, (cols - 1) as f64) as usize;
            let from = &canvas.cells[up * cols + side];
            seen.push((i, 0.62 - 0.012 * (depth / fine).clamp(0.0, 25.0) as f32, from.low, from.top, from.light));
        }
        for (i, glint, top, low, light) in seen {
            let cell = &mut canvas.cells[i];
            cell.top = add(scale(cell.top, 1.0 - glint), scale(top, glint * 0.9));
            cell.low = add(scale(cell.low, 1.0 - glint), scale(low, glint * 0.9));
            cell.fg = add(scale(cell.fg, 1.0 - glint), mix(top, low, 0.5).map(|v| (v * 1.35 + 14.0) * glint));
            cell.light = add(cell.light, scale(light, 0.45));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::parse;
    use crate::times::{Phase, Season};
    use crate::world::Conditions;

    #[test]
    fn flares_repeat_and_end() {
        let day = chrono::NaiveDate::from_ymd_opt(2026, 10, 12).unwrap();
        let now = Conditions { phase: Phase::Night, season: Season::Summer, weather: None, day, hour: 22.0, sun: (7.0, 18.0), seasons: false, particles: false, pixels: false, arms: 0.5, flares: 15.0, deep: [0.0; 3], apart: false, extra: Default::default() };
        let galaxy = parse(include_str!("../../../scenes/milkyway.txt"));
        let w = World::new(135, &galaxy, &now);
        let seen = |t: f64| w.flare(t).map(|(_, x, light)| (x.r, x.c, light));
        assert!(seen(48.0).is_some() && seen(48.0) == seen(48.0));
        assert_eq!(seen(54.0), None);
        assert_eq!(World::new(90, &parse("--- layer\n#\n"), &now).flare(1.0).map(|f| f.2), None);
    }
}
