//! Collects data away from the drawing thread.

use crate::metrics::{Metrics, Reader};
use crate::painter::Data;
use crate::steam::{self, Seen};
use crate::weather::{self, Weather};
use ascii_wallpaper_common::{Config, home, state_file};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex, mpsc};
use std::{fs, path::Path, thread, time::Duration, time::Instant};

pub enum News {
    Data(Box<Config>, Arc<Data>),
    /// `cosmic-bg` started after us, so it now covers the wallpaper.
    Covered,
}

/// Kept between runs, and read by the settings app.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    pub seen: Option<Seen>,
    pub weather: Option<Weather>,
    pub weather_error: Option<String>,
}

impl State {
    pub fn load() -> Self {
        fs::read(state_file()).ok().and_then(|text| serde_json::from_slice(&text).ok()).unwrap_or_default()
    }

    /// Whether the file should be written again. While a game runs only its time changes; once a minute is enough.
    fn differs(&self, written: &State) -> bool {
        let mut new = self.clone();
        if let (Some(seen), Some(old)) = (&mut new.seen, &written.seen)
            && (0..60).contains(&(seen.at - old.at))
        {
            seen.at = old.at;
        }
        new != *written
    }

    fn save(&self) {
        let file = state_file();
        let tmp = file.with_extension("tmp");
        let text = serde_json::to_vec(self).unwrap_or_default();
        let saved = fs::create_dir_all(file.parent().unwrap()).and_then(|()| fs::write(&tmp, text)).and_then(|()| fs::rename(&tmp, &file));
        if let Err(e) = saved {
            eprintln!("state not saved: {e}");
        }
    }
}

pub type Profile = Arc<Mutex<Option<String>>>;

/// Start all threads. `send` returns false when nobody listens any more.
pub fn start(send: impl Fn(News) -> bool + Send + 'static) {
    let profile = Profile::default();
    let (wake, woken) = mpsc::channel();
    {
        let profile = profile.clone();
        thread::spawn(move || {
            follow_power_profile(&profile, || {
                let _ = wake.send(()); // the worker passes it on
            });
            // Without a power profile service the channel must stay open.
            loop {
                thread::park();
            }
        });
    }
    let answers = Arc::new(Mutex::new(None));
    thread::spawn(move || {
        let proc = Path::new("/proc");
        let mut state = State::load();
        let mut written = state.clone();
        let (mut games, mut games_at) = (steam::Games::new(), None::<Instant>);
        let (mut next_weather, mut asking) = (Instant::now(), false);
        let mut background = steam::programs("cosmic-bg", proc);
        let (mut reader, mut version, mut old_config) = (Reader::default(), 0, Config::default());
        loop {
            // A mistake in the file must not throw away the settings in use.
            let config = Config::load().unwrap_or_else(|e| {
                eprintln!("{e}");
                old_config.clone()
            });
            old_config = config.clone();
            let found = steam::programs("cosmic-bg", proc);
            if found != background {
                background = found;
                if !background.is_empty() && !send(News::Covered) {
                    return;
                }
            }
            if games_at.is_none_or(|at| at.elapsed() > Duration::from_secs(60)) {
                games = steam::steam_folders(&home()).iter().flat_map(|dir| steam::installed(dir)).collect();
                games_at = Some(Instant::now());
            }
            let (game, seen) = steam::current(&games, &steam::running(proc), state.seen.take(), chrono::Utc::now().timestamp());
            state.seen = seen;

            // The weather service is asked on its own thread: it may take seconds.
            let answer: Option<(String, Result<Weather, String>)> = answers.lock().unwrap().take();
            if let Some((city, answer)) = answer {
                asking = false;
                let wait = if answer.is_ok() { 900 } else { 120 };
                next_weather = Instant::now() + Duration::from_secs(if city == config.city { wait } else { 0 });
                match answer {
                    _ if city != config.city => {} // the city was changed meanwhile
                    Ok(w) => (state.weather, state.weather_error) = (Some(w), None),
                    Err(e) => state.weather_error = Some(e), // keep the last reading
                }
            }
            if state.weather.as_ref().is_some_and(|w| w.place.query != config.city) {
                (state.weather, next_weather) = (None, Instant::now());
            }
            if config.city.is_empty() {
                state.weather_error = None;
            } else if !asking && Instant::now() >= next_weather {
                asking = true;
                let (answers, city, place) = (answers.clone(), config.city.clone(), state.weather.as_ref().map(|w| w.place.clone()));
                thread::spawn(move || {
                    let answer = weather::fetch(&city, place);
                    *answers.lock().unwrap() = Some((city, answer));
                });
            }
            if state.differs(&written) {
                state.save();
                written = state.clone();
            }

            let metrics: Option<Metrics> = (config.on.show_system || config.on.lock_screen && config.on.lock_system).then(|| reader.read(&config.on));
            let profile = profile.lock().unwrap().clone();
            let (saving, running) = (profile.as_deref() == Some("power-saver"), game.as_ref().is_some_and(|g| g.running));
            version += 1;
            let data = Data { version, game, metrics, weather: state.weather.clone(), profile, season: None };
            if !send(News::Data(Box::new(config), Arc::new(data))) {
                return;
            }
            let pause = Duration::from_secs(if saving { 10 } else if running { 5 } else { 2 });
            let _ = woken.recv_timeout(pause); // sooner when the power profile changes
        }
    });
}

/// Keep `profile` equal to the profile chosen in the desktop settings.
fn follow_power_profile(profile: &Profile, changed: impl Fn()) {
    let Ok(bus) = zbus::blocking::Connection::system() else { return };
    for name in ["org.freedesktop.UPower.PowerProfiles", "net.hadess.PowerProfiles"] {
        let Ok(proxy) = zbus::blocking::Proxy::new(&bus, name, format!("/{}", name.replace('.', "/")), name) else { continue };
        let Ok(now) = proxy.get_property::<String>("ActiveProfile") else { continue };
        *profile.lock().unwrap() = Some(now);
        changed();
        for change in proxy.receive_property_changed::<String>("ActiveProfile") {
            if let Ok(new) = change.get() {
                *profile.lock().unwrap() = Some(new);
                changed();
            }
        }
        return;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_running_game_is_written_once_a_minute() {
        let state = |appid: &str, at| State { seen: Some(Seen { appid: appid.into(), name: String::new(), at }), ..State::default() };
        let written = state("1", 1000);
        assert!(!state("1", 1000).differs(&written) && !state("1", 1059).differs(&written));
        assert!(state("1", 1060).differs(&written) && state("2", 1005).differs(&written));
        assert!(State { weather_error: Some("x".into()), ..state("1", 1005) }.differs(&written) && written.differs(&State::default()));
    }
}
