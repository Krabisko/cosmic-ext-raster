//! Keeps the picture for one monitor size. Knows nothing about windows, so --preview uses it too.

use crate::canvas::Canvas;
use crate::gpu::{Gpu, Sheet};
use crate::metrics::Metrics;
use crate::overlay::{Facts, Overlay};
use crate::scene::{COLS, Rgb, SceneFile, hex, parse};
use crate::steam::Game;
use crate::times::{Phase, Season};
use crate::weather::Weather;
use crate::world::{Conditions, World};
use ascii_wallpaper_common::{Config, cosmic_theme, find_scene};
use chrono::{DateTime, Datelike, Local, Timelike};
use std::{fs, path::PathBuf, time::Duration, time::Instant, time::SystemTime};

/// Everything the worker found out.
#[derive(Clone, Debug, Default)]
pub struct Data {
    /// Changes with every new reading.
    pub version: u64,
    pub game: Option<Game>,
    pub metrics: Option<Metrics>,
    pub weather: Option<Weather>,
    pub profile: Option<String>,
    /// Only previews choose the season.
    pub season: Option<Season>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Size {
    pub width: u32,
    pub height: u32,
    /// Height in the units of the desktop, for the space kept free at the bottom.
    pub logical_height: u32,
}

/// The picture for a monitor and a scene: a whole number of pixels per character, scaled to fit when shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Grid {
    pub width: u32,
    pub height: u32,
    pub logical_height: u32,
    /// Pixels per character.
    pub cw: usize,
    pub ch: usize,
    pub cols: usize,
    pub rows: usize,
}

impl Grid {
    fn new(screen: Size, cols: usize) -> Self {
        // Rather too large than too small: scaling down keeps the characters sharper.
        let cw = (screen.width as usize).div_ceil(cols).max(2);
        let width = (cw * cols) as u32;
        let height = ((width as f64 * screen.height as f64 / screen.width.max(1) as f64).round() as u32).max(1);
        Self { width, height, logical_height: screen.logical_height.max(1), cw, ch: cw * 2, cols, rows: (height as usize).div_ceil(cw * 2) }
    }
}

/// Colours of the COSMIC desktop.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Desktop {
    pub accent: Rgb,
    pub base: Rgb,
}

impl Desktop {
    /// The dark theme in use, also on a light desktop: the scenes are dark.
    /// shortcut: reads theme format v2 only, else COSMIC's standard colours; extend when a v3 appears.
    fn read(chosen: &str) -> Self {
        let color = |part: &str, or: Rgb| fs::read_to_string(cosmic_theme(part)).ok().and_then(|t| first_color(&t)).unwrap_or(or);
        Self { accent: hex(chosen).unwrap_or_else(|| color("accent", [99.0, 208.0, 223.0])), base: color("background", [27.0, 27.0, 27.0]) }
    }
}

/// The first `base: "#RRGGBBAA"` in a theme file.
fn first_color(text: &str) -> Option<Rgb> {
    hex(text.split_once("base: \"")?.1.get(..7)?)
}

/// A scene file and when it was changed.
type Source = Option<(PathBuf, Option<SystemTime>)>;

pub struct Painter {
    size: Size,
    pub grid: Grid,
    canvas: Canvas,
    pub sheet: Option<Sheet>,
    font: String,
    source: Source,
    looked: Option<Instant>,
    wanted: String,
    file: SceneFile,
    accent: Option<Rgb>,
    desktop: Option<Desktop>,
    /// Height of the system panel as last drawn, on a screen 1920 wide.
    pub system_height: f64,
    world: Option<World>,
    world_key: String,
    overlay_key: String,
    drawn_at: Option<f64>,
}

/// The scene to show: the game's own one if that is wanted and exists, else the chosen one.
fn scene_for(config: &Config, data: &Data) -> Option<PathBuf> {
    let game = data.game.as_ref().filter(|_| config.game_sync).and_then(|g| find_scene(&g.appid));
    let found = game.or_else(|| find_scene(&config.scene)).or_else(|| find_scene("default"))?;
    // The bundled scenes exist a second time, finer, for the pixel style.
    let finer = found.parent()?.join("pixels").join(found.file_name()?);
    Some(if config.pixels && finer.is_file() { finer } else { found })
}

/// The settings for the lock screen: its own panels, and no clock because it has one.
pub fn for_lock_screen(config: &Config) -> Config {
    let mut out = config.clone();
    (out.on.show_system, out.on.show_weather) = (out.on.lock_system, out.on.lock_weather);
    (out.on.show_clock, out.on.show_seconds, out.on.show_date) = (false, false, false);
    out
}

