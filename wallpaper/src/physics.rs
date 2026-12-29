//! The cursor scatters the stars of turning discs, and they snap back like magnets to where they
//! belong. Places are counted in half cells, which are square.

use std::collections::HashMap;

/// Distances are meant for the usual grid, 320 wide, and grow with finer ones.
const REACH: f32 = 30.0;
const MOST: f32 = 45.0;
/// Pull home, and the extra pull of the magnet that grows as the star comes close.
const SPRING: f32 = 30.0;
const MAGNET: f32 = 140.0;
/// How much of the friction that stops any overshoot is left for the recoil.
const BOUNCY: f32 = 0.18;
/// How a moving cursor takes stars with it and throws them aside.
const DRAG: f32 = 13.0;
const SCATTER: f32 = 2600.0;
const STEP: f32 = 1.0 / 120.0;

/// A star out of place shines brighter, up to twice, so that its flight can be seen.
pub fn lit(off: [f32; 2]) -> f32 {
    1.0 + (off[0].hypot(off[1]) / 6.0).min(1.0)
}

#[derive(Clone, Copy, Default)]
struct Star {
    off: [f32; 2],
    speed: [f32; 2],
}

#[derive(Clone, Default)]
pub struct Stars {
    fine: f32,
    seconds: f32,
    /// Cursor at the start and the end of this time.
    from: Option<[f32; 2]>,
    to: Option<[f32; 2]>,
    way: [f32; 2],
    /// 1 while the cursor moves; a resting one disturbs nothing.
    stir: f32,
    strength: f32,
    recoil: bool,
    layers: HashMap<usize, Vec<Star>>,
}

impl Stars {
    pub fn new(fine: f32) -> Self {
        Self { fine, ..Self::default() }
    }

    /// `seconds` have passed and the cursor is now at `cursor`. `strength` 1 is the usual push.
    pub fn begin(&mut self, seconds: f32, cursor: Option<[f32; 2]>, strength: f32, recoil: bool) {
        self.seconds = seconds.clamp(0.0, 0.1);
        (self.strength, self.recoil) = (strength, recoil);
        if self.seconds == 0.0 {
            return;
        }
        (self.from, self.to) = (self.to.or(cursor), cursor);
        self.way = [0.0; 2];
        if let (Some(a), Some(b)) = (self.from, self.to) {
            self.way = [(b[0] - a[0]) / self.seconds, (b[1] - a[1]) / self.seconds];
            let (fast, top) = (self.way[0].hypot(self.way[1]), 400.0 * self.fine);
            if fast > top {
                self.way = self.way.map(|v| v * top / fast);
            }
        }
        self.stir = (self.stir * (-6.0 * self.seconds).exp()).max((self.way[0].hypot(self.way[1]) / (90.0 * self.fine)).min(1.0));
    }

    /// Where star `n` of `count` in a layer is now, seen from its own place `home`.
    pub fn moved(&mut self, layer: usize, count: usize, n: usize, home: [f32; 2]) -> [f32; 2] {
        let list = self.layers.entry(layer).or_default();
        list.resize(count, Star::default());
        let star = &mut list[n];
        if self.seconds == 0.0 {
            return star.off;
        }
        let reach = REACH * self.fine;
        // nowhere near the cursor and at home: nothing to work out
        let near_path = self.stir > 0.05
            && self.from.zip(self.to).is_some_and(|(a, b)| (0..2).all(|d| home[d] > a[d].min(b[d]) - reach && home[d] < a[d].max(b[d]) + reach));
        if !near_path && star.off == [0.0; 2] && star.speed == [0.0; 2] {
            return [0.0; 2];
        }
        let steps = (self.seconds / STEP).ceil() as usize;
        let h = self.seconds / steps as f32;
        for step in 1..=steps {
            let far = star.off[0].hypot(star.off[1]);
            let pull = SPRING + MAGNET / (far / self.fine + 2.0);
            let friction = 2.0 * pull.sqrt() * if self.recoil { BOUNCY } else { 1.0 };
            let mut push = [0.0; 2];
            if let (true, Some(a), Some(b)) = (near_path, self.from, self.to) {
                let f = step as f32 / steps as f32;
                let (dx, dy) = (home[0] + star.off[0] - a[0] - (b[0] - a[0]) * f, home[1] + star.off[1] - a[1] - (b[1] - a[1]) * f);
                let gap = dx.hypot(dy);
                if gap < reach {
                    let near = (1.0 - (gap / reach).powi(2)).powi(2) * self.strength;
                    // each star a little differently, so that they spread and do not move as a block
                    let own = 0.5 + (n as f32 * 0.618).fract();
                    let away = SCATTER * self.fine * self.stir * own / gap.max(0.5);
                    push = [near * (DRAG * own * self.way[0] + away * dx), near * (DRAG * own * self.way[1] + away * dy)];
                }
            }
            for d in 0..2 {
                star.speed[d] += (push[d] - pull * star.off[d] - friction * star.speed[d]) * h;
                star.off[d] += star.speed[d] * h;
                let most = MOST * self.fine;
                if star.off[d].abs() > most {
                    (star.off[d], star.speed[d]) = (star.off[d].clamp(-most, most), 0.0);
                }
            }
        }
        // the snap: close and slow enough is home
        if star.off[0].hypot(star.off[1]) < 0.6 * self.fine && star.speed[0].hypot(star.speed[1]) < 6.0 * self.fine {
            *star = Star::default();
        }
        star.off
    }

    /// Where a star is, without moving it on.
    pub fn at(&self, layer: usize, n: usize) -> [f32; 2] {
        self.layers.get(&layer).and_then(|l| l.get(n)).map_or([0.0; 2], |s| s.off)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A swipe past a star, then rest. Returns how far it got, how far it overshot and where it ended.
    fn swipe(recoil: bool) -> (f32, f32, [f32; 2]) {
        let mut s = Stars::new(1.0);
        let (mut far, mut over) = (0.0f32, 0.0f32);
        for n in 0..300 {
            let x = (n as f32 * 8.0).min(120.0);
            s.begin(1.0 / 30.0, Some([x, 96.0]), 1.0, recoil);
            let off = s.moved(0, 1, 0, [60.0, 100.0]);
            far = far.max(off[1]);
            over = over.max(-off[1]);
        }
        (far, over, s.at(0, 0))
    }

    #[test]
    fn scatters_and_snaps_home_with_or_without_recoil() {
        let (far, over, end) = swipe(true);
        assert!(far > 3.0 && over > 0.8 && end == [0.0; 2], "{far} {over} {end:?}");
        let (far, over, end) = swipe(false);
        assert!(far > 2.0 && over < 0.3 && end == [0.0; 2], "{far} {over} {end:?}");
    }

    #[test]
    fn a_resting_cursor_disturbs_nothing() {
        let mut s = Stars::new(1.5);
        for _ in 0..30 {
            s.begin(1.0 / 30.0, Some([60.0, 100.0]), 2.0, true);
            assert_eq!(s.moved(0, 1, 0, [61.0, 100.0]), [0.0; 2]);
        }
    }
}
