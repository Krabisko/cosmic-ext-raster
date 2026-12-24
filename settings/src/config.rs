//! The wallpaper's config.toml. Comments and unknown keys in the file are kept.

use std::{fs, io, path::PathBuf};
use toml_edit::{DocumentMut, value};

#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    pub city: String,
    pub scene: String,
    pub clock_in_corner: bool,
    pub bottom_margin: i64,
    pub animate: bool,
    pub animate_while_gaming: bool,
    pub fps_performance: i64,
    pub fps_balanced: i64,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            city: String::new(),
            scene: "auto".into(),
            clock_in_corner: false,
            bottom_margin: 80,
            animate: true,
            animate_while_gaming: false,
            fps_performance: 30,
            fps_balanced: 15,
        }
    }
}

pub fn home() -> PathBuf {
    std::env::home_dir().unwrap_or_default()
}

fn path() -> PathBuf {
    home().join(".config/cosmic-ext-ascii-wallpaper/config.toml")
}

impl Config {
    pub fn parse(text: &str) -> Result<Self, toml_edit::TomlError> {
        let doc: DocumentMut = text.parse()?;
        let d = Self::default();
        let string = |key: &str, or: &str| doc.get(key).and_then(|v| v.as_str()).unwrap_or(or).to_owned();
        let number = |key: &str, or: i64| doc.get(key).and_then(|v| v.as_integer()).unwrap_or(or);
        let flag = |key: &str, or: bool| doc.get(key).and_then(|v| v.as_bool()).unwrap_or(or);
        Ok(Self {
            city: string("city", ""),
            scene: string("scene", "auto"),
            clock_in_corner: string("clock", "center") == "bottom-right",
            bottom_margin: number("bottom_margin", d.bottom_margin),
            animate: flag("animate", d.animate),
            animate_while_gaming: flag("animate_while_gaming", d.animate_while_gaming),
            fps_performance: number("fps_performance", d.fps_performance),
            fps_balanced: number("fps_balanced", d.fps_balanced),
        })
    }

    /// Put these settings into the text of an existing file.
    pub fn apply(&self, text: &str) -> Result<String, toml_edit::TomlError> {
        let mut doc: DocumentMut = text.parse()?;
        let mut set = |key: &str, new: toml_edit::Item| match (doc.get_mut(key).and_then(|v| v.as_value_mut()), new.into_value()) {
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
        set("scene", value(&self.scene));
        set("clock", value(if self.clock_in_corner { "bottom-right" } else { "center" }));
        set("bottom_margin", value(self.bottom_margin));
        set("animate", value(self.animate));
        set("animate_while_gaming", value(self.animate_while_gaming));
        set("fps_performance", value(self.fps_performance));
        set("fps_balanced", value(self.fps_balanced));
        Ok(doc.to_string())
    }

    pub fn load() -> Result<Self, String> {
        match fs::read_to_string(path()) {
            Ok(text) => Self::parse(&text).map_err(|e| format!("config.toml has a mistake: {}", e.message())),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(format!("config.toml cannot be read: {e}")),
        }
    }

    pub fn save(&self) -> Result<(), String> {
        let path = path();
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_comments_and_other_keys() {
        let text = "# my city\ncity = \"\" # note\nfont = \"Hack\"\n";
        let config = Config { city: "Košice".into(), fps_balanced: 20, ..Config::default() };
        let out = config.apply(text).unwrap();
        assert!(out.contains("# my city\ncity = \"Košice\" # note\nfont = \"Hack\"\n"), "{out}");
        assert_eq!(Config::parse(&out).unwrap(), config);
    }

    #[test]
    fn defaults_fill_missing_values() {
        assert_eq!(Config::parse("").unwrap(), Config::default());
        assert!(Config::parse("city = ").is_err());
    }
}
