//! config.toml. Comments and unknown keys in the file are kept.

use crate::clock::tenths;
use crate::{ClockPlace, config_file};
use std::{fs, io, path::Path};
use toml_edit::{Array, DocumentMut, Item, TomlError, value};

/// The looks to pick from: the name in config.toml and the label in the app. The first one is the usual one.
pub const CLOCK_STYLES: &[(&str, &str)] = &[("blocks", "Blocks"), ("tiles", "Tiles"), ("dots", "Dots"), ("led", "LED board"), ("segments", "Seven segments"), ("neon", "Neon tubes"), ("outline", "Outline"), ("stripes", "Stripes"), ("cubes", "3D cubes"), ("numbers", "Made of numbers"), ("flip", "Flip cards")];
/// What a digit does when it changes.
pub const CLOCK_CHANGES: &[(&str, &str)] = &[("none", "Nothing"), ("morph", "Morph"), ("debris", "Fall apart"), ("rain", "Rain"), ("explode", "Explode"), ("swirl", "Swirl"), ("dissolve", "Dissolve"), ("roll", "Roll")];
pub const PANEL_STYLES: &[(&str, &str)] = &[("classic", "Classic"), ("minimal", "Minimal"), ("card", "Card"), ("glass", "Glass"), ("double", "Double line"), ("brackets", "Corners")];

