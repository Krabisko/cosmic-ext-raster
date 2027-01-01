//! What the wallpaper and its settings app share: the settings file, folders and the list of scenes.

mod clock;
mod config;
mod scenes;

pub use clock::{ClockBox, ClockPlace, PANEL_EDGE, PANEL_WIDTH, SCREEN, TH, TW, WEATHER_LINES};
pub use config::{CLOCK_CHANGES, CLOCK_STYLES, PANEL_STYLES, Config, Switches};
pub use scenes::{Scene, find_scene, scene_folders, scenes};

use std::{env, path::PathBuf};

pub const NAME: &str = "cosmic-ext-raster";

pub fn home() -> PathBuf {
    env::home_dir().unwrap_or_default()
}

/// A folder from an XDG variable, or its usual place below the home folder.
fn xdg(variable: &str, usual: &str) -> PathBuf {
    env::var_os(variable).map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| home().join(usual))
}

pub fn config_file() -> PathBuf {
    xdg("XDG_CONFIG_HOME", ".config").join(NAME).join("config.toml")
}

pub fn state_file() -> PathBuf {
    xdg("XDG_STATE_HOME", ".local/state").join(NAME).join("state.json")
}

/// A part of the dark COSMIC theme in use, for example "accent".
pub fn cosmic_theme(part: &str) -> PathBuf {
    xdg("XDG_CONFIG_HOME", ".config").join("cosmic/com.system76.CosmicTheme.Dark/v2").join(part)
}

/// Where people put their own scenes.
pub fn personal_scenes() -> PathBuf {
    xdg("XDG_DATA_HOME", ".local/share").join(NAME).join("scenes")
}
