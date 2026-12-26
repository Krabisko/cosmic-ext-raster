//! Where the clock and the panels are and how large, on a screen 1920 units wide. The wallpaper draws it there and
//! the settings app lets people grab them there.

use crate::Config;

/// Text cell on a 1920 unit wide screen.
pub const TW: f64 = 8.0;
pub const TH: f64 = 17.0;
pub const SCREEN: f64 = 1920.0;
/// Width of the panels, and their distance from the edge of the screen.
pub const PANEL_WIDTH: f64 = 68.0 * TW;
pub const PANEL_EDGE: f64 = 24.0;
/// Free room beside a panel.
const PANEL_ROOM: f64 = SCREEN - 2.0 * PANEL_EDGE - PANEL_WIDTH;
/// Lines in the weather panel.
pub const WEATHER_LINES: usize = 9;
/// Room for the shadow around the clock.
const MARGIN: f64 = 16.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClockPlace {
    Center,
    /// Above the weather panel, half as large.
    BottomRight,
    /// At `clock_x` and `clock_y`.
    Custom,
}

impl ClockPlace {
    pub const ALL: [Self; 3] = [Self::Center, Self::BottomRight, Self::Custom];

    pub fn name(self) -> &'static str {
        match self {
            Self::Center => "center",
            Self::BottomRight => "bottom-right",
            Self::Custom => "custom",
        }
    }
}

/// The clock with seconds bar and date.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClockBox {
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
    /// Height of the digits alone.
    pub digits: f64,
    /// Size of the digits; 1 = the usual size in the center.
    pub scale: f64,
    /// Size of the seconds bar and the date. It stays readable while the digits shrink to a half.
    pub text: f64,
}

impl ClockBox {
    fn margin(&self) -> f64 {
        (MARGIN * self.text).min((SCREEN - self.width) / 2.0)
    }

    /// Free room beside and above the clock.
    fn room(&self, screen_height: f64) -> (f64, f64) {
        let m = 2.0 * self.margin();
        ((SCREEN - self.width - m).max(0.0), (screen_height - self.height - m).max(0.0))
    }

    /// The place in percent of the free room, so 0 and 100 both touch an edge and nothing is cut off.
    pub fn percent(&self, screen_height: f64) -> (f64, f64) {
        let (across, down) = self.room(screen_height);
        let part = |at: f64, room: f64| if room > 0.0 { tenths((at - self.margin()) / room * 100.0) } else { 50.0 };
        (part(self.left, across), part(self.top, down))
    }
}

/// A percentage with one decimal: about 2 pixels on the screen.
pub(crate) fn tenths(percent: f64) -> f64 {
    (percent.clamp(0.0, 100.0) * 10.0).round() / 10.0
}

impl Config {
    /// Lower edge of the panels. `logical_height` is the height of the screen as the desktop counts it.
    pub fn panel_bottom(&self, screen_height: f64, logical_height: f64) -> f64 {
        screen_height * (1.0 - self.bottom_margin as f64 / logical_height) - 8.0
    }

    /// Free room above a panel that stands at the bottom.
    fn above_panel(&self, height: f64, screen_height: f64, logical_height: f64) -> f64 {
        (self.panel_bottom(screen_height, logical_height) - height - PANEL_EDGE).max(0.0)
    }

    /// Upper left corner of a panel at `at` percent of the free room.
    pub fn panel_corner(&self, at: (f64, f64), height: f64, screen_height: f64, logical_height: f64) -> (f64, f64) {
        let up = self.above_panel(height, screen_height, logical_height) * (1.0 - at.1 / 100.0);
        (PANEL_EDGE + PANEL_ROOM * at.0 / 100.0, self.panel_bottom(screen_height, logical_height) - height - up)
    }

    /// The other way round: percent for a corner, or as close as the screen allows.
    pub fn panel_percent(&self, corner: (f64, f64), height: f64, screen_height: f64) -> (f64, f64) {
        let above = self.above_panel(height, screen_height, screen_height);
        let up = self.panel_bottom(screen_height, screen_height) - height - corner.1;
        (tenths((corner.0 - PANEL_EDGE) / PANEL_ROOM * 100.0), if above > 0.0 { tenths((1.0 - up / above) * 100.0) } else { 100.0 })
    }

    pub fn clock_box(&self, screen_height: f64, logical_height: f64) -> ClockBox {
        let corner = self.clock == ClockPlace::BottomRight;
        let scale = self.clock_size as f64 / if corner { 200.0 } else { 100.0 };
        let lines = usize::from(self.on.show_seconds) + usize::from(self.on.show_date);
        let lines_height = if lines == 0 { 0.0 } else { 0.5 * TH + 6.0 + lines as f64 * TH };
        // On a very wide screen the largest sizes do not fit.
        let scale = scale.min((screen_height / (14.0 * TH + lines_height + 2.0 * MARGIN)).max(1.0));
        let text = if scale < 0.5 { scale * 2.0 } else { scale.max(1.0) };
        let (width, digits) = (27.0 * 4.0 * TW * scale, 14.0 * TH * scale);
        let mut out = ClockBox { left: 0.0, top: 0.0, width, height: digits + lines_height * text, digits, scale, text };
        let (m, (across, down)) = (out.margin(), out.room(screen_height));
        (out.left, out.top) = match self.clock {
            ClockPlace::Center => ((SCREEN - width) / 2.0, screen_height * 0.40 - TH - digits / 2.0),
            ClockPlace::BottomRight => {
                let weather = if self.on.show_weather { WEATHER_LINES as f64 * TH } else { 0.0 };
                let above = self.panel_bottom(screen_height, logical_height) - weather;
                (SCREEN - PANEL_EDGE - (PANEL_WIDTH + width) / 2.0, above - 23.0 * TH * scale)
            }
            ClockPlace::Custom => (m + across * self.clock_x / 100.0, m + down * self.clock_y / 100.0),
        };
        out.left = out.left.min(m + across).max(m);
        out.top = out.top.min(m + down).max(m);
        out
    }