impl Painter {
    pub fn new(size: Size) -> Self {
        Self {
            size,
            grid: Grid::new(size, COLS),
            canvas: Canvas::new(0, 0, false),
            sheet: None,
            font: String::new(),
            source: None,
            looked: None,
            wanted: String::new(),
            file: parse(""),
            accent: None,
            desktop: None,
            system_height: 0.0,
            world: None,
            world_key: String::new(),
            overlay_key: String::new(),
            drawn_at: None,
        }
    }

    /// Look for the scene file again now and then, so that edits show up by themselves.
    fn find_scene(&mut self, config: &Config, data: &Data) {
        let wanted = format!("{} {} {} {} {} {:?}", config.on.cosmic_look, config.cosmic_color, config.pixels, config.game_sync, config.scene, data.game.as_ref().map(|g| &g.appid));
        if wanted == self.wanted && self.looked.is_some_and(|at| at.elapsed() < Duration::from_secs(2)) {
            return;
        }
        (self.wanted, self.looked) = (wanted, Some(Instant::now()));
        self.desktop = config.on.cosmic_look.then(|| Desktop::read(&config.cosmic_color));
        let source: Source = scene_for(config, data).map(|path| {
            let changed = fs::metadata(&path).and_then(|m| m.modified()).ok();
            (path, changed)
        });
        if source != self.source || self.world.is_none() {
            let text = source.as_ref().and_then(|(path, _)| fs::read(path).ok()).unwrap_or_default();
            self.file = parse(&String::from_utf8_lossy(&text));
            self.accent = hex(self.file.head("accent"));
            self.source = source;
            self.world = None;
        }
    }

