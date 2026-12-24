//! Finding scene files: personal ones first, then those that came with the program.

use crate::{NAME, personal_scenes};
use std::{env, fs, path::PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub struct Scene {
    /// File name without `.txt`: a Steam app id, or any name.
    pub id: String,
    pub title: String,
    pub game: Option<String>,
    pub path: PathBuf,
}

/// Folders with scenes; an earlier folder wins when a name exists twice.
pub fn scene_folders() -> Vec<PathBuf> {
    let mut list = vec![personal_scenes()];
    // For working on the project: ASCII_WALLPAPER_SCENES=$PWD/scenes
    list.extend(env::var_os("ASCII_WALLPAPER_SCENES").map(PathBuf::from));
    if let Some(data) = personal_scenes().parent() {
        list.push(data.join("bundled"));
    }
    let system = env::var("XDG_DATA_DIRS").unwrap_or_default();
    let system = if system.is_empty() { "/usr/local/share:/usr/share" } else { &system };
    list.extend(system.split(':').map(|dir| PathBuf::from(dir).join(NAME).join("bundled")));
    list
}

/// The file of a scene: by its name, or the file itself when `id` is a path to a `.txt` file.
pub fn find_scene(id: &str) -> Option<PathBuf> {
    if id.contains('/') || id.ends_with(".txt") {
        return Some(PathBuf::from(id)).filter(|path| path.is_file());
    }
    if id.is_empty() {
        return None;
    }
    scene_folders().into_iter().map(|dir| dir.join(format!("{id}.txt"))).find(|path| path.is_file())
}

/// All scenes: those without a game first, then by the name of the game.
pub fn scenes() -> Vec<Scene> {
    let mut list: Vec<Scene> = Vec::new();
    for path in scene_folders().iter().filter_map(|dir| fs::read_dir(dir).ok()).flatten().flatten().map(|entry| entry.path()) {
        let Some(id) = path.file_stem().and_then(|s| s.to_str()).map(str::to_owned) else { continue };
        if path.extension().is_none_or(|e| e != "txt") || list.iter().any(|s| s.id == id) {
            continue;
        }
        let Ok(text) = fs::read_to_string(&path) else { continue };
        let field = |key: &str| text.lines().take_while(|l| !l.starts_with("---")).find_map(|l| l.strip_prefix(key).map(|v| v.trim().to_owned()));
        list.push(Scene { title: field("title: ").unwrap_or_else(|| id.clone()), game: field("game: "), id, path });
    }
    list.sort_by_key(|s| (s.game.is_some(), s.game.clone().unwrap_or_default().to_lowercase(), s.title.to_lowercase()));
    list
}
