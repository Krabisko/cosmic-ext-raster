//! Which Steam game runs now, or ran last.

use serde::{Deserialize, Serialize};
use std::{collections::HashMap, fs, path::Path, path::PathBuf};

/// App id -> name, last played.
pub type Games = HashMap<String, (String, i64)>;

/// The last game seen, as the state file keeps it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Seen {
    pub appid: String,
    pub name: String,
    pub at: i64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Game {
    pub appid: String,
    pub name: String,
    pub running: bool,
}

/// Where Steam is installed. Distributions differ; `~/.steam/steam` is a link Steam makes to the real place.
pub fn steam_folders(home: &Path) -> Vec<PathBuf> {
    let places = [".local/share/Steam", ".steam/steam", ".steam/debian-installation", ".var/app/com.valvesoftware.Steam/.local/share/Steam"];
    let mut found: Vec<PathBuf> = places.iter().filter_map(|p| fs::canonicalize(home.join(p)).ok()).collect();
    found.sort();
    found.dedup();
    found
}

/// The quoted `"key" "value"` pairs of a Steam file.
fn pairs(text: &str) -> impl Iterator<Item = (&str, &str)> {
    text.lines().filter_map(|line| {
        let mut parts = line.split('"').skip(1).step_by(2);
        Some((parts.next()?, parts.next()?))
    })
}

/// Games from every Steam library, without Proton and other tools.
pub fn installed(steam: &Path) -> Games {
    let mut games = Games::new();
    let libraries = fs::read_to_string(steam.join("steamapps/libraryfolders.vdf")).unwrap_or_default();
    for (_, library) in pairs(&libraries).filter(|(key, _)| *key == "path") {
        for entry in fs::read_dir(Path::new(library).join("steamapps")).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if !(name.starts_with("appmanifest_") && name.ends_with(".acf")) {
                continue;
            }
            let Ok(bytes) = fs::read(entry.path()) else { continue };
            let text = String::from_utf8_lossy(&bytes);
            let field = |key: &str| pairs(&text).find(|(k, _)| *k == key).map_or("", |(_, v)| v);
            let (id, name) = (field("appid"), field("name"));
            let tool = ["Proton ", "Proton-", "Steam Linux Runtime", "Steamworks"].iter().any(|t| name.starts_with(t));
            if !id.is_empty() && !tool {
                games.insert(id.into(), (name.into(), field("LastPlayed").parse().unwrap_or(0)));
            }
        }
    }
    games
}

/// Steam starts every game through `reaper SteamLaunch AppId=<id> -- ...`.
pub fn running(proc: &Path) -> Vec<String> {
    let mut found = Vec::new();
    for pid in pids(proc) {
        let line = fs::read(pid.join("cmdline")).unwrap_or_default();
        let mut words = line.split(|b| *b == 0).skip_while(|w| *w != b"SteamLaunch").skip(1);
        if let Some(id) = words.next().and_then(|w| w.strip_prefix(b"AppId=")) {
            let id = String::from_utf8_lossy(id).into_owned();
            if !found.contains(&id) {
                found.push(id);
            }
        }
    }
    found
}

fn pids(proc: &Path) -> impl Iterator<Item = PathBuf> {
    let number = |p: &PathBuf| p.file_name().is_some_and(|n| n.as_encoded_bytes().iter().all(u8::is_ascii_digit));
    fs::read_dir(proc).into_iter().flatten().flatten().map(|e| e.path()).filter(number)
}

/// Process folders of all programs with this name, sorted.
pub fn programs(name: &str, proc: &Path) -> Vec<PathBuf> {
    let mut found: Vec<_> = pids(proc).filter(|p| fs::read_to_string(p.join("comm")).is_ok_and(|c| c.trim() == name)).collect();
    found.sort();
    found
}

/// The game to show, and what to remember.
pub fn current(games: &Games, running: &[String], seen: Option<Seen>, now: i64) -> (Option<Game>, Option<Seen>) {
    if let Some((id, (name, _))) = running.iter().find_map(|id| games.get_key_value(id)) {
        let game = Game { appid: id.clone(), name: name.clone(), running: true };
        return (Some(game), Some(Seen { appid: id.clone(), name: name.clone(), at: now }));
    }
    let mut seen = seen;
    if let Some((id, (name, at))) = games.iter().max_by_key(|(_, g)| g.1)
        && *at > seen.as_ref().map_or(0, |s| s.at)
    {
        seen = Some(Seen { appid: id.clone(), name: name.clone(), at: *at });
    }
    (seen.clone().map(|s| Game { appid: s.appid, name: s.name, running: false }), seen)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ascii-wallpaper-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn reads_all_libraries_and_skips_tools() {
        let dir = folder("steam");
        let other = dir.join("other disk");
        for (lib, id, name, at) in [(&dir, "10", "One", "5"), (&other, "20", "Two: \u{e9}", "9"), (&other, "30", "Proton 9.0", "99")] {
            fs::create_dir_all(lib.join("steamapps")).unwrap();
            let text = format!("\"AppState\"\n{{\n\t\"appid\"\t\t\"{id}\"\n\t\"name\"\t\t\"{name}\"\n\t\"LastPlayed\"\t\t\"{at}\"\n}}\n");
            fs::write(lib.join(format!("steamapps/appmanifest_{id}.acf")), text).unwrap();
        }
        let list = format!("\"path\"\t\t\"{}\"\n\"path\"\t\t\"{}\"\n\"path\" \"/gone\"\n", dir.display(), other.display());
        fs::write(dir.join("steamapps/libraryfolders.vdf"), list).unwrap();
        let games = installed(&dir);
        assert_eq!(games, Games::from([("10".into(), ("One".into(), 5)), ("20".into(), ("Two: \u{e9}".into(), 9))]));
        assert!(installed(Path::new("/gone")).is_empty());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn finds_steam_once_wherever_it_is() {
        let home = folder("home");
        assert!(steam_folders(&home).is_empty());
        let real = home.join(".steam/debian-installation");
        fs::create_dir_all(&real).unwrap();
        std::os::unix::fs::symlink(&real, home.join(".steam/steam")).unwrap();
        assert_eq!(steam_folders(&home), [fs::canonicalize(&real).unwrap()]);
        fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn finds_running_games() {
        let dir = folder("proc");
        for (pid, line) in [("12", "reaper\0SteamLaunch\0AppId=20\0--\0game"), ("13", "bash\0AppId=99"), ("x", "SteamLaunch\0AppId=1")] {
            fs::create_dir_all(dir.join(pid)).unwrap();
            fs::write(dir.join(pid).join("cmdline"), line).unwrap();
        }
        assert_eq!(running(&dir), ["20"]);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_game_stays_after_it_is_closed() {
        let games = Games::from([("1".into(), ("One".into(), 50)), ("2".into(), ("Two".into(), 80))]);
        let (game, seen) = current(&games, &["1".into()], None, 100);
        assert_eq!(game.unwrap(), Game { appid: "1".into(), name: "One".into(), running: true });
        let (game, seen) = current(&games, &[], seen, 200);
        assert_eq!((game.unwrap().appid, seen.unwrap().at), ("1".into(), 100));
        assert_eq!(current(&games, &[], None, 200).0.unwrap().appid, "2");
        assert_eq!(current(&Games::new(), &["5".into()], None, 1), (None, None));
    }
}