    /// Update the picture for time t; returns false if nothing had to change.
    pub fn draw(&mut self, gpu: &Gpu, config: &Config, data: &Data, now: DateTime<Local>, t: f64, moving: bool) -> Result<bool, String> {
        let on = &config.on;
        self.find_scene(config, data);
        let grid = Grid::new(self.size, self.file.cols());
        if self.sheet.is_none() || self.font != config.font || self.grid != grid {
            self.sheet = Some(gpu.sheet(grid, &config.font)?);
            (self.grid, self.font) = (grid, config.font.clone());
            self.canvas = Canvas::new(grid.rows, grid.cols, config.pixels);
            self.overlay_key.clear();
        }
        let weather = data.weather.as_ref().filter(|w| !config.city.is_empty() || w.place.query.is_empty());
        let sun = Weather::sun(weather);
        let clock = Weather::hour(weather, &now);
        let phase = if on.day_night { Phase::of(clock, sun) } else { Phase::Day };
        let season = data.season.unwrap_or_else(|| Season::of(now.month(), weather.map_or(1.0, |w| w.place.lat)));
        let outside = weather.filter(|_| on.weather_effects);
        // The sun and moon move slowly, so the world is rebuilt every 10 minutes.
        let key = format!("{phase:?} {season:?} {} {} {:?} {} {} {}", now.date_naive(), (clock * 6.0) as i64, outside.map(|w| (w.code, w.wind, w.temp)), on.seasons, on.particles, config.pixels);
        let mut fresh = false;
        if self.world.is_none() || key != self.world_key {
            let hour = if on.day_night { clock } else { 12.0 };
            let now = Conditions { phase, season, weather: outside.cloned(), day: now.date_naive(), hour, sun, seasons: on.seasons, particles: on.particles, pixels: config.pixels };
            self.canvas.pixels = config.pixels;
            self.world = Some(World::new(self.grid.rows, &self.file, &now));
            (self.world_key, fresh) = (key, true);
        }
        let second = (moving && on.show_seconds).then(|| now.second());
        let key = format!("{} {} {second:?} {moving} {phase:?} {config:?} {:?} {:?}", data.version, now.minute(), self.accent, self.desktop);
        let sheet = self.sheet.as_ref().unwrap();
        if key != self.overlay_key {
            let facts = Facts { config, data, now, phase, season, sun, weather, accent: self.accent, desktop: self.desktop, moving };
            let overlay = Overlay::draw(self.grid, &facts).map_err(|e| e.to_string())?;
            gpu.set_overlay(sheet, &overlay);
            self.system_height = overlay.system_height;
            (self.overlay_key, fresh) = (key, true);
        }
        if !fresh && self.drawn_at == Some(t) {
            return Ok(false);
        }
        self.drawn_at = Some(t);
        self.world.as_ref().unwrap().frame(&mut self.canvas, t);
        gpu.draw(sheet, &self.canvas, on.glow, on.vignette, self.desktop);
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ascii_wallpaper_common::Switches;

    /// The desktop and the lock screen have their own panels.
    #[test]
    fn lock_screen_panels() {
        let mut config = Config::default();
        config.on.lock_weather = true;
        let on = for_lock_screen(&config).on;
        assert_eq!((on.show_clock, on.show_seconds, on.show_date, on.show_system, on.show_weather), (false, false, false, false, true));
        assert!(config.on.show_clock && config.on.show_system);
    }

    /// Every switch must change the picture. The two for motion only change the frame rate, and some are for the lock screen.
    #[test]
    fn every_switch_does_something() {
        use chrono::TimeZone;
        let Ok(gpu) = Gpu::new(crate::gpu::instance(), None) else {
            eprintln!("no graphics card here: not tested");
            return;
        };
        let now = Local.with_ymd_and_hms(2026, 10, 12, 20, 12, 30).unwrap();
        let at = |h: i64| now.timestamp() + (h - 20) * 3600;
        let offset = Some(now.offset().local_minus_utc());
        let place = crate::weather::Place { query: "x".into(), ..Default::default() };
        let weather = Weather { place, at: now.timestamp(), code: 63, temp: 8.0, wind: 14.0, sunrise: at(7), sunset: at(18), utc_offset: offset, ..Weather::default() };
        let game = Game { appid: String::new(), name: "Game".into(), running: true };
        let data = Data { game: Some(game), metrics: Some(crate::preview::made_up(22.0)), weather: Some(weather), profile: Some("balanced".into()), season: Some(Season::Autumn), ..Data::default() };
        let scene = concat!(env!("CARGO_MANIFEST_DIR"), "/../scenes/default.txt");
        let usual = Config { city: "x".into(), game_sync: false, scene: scene.into(), font: "monospace".into(), ..Config::default() };
        let mut painter = Painter::new(Size { width: 1920, height: 1080, logical_height: 1080 });
        let mut look = |config: &Config| {
            painter.draw(&gpu, config, &data, now, 22.0, true).unwrap();
            gpu.read(painter.sheet.as_ref().unwrap()).unwrap()
        };
        let first = look(&usual);
        for key in Switches::KEYS.iter().filter(|k| !k.starts_with("animate") && !k.starts_with("lock_")) {
            let mut config = usual.clone();
            config.on.set(key, !config.on.get(key));
            assert!(look(&config) != first, "{key} changes nothing");
        }
        assert!(look(&Config { pixels: true, ..usual.clone() }) != first, "the style changes nothing");
        let mut orange = Config { cosmic_color: "#ff5000".into(), ..usual.clone() };
        orange.on.cosmic_look = true;
        let violet = Config { cosmic_color: "#5000ff".into(), ..orange.clone() };
        assert!(look(&orange) != look(&violet), "the colour changes nothing");
        assert!(look(&usual) == first, "the picture comes back");
    }

    #[test]
    fn theme_colors() {
        assert_eq!(first_color("(\n    base: \"#FF5000FF\",\n    component: (base: \"#201448FF\")"), Some([255.0, 80.0, 0.0]));
        for broken in ["", "base: \"", "base: \"#12", "base: (red: 0.38)"] {
            assert_eq!(first_color(broken), None);
        }
    }

    /// What the running wallpaper must notice by itself: another scene, an edited file, a switch.
    #[test]
    fn changes_show_up_while_running() {
        let Ok(gpu) = Gpu::new(crate::gpu::instance(), None) else {
            eprintln!("no graphics card here: not tested");
            return;
        };
        let dir = std::env::temp_dir().join(format!("ascii-wallpaper-painter-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let (one, two) = (dir.join("one.txt"), dir.join("two.txt"));
        fs::write(&one, "sky: off\n--- layer\n####\n").unwrap();
        fs::write(&two, "sky: off\n--- layer\n@@@@@@@@\n").unwrap();
        let mut config = Config { game_sync: false, scene: one.to_str().unwrap().into(), font: "monospace".into(), ..Config::default() };
        let mut painter = Painter::new(Size { width: 640, height: 360, logical_height: 360 });
        let (data, now) = (Data::default(), Local::now());
        let mut look = |config: &Config| {
            let new = painter.draw(&gpu, config, &data, now, 1.0, false).unwrap();
            (new, gpu.read(painter.sheet.as_ref().unwrap()).unwrap())
        };
        let (_, first) = look(&config);
        assert_eq!(look(&config), (false, first.clone()), "nothing changed, nothing drawn");
        config.scene = two.to_str().unwrap().into();
        let (new, second) = look(&config);
        assert!(new && second != first, "another scene");
        config.on.show_clock = false;
        let (new, third) = look(&config);
        assert!(new && third != second, "a switch");
        std::thread::sleep(Duration::from_millis(2100));
        fs::write(&two, "sky: off\n--- layer\n@@@@@@@@\n@@@@@@@@\n@@@@@@@@\n").unwrap();
        let (new, fourth) = look(&config);
        assert!(new && fourth != third, "an edited file");
        fs::remove_dir_all(dir).unwrap();
    }
}