    /// Choose another place. Going to `Custom` leaves the clock where it is and as large as it is.
    pub fn place_clock(&mut self, place: ClockPlace, screen_height: f64) {
        use ClockPlace::{BottomRight, Custom};
        match (self.clock, place) {
            (old, Custom) if old != Custom => {
                (self.clock_x, self.clock_y) = self.clock_box(screen_height, screen_height).percent(screen_height);
                if old == BottomRight {
                    self.clock_size = (self.clock_size / 2).max(Self::CLOCK_SIZES.0);
                }
            }
            (Custom, BottomRight) => self.clock_size = (self.clock_size * 2).min(100),
            _ => {}
        }
        self.clock = place;
    }

    /// Put the upper left corner of the clock there, or as close as the screen allows.
    pub fn move_clock(&mut self, left: f64, top: f64, screen_height: f64) {
        self.place_clock(ClockPlace::Custom, screen_height);
        let there = ClockBox { left, top, ..self.clock_box(screen_height, screen_height) };
        (self.clock_x, self.clock_y) = there.percent(screen_height);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HIGH: f64 = 1080.0;

    fn close(a: ClockBox, b: ClockBox) -> bool {
        (a.left - b.left).abs() < 2.0 && (a.top - b.top).abs() < 2.0 && a.width == b.width && a.height == b.height
    }

    #[test]
    fn stays_on_the_screen() {
        for high in [540.0, 804.0, HIGH, 3413.0] {
            for clock in ClockPlace::ALL {
                for clock_size in [25, 50, 100, 137, 200] {
                    for (clock_x, clock_y) in [(0.0, 0.0), (33.3, 80.0), (100.0, 100.0)] {
                        let config = Config { clock, clock_size, clock_x, clock_y, ..Config::default() };
                        let b = config.clock_box(high, high);
                        assert!(b.left >= 0.0 && b.left + b.width <= SCREEN, "{config:?} {b:?}");
                        assert!(b.top >= 0.0 && b.top + b.height <= high + 0.01, "{config:?} {b:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn becoming_custom_changes_nothing() {
        for clock in [ClockPlace::Center, ClockPlace::BottomRight] {
            for clock_size in [50, 80, 100, 160] {
                let mut config = Config { clock, clock_size, ..Config::default() };
                let before = config.clock_box(HIGH, HIGH);
                config.place_clock(ClockPlace::Custom, HIGH);
                assert!(close(before, config.clock_box(HIGH, HIGH)), "{before:?} {:?}", config.clock_box(HIGH, HIGH));
            }
        }
    }

    #[test]
    fn panels_go_where_they_are_moved() {
        let config = Config::default();
        let bottom = config.panel_bottom(HIGH, HIGH);
        for height in [68.0, 153.0, 272.0] {
            assert_eq!(config.panel_corner(config.system_at, height, HIGH, HIGH), (PANEL_EDGE, bottom - height));
            assert_eq!(config.panel_corner(config.weather_at, height, HIGH, HIGH), (SCREEN - PANEL_EDGE - PANEL_WIDTH, bottom - height));
            let (left, top) = config.panel_corner(config.panel_percent((700.0, 300.0), height, HIGH), height, HIGH, HIGH);
            assert!((left - 700.0).abs() < 2.0 && (top - 300.0).abs() < 2.0, "{left} {top}");
            assert_eq!(config.panel_percent((-900.0, 9000.0), height, HIGH), (0.0, 100.0));
        }
        // Higher than the screen: stays at the bottom.
        assert_eq!(config.panel_percent((24.0, 0.0), 2000.0, HIGH), (0.0, 100.0));
        assert_eq!(config.panel_corner((0.0, 0.0), 2000.0, HIGH, HIGH).1, bottom - 2000.0);
    }

    #[test]
    fn goes_where_it_is_moved() {
        let mut config = Config::default();
        config.move_clock(300.0, 500.0, HIGH);
        let b = config.clock_box(HIGH, HIGH);
        assert!((b.left - 300.0).abs() < 2.0 && (b.top - 500.0).abs() < 2.0, "{b:?}");
        config.move_clock(-900.0, 9000.0, HIGH);
        assert_eq!((config.clock, config.clock_x, config.clock_y), (ClockPlace::Custom, 0.0, 100.0));
    }
}