macro_rules! switches {
    ($($(#[$doc:meta])* $key:ident = $default:literal,)*) => {
        /// Everything that can be turned on and off; each one is a key in config.toml.
        #[derive(Clone, Debug, PartialEq)]
        pub struct Switches { $($(#[$doc])* pub $key: bool,)* }

        impl Default for Switches {
            fn default() -> Self { Self { $($key: $default,)* } }
        }

        impl Switches {
            pub const KEYS: &[&str] = &[$(stringify!($key),)*];

            pub fn get(&self, key: &str) -> bool {
                match key { $(stringify!($key) => self.$key,)* _ => false }
            }

            pub fn set(&mut self, key: &str, on: bool) {
                match key { $(stringify!($key) => self.$key = on,)* _ => {} }
            }
        }
    };
}

switches! {
    show_clock = true,
    show_seconds = true,
    show_date = true,
    show_system = true,
    show_weather = true,
    // rows of the system panel
    show_cpu = true,
    show_cpu_details = false,
    show_cores = false,
    show_gpu = true,
    show_gpu_details = false,
    show_ram = true,
    show_swap = false,
    show_disk = false,
    show_network = false,
    show_uptime = false,
    show_temperatures = true,
    show_graphs = true,
    show_power_profile = true,
    show_game = true,
    // rows of the weather panel
    show_weather_details = true,
    show_sun_times = true,
    show_season = true,
    // the scene
    weather_effects = true,
    seasons = true,
    day_night = true,
    particles = true,
    glow = true,
    vignette = true,
    // panels and colours like the COSMIC desktop
    cosmic_look = false,
    // the lock screen: its own choice of panels, no clock because it has one
    lock_screen = false,
    lock_system = false,
    lock_weather = false,
    // motion
    animate = true,
    animate_while_gaming = false,
    // the Milky Way: a soft light under the cursor, light drifting along the arms, stars that flare
    animate_cursor = false,
    animate_arms = false,
    animate_flares = false,
    // the cursor scatters the stars of the disc, and they snap back, with a bounce if wanted
    animate_stars = false,
    animate_stars_recoil = true,
    // far behind the galaxy: threads of the cosmic web, nebulae, dust
    deep_web = false,
    deep_nebula = false,
    deep_dust = false,
    // two layers: the cursor acts on the galaxy only
    deep_apart = false,
    // nebulae and some dust in a second colour (with the COSMIC look)
    deep_second = false,
    // still detail: distant galaxies, star clusters, dust lanes, truer star colours
    deep_detail = false,
    // hidden faint stars show around the cursor light
    animate_cursor_reveal = false,
    // a few stars slowly brighten and dim
    animate_variables = false,
    // rare things to see
    animate_comet = false,
    animate_supernova = false,
    animate_lens = false,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    pub city: String,
    /// Follow the last Steam game played, if there is a scene for it.
    pub game_sync: bool,
    /// The chosen scene; also used when the game has none.
    pub scene: String,
    /// Coloured squares instead of characters.
    pub pixels: bool,
    /// Colour of the COSMIC look as `#rrggbb`; anything else follows the desktop.
    pub cosmic_color: String,
    /// The second colour, written the same way.
    pub cosmic_color2: String,
    /// Scenes the settings app does not offer.
    pub hidden: Vec<String>,
    /// The settings app shows its page for making one's own scenes.
    pub creator_page: bool,
    pub clock: ClockPlace,
    /// One name from `CLOCK_STYLES`, `CLOCK_CHANGES` and `PANEL_STYLES`.
    pub clock_style: String,
    pub clock_change: String,
    pub panel_style: String,
    /// In percent of the usual size at that place.
    pub clock_size: i64,
    /// For `ClockPlace::Custom`, in percent of the free room: 0 = left or top edge, 100 = right or bottom edge.
    pub clock_x: f64,
    pub clock_y: f64,
    /// Places of the two panels, in percent of the free room like `clock_x` and `clock_y`.
    pub system_at: (f64, f64),
    pub weather_at: (f64, f64),
    pub bottom_margin: i64,
    pub font: String,
    pub fps_performance: i64,
    pub fps_balanced: i64,
    /// Strength of the light under the cursor and along the arms, in percent.
    pub cursor_strength: i64,
    pub arms_strength: i64,
    /// Seconds from one star flare to the next.
    pub flare_every: i64,
    /// How hard the cursor pushes the stars, in percent.
    pub stars_strength: i64,
    /// Strength of what is far behind the galaxy, in percent.
    pub deep_strength: i64,
    /// Seconds from one shooting star to the next, in scenes with a turning disc.
    pub shoot_every: i64,
    /// Minutes from one rare event to the next.
    pub comet_minutes: i64,
    pub supernova_minutes: i64,
    pub lens_minutes: i64,
    pub on: Switches,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            city: String::new(),
            game_sync: true,
            scene: "milkyway".into(),
            pixels: false,
            cosmic_color: "theme".into(),
            cosmic_color2: "theme".into(),
            hidden: vec![],
            creator_page: false,
            clock: ClockPlace::Center,
            clock_style: "blocks".into(),
            clock_change: "none".into(),
            panel_style: "classic".into(),
            clock_size: 100,
            clock_x: 50.0,
            clock_y: 34.0,
            system_at: (0.0, 100.0),
            weather_at: (100.0, 100.0),
            bottom_margin: 80,
            font: "JetBrainsMono NFM".into(),
            fps_performance: 30,
            fps_balanced: 15,
            cursor_strength: 50,
            arms_strength: 50,
            flare_every: 45,
            stars_strength: 50,
            deep_strength: 50,
            shoot_every: 23,
            comet_minutes: 240,
            supernova_minutes: 1440,
            lens_minutes: 480,
            on: Switches::default(),
        }
    }
}

impl Config {
    /// Smallest and largest `clock_size`.
    pub const CLOCK_SIZES: (i64, i64) = (25, 200);

    pub fn parse(text: &str) -> Result<Self, TomlError> {
        let doc: DocumentMut = text.parse()?;
        let d = Self::default();
        let string = |key: &str| doc.get(key).and_then(Item::as_str).map(str::to_owned);
        let number = |key: &str, or: i64| doc.get(key).and_then(Item::as_integer).unwrap_or(or);
        let percent = |key: &str, or: f64| {
            let item = doc.get(key).and_then(|v| v.as_float().or(v.as_integer().map(|v| v as f64)));
            item.filter(|v| v.is_finite()).map_or(or, tenths)
        };
        let flag = |key: &str| doc.get(key).and_then(Item::as_bool);
        // Before `game_sync` existed, scene = "auto" followed the game and any other value did not.
        let scene = string("scene").filter(|s| !s.is_empty());
        let picked = scene.clone().filter(|s| s != "auto");
        let mut on = Switches::default();
        for key in Switches::KEYS {
            if let Some(v) = flag(key) {
                on.set(key, v);
            }
        }
        let choice = |key: &str, list: &[(&str, &str)]| string(key).filter(|s| list.iter().any(|c| c.0 == s)).unwrap_or_else(|| list[0].0.into());
        Ok(Self {
            clock_style: choice("clock_style", CLOCK_STYLES),
            clock_change: choice("clock_change", CLOCK_CHANGES),
            panel_style: choice("panel_style", PANEL_STYLES),
            city: string("city").unwrap_or_default(),
            game_sync: flag("game_sync").unwrap_or(picked.is_none()),
            scene: picked.unwrap_or(d.scene),
            pixels: string("style").is_some_and(|s| s == "pixels"),
            cosmic_color: string("cosmic_color").unwrap_or(d.cosmic_color),
            cosmic_color2: string("cosmic_color2").unwrap_or(d.cosmic_color2),
            creator_page: flag("creator_page").unwrap_or(false),
            hidden: doc.get("hidden").and_then(Item::as_array).map_or(vec![], |a| a.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect()),
            clock: string("clock").and_then(|s| ClockPlace::ALL.into_iter().find(|p| p.name() == s)).unwrap_or(d.clock),
            clock_size: number("clock_size", d.clock_size).clamp(Self::CLOCK_SIZES.0, Self::CLOCK_SIZES.1),
            clock_x: percent("clock_x", d.clock_x),
            clock_y: percent("clock_y", d.clock_y),
            system_at: (percent("system_x", d.system_at.0), percent("system_y", d.system_at.1)),
            weather_at: (percent("weather_x", d.weather_at.0), percent("weather_y", d.weather_at.1)),
            bottom_margin: number("bottom_margin", d.bottom_margin).clamp(0, 400),
            font: string("font").unwrap_or(d.font),
            fps_performance: number("fps_performance", d.fps_performance).clamp(1, 60),
            fps_balanced: number("fps_balanced", d.fps_balanced).clamp(1, 60),
            cursor_strength: number("cursor_strength", d.cursor_strength).clamp(10, 100),
            arms_strength: number("arms_strength", d.arms_strength).clamp(10, 100),
            flare_every: number("flare_every", d.flare_every).clamp(10, 300),
            stars_strength: number("stars_strength", d.stars_strength).clamp(10, 100),
            deep_strength: number("deep_strength", d.deep_strength).clamp(10, 100),
            shoot_every: number("shoot_every", d.shoot_every).clamp(10, 3600),
            comet_minutes: number("comet_minutes", d.comet_minutes).clamp(1, 20000),
            supernova_minutes: number("supernova_minutes", d.supernova_minutes).clamp(1, 20000),
            lens_minutes: number("lens_minutes", d.lens_minutes).clamp(1, 20000),
            on,
        })
    }

    /// Put these settings into the text of an existing file.
    pub fn apply(&self, text: &str) -> Result<String, TomlError> {
        let mut doc: DocumentMut = text.parse()?;
        let mut set = |key: &str, new: Item| match (doc.get_mut(key).and_then(Item::as_value_mut), new.into_value()) {
            (Some(old), Ok(mut new)) => {
                *new.decor_mut() = old.decor().clone(); // keeps a comment on the same line
                *old = new;
            }
            (None, Ok(new)) => {
                doc.insert(key, value(new));
            }
            _ => {}
        };
        set("city", value(self.city.trim()));
        set("game_sync", value(self.game_sync));
        set("scene", value(&self.scene));
        set("style", value(if self.pixels { "pixels" } else { "ascii" }));
        set("cosmic_color", value(&self.cosmic_color));
        set("cosmic_color2", value(&self.cosmic_color2));
        set("creator_page", value(self.creator_page));
        set("hidden", value(self.hidden.iter().collect::<Array>()));
        set("clock", value(self.clock.name()));
        set("clock_style", value(&self.clock_style));
        set("clock_change", value(&self.clock_change));
        set("panel_style", value(&self.panel_style));
        set("clock_size", value(self.clock_size));
        set("clock_x", value(self.clock_x));
        set("clock_y", value(self.clock_y));
        for (x, y, at) in [("system_x", "system_y", self.system_at), ("weather_x", "weather_y", self.weather_at)] {
            set(x, value(at.0));
            set(y, value(at.1));
        }
        set("bottom_margin", value(self.bottom_margin));
        set("font", value(&self.font));
        set("fps_performance", value(self.fps_performance));
        set("fps_balanced", value(self.fps_balanced));
        set("cursor_strength", value(self.cursor_strength));
        set("arms_strength", value(self.arms_strength));
        set("flare_every", value(self.flare_every));
        set("stars_strength", value(self.stars_strength));
        set("deep_strength", value(self.deep_strength));
        set("shoot_every", value(self.shoot_every));
        set("comet_minutes", value(self.comet_minutes));
        set("supernova_minutes", value(self.supernova_minutes));
        set("lens_minutes", value(self.lens_minutes));
        for key in Switches::KEYS {
            set(key, value(self.on.get(key)));
        }
        Ok(doc.to_string())
    }

    pub fn load() -> Result<Self, String> {
        Self::load_from(&config_file())
    }

    pub fn load_from(path: &Path) -> Result<Self, String> {
        match fs::read_to_string(path) {
            Ok(text) => Self::parse(&text).map_err(|e| format!("config.toml has a mistake: {}", e.message())),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(format!("config.toml cannot be read: {e}")),
        }
    }

    pub fn save(&self) -> Result<(), String> {
        self.save_to(&config_file())
    }

    pub fn save_to(&self, path: &Path) -> Result<(), String> {
        // A link, for example into a dotfiles folder, must stay a link: write to the file behind it.
        let path = fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
        let old = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(format!("config.toml cannot be read: {e}")),
        };
        let new = self.apply(&old).map_err(|e| format!("config.toml has a mistake: {}", e.message()))?;
        let tmp = path.with_extension("toml.tmp");
        fs::create_dir_all(path.parent().unwrap())
            .and_then(|()| fs::write(&tmp, new))
            .and_then(|()| fs::rename(&tmp, &path))
            .map_err(|e| format!("Settings could not be saved: {e}"))
    }

    /// Frames per second for a power profile; 0 = the picture stands still.
    pub fn frame_rate(&self, profile: Option<&str>, playing: bool) -> i64 {
        if !self.on.animate || profile == Some("power-saver") || (playing && !self.on.animate_while_gaming) {
            return 0;
        }
        if profile == Some("performance") { self.fps_performance } else { self.fps_balanced }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_comments_and_other_keys() {
        let text = "# my city\ncity = \"\" # note\nmine = \"Hack\"\n";
        let mut config = Config { city: "Košice".into(), fps_balanced: 20, cursor_strength: 30, arms_strength: 70, flare_every: 90, stars_strength: 80, creator_page: true, deep_strength: 40, shoot_every: 600, comet_minutes: 9, supernova_minutes: 99, lens_minutes: 7, ..Config::default() };
        config.on.show_disk = true;
        config.pixels = true;
        (config.clock_style, config.clock_change, config.panel_style) = ("neon".into(), "debris".into(), "glass".into());
        config.on.glow = false;
        config.cosmic_color = "#5000ff".into();
        config.cosmic_color2 = "#ff5000".into();
        config.hidden = vec!["arch".into(), "275850".into()];
        let out = config.apply(text).unwrap();
        assert!(out.contains("# my city\ncity = \"Košice\" # note\nmine = \"Hack\"\n"), "{out}");
        assert_eq!(Config::parse(&out).unwrap(), config);
    }

    #[test]
    fn a_linked_file_stays_a_link() {
        let dir = std::env::temp_dir().join(format!("raster-config-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let (real, link) = (dir.join("dotfile.toml"), dir.join("config.toml"));
        fs::write(&real, "# mine\n").unwrap();
        std::os::unix::fs::symlink(&real, &link).unwrap();
        let config = Config { city: "Brno".into(), ..Config::default() };
        config.save_to(&link).unwrap();
        assert!(link.is_symlink() && fs::read_to_string(&real).unwrap().contains("# mine\n"));
        assert_eq!(Config::load_from(&real).unwrap(), config);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn defaults_fill_missing_values() {
        assert_eq!(Config::parse("").unwrap(), Config::default());
        assert!(Config::parse("city = ").is_err());
        assert_eq!(Config::parse("fps_balanced = 900\nshow_cpu = 3").unwrap().fps_balanced, 60);
    }

    #[test]
    fn clock_settings() {
        let read = |text: &str| Config::parse(text).map(|c| (c.clock, c.clock_size, c.clock_x, c.clock_y)).unwrap();
        assert_eq!(read("clock = \"bottom-right\""), (ClockPlace::BottomRight, 100, 50.0, 34.0));
        assert_eq!(read("clock = \"custom\"\nclock_size = 130\nclock_x = 7\nclock_y = 33.33"), (ClockPlace::Custom, 130, 7.0, 33.3));
        assert_eq!(read("clock = \"moon\"\nclock_size = 9000\nclock_x = -4\nclock_y = nan"), (ClockPlace::Center, 200, 0.0, 34.0));
        let config = Config { clock: ClockPlace::Custom, clock_size: 60, clock_x: 12.3, clock_y: 100.0, system_at: (50.0, 0.0), weather_at: (7.5, 33.3), ..Config::default() };
        assert_eq!(Config::parse(&config.apply("").unwrap()).unwrap(), config);
    }

    #[test]
    fn old_files_keep_their_meaning() {
        let read = |text: &str| Config::parse(text).map(|c| (c.game_sync, c.scene)).unwrap();
        assert_eq!(read("scene = \"auto\""), (true, "milkyway".into()));
        assert_eq!(read("scene = \"1657630\""), (false, "1657630".into()));
        assert_eq!(read("scene = \"cosmos\"\ngame_sync = true"), (true, "cosmos".into()));
    }

    #[test]
    fn frame_rate_follows_the_power_profile() {
        let mut c = Config::default();
        assert_eq!((c.frame_rate(Some("performance"), false), c.frame_rate(Some("balanced"), false), c.frame_rate(None, false)), (30, 15, 15));
        assert_eq!((c.frame_rate(Some("power-saver"), false), c.frame_rate(Some("performance"), true)), (0, 0));
        c.on.animate_while_gaming = true;
        assert_eq!(c.frame_rate(Some("performance"), true), 30);
        c.on.animate = false;
        assert_eq!(c.frame_rate(Some("performance"), false), 0);
    }
}
