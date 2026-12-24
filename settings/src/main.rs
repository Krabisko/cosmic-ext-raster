//! Settings window for the ASCII live wallpaper, in the style of COSMIC Settings.

mod config;

use config::{Config, home};
use cosmic::app::{Core, Settings, Task};
use cosmic::iced::{Alignment, Length, Size, Subscription};
use cosmic::widget::{self, icon, nav_bar, settings};
use cosmic::{Application, ApplicationExt, Element, executor};
use std::{fs, path::PathBuf, time::Duration};
use tokio::process::Command;

const UNIT: &str = "cosmic-ext-ascii-wallpaper.service";

/// The wallpaper project this program was built from.
fn project() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_owned()
}

fn main() -> cosmic::iced::Result {
    let settings = Settings::default().size(Size::new(960.0, 820.0)).size_limits(cosmic::iced::Limits::NONE.min_width(420.0).min_height(360.0));
    cosmic::app::run::<App>(settings, ())
}

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Scene,
    Weather,
    Motion,
}

#[derive(Clone, Debug)]
enum Message {
    Enable(bool),
    Enabled(bool),
    Scene(usize),
    Clock(usize),
    Margin(i64),
    City(String),
    CitySubmit,
    Animate(bool),
    Gaming(bool),
    FpsPerformance(i64),
    FpsBalanced(i64),
    Save(u64),
    Tick,
    Status(Status),
    Preview(u64, Result<PathBuf, String>),
}

/// What the running wallpaper reports.
#[derive(Clone, Debug, Default)]
struct Status {
    running: bool,
    profile: String,
    game: Option<String>,
    weather: Option<String>,
    weather_city: String,
    weather_error: Option<String>,
}

struct App {
    core: Core,
    nav: nav_bar::Model,
    config: Config,
    city: String,
    scenes: Vec<(String, String)>, // file name, label
    scene_labels: Vec<String>,
    clocks: Vec<&'static str>,
    status: Status,
    error: Option<String>,
    /// Counts edits, so only the last one in a quick series is saved and previewed.
    edit: u64,
    preview: Option<widget::image::Handle>,
    preview_busy: bool,
}

/// Scenes from the wallpaper's scenes/ folder, with the game each one is for.
fn scenes() -> Vec<(String, String)> {
    let mut list: Vec<_> = fs::read_dir(project().join("scenes"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let id = entry.path().file_stem()?.to_str()?.to_owned();
            let text = fs::read_to_string(entry.path()).ok()?;
            let field = |key: &str| text.lines().take_while(|l| !l.starts_with("---")).find_map(|l| l.strip_prefix(key).map(str::to_owned));
            let title = field("title: ").unwrap_or_else(|| id.clone());
            Some((id, field("game: ").map_or(title.clone(), |game| format!("{game} – {title}"))))
        })
        .collect();
    list.sort_by_key(|(id, label)| (id != "default", label.to_lowercase()));
    list.insert(0, ("auto".into(), "Follow the last game played".into()));
    list
}

async fn run(program: &str, args: &[&str]) -> String {
    let out = Command::new(program).args(args).output().await;
    out.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned()).unwrap_or_default()
}

async fn status() -> Status {
    let state = fs::read(home().join(".local/state/cosmic-ext-ascii-wallpaper/state.json")).unwrap_or_default();
    let state: serde_json::Value = serde_json::from_slice(&state).unwrap_or_default();
    let weather = &state["weather"];
    Status {
        running: run("systemctl", &["--user", "is-active", UNIT]).await == "active",
        profile: run("powerprofilesctl", &["get"]).await,
        game: state["seen"]["name"].as_str().map(str::to_owned),
        weather: weather["temp"].as_f64().map(|t| format!("{}, {t:.0} °C", weather["place"]["name"].as_str().unwrap_or("?"))),
        weather_city: weather["place"]["query"].as_str().unwrap_or_default().to_owned(),
        weather_error: state["weather_error"].as_str().map(str::to_owned),
    }
}

/// Let the wallpaper program draw one still frame with the saved settings.
async fn draw_preview(scene: String, edit: u64) -> Result<PathBuf, String> {
    let dir = std::env::var_os("XDG_RUNTIME_DIR").map_or_else(std::env::temp_dir, PathBuf::from);
    let file = dir.join(format!("cosmic-ext-ascii-wallpaper-preview-{}-{edit}.png", std::process::id()));
    let mut command = Command::new("python");
    command.arg(project().join("wallpaper.py")).arg("--preview").arg(&file);
    if scene != "auto" {
        command.args(["--appid", &scene]);
    }
    let out = command.output().await.map_err(|e| e.to_string())?;
    if out.status.success() { Ok(file) } else { Err("The preview could not be drawn.".into()) }
}

impl App {
    /// Save shortly after the last change; the wallpaper picks the file up by itself.
    fn changed(&mut self) -> Task<Message> {
        self.edit += 1;
        let edit = self.edit;
        cosmic::task::future(async move {
            tokio::time::sleep(Duration::from_millis(350)).await;
            Message::Save(edit)
        })
    }

    fn refresh_preview(&mut self) -> Task<Message> {
        self.preview_busy = true;
        let (scene, edit) = (self.config.scene.clone(), self.edit);
        cosmic::task::future(async move { Message::Preview(edit, draw_preview(scene, edit).await) })
    }

    fn scene_page(&self) -> Vec<Element<'_, Message>> {
        let space = cosmic::theme::spacing();
        let picture: Element<_> = match &self.preview {
            Some(handle) => widget::image(handle.clone())
                .content_fit(cosmic::iced::ContentFit::Contain)
                .border_radius([space.space_xs as f32; 4])
                .width(Length::Fill)
                .into(),
            None => widget::container(widget::text::body(if self.preview_busy { "Drawing preview…" } else { "No preview" }))
                .center_x(Length::Fill)
                .center_y(Length::Fixed(280.0))
                .into(),
        };
        let scene = self.scenes.iter().position(|(id, _)| *id == self.config.scene);
        let following = match &self.status.game {
            Some(game) if self.config.scene == "auto" => format!("Now showing: {game}"),
            _ => "Each game has its own scene".into(),
        };
        vec![
            widget::container(picture).max_width(720.0).center_x(Length::Fill).into(),
            settings::section()
                .add(settings::item::builder("Live wallpaper").description("Also starts at login").toggler(self.status.running, Message::Enable))
                .add(settings::item::builder("Scene").description(following).control(widget::dropdown(&self.scene_labels, scene, Message::Scene)))
                .into(),
            settings::section()
                .title("Layout")
                .add(settings::item::builder("Clock position").control(widget::dropdown(&self.clocks, Some(usize::from(self.config.clock_in_corner)), Message::Clock)))
                .add(settings::item::builder("Space for the dock").description("Keeps the panels above it").control(pixels(self.config.bottom_margin)))
                .into(),
        ]
    }

    fn weather_page(&self) -> Vec<Element<'_, Message>> {
        let same_city = self.status.weather_city == self.config.city;
        let report = if self.config.city.is_empty() {
            "No city set: the scene shows calm weather".to_owned()
        } else if let Some(error) = &self.status.weather_error {
            error.clone()
        } else {
            self.status.weather.clone().filter(|_| same_city).unwrap_or_else(|| "Looking up…".into())
        };
        vec![
            settings::section()
                .title("Location")
                .add(
                    settings::item::builder("City").description("Sent to open-meteo.com for the forecast").control(
                        widget::text_input("For example Vienna", &self.city)
                            .on_input(Message::City)
                            .on_submit(|_| Message::CitySubmit)
                            .width(Length::Fixed(240.0)),
                    ),
                )
                .add(settings::item("Current weather", widget::text::body(report)))
                .into(),
            widget::text::caption("Rain, snow, fog, clouds, wind, sunrise and sunset in the scene follow this city. Press Enter to look it up.").into(),
        ]
    }

    fn motion_page(&self) -> Vec<Element<'_, Message>> {
        let c = &self.config;
        let profile = match self.status.profile.as_str() {
            "" => "Unknown",
            "power-saver" => "Power saver – motion paused",
            "balanced" => "Balanced",
            _ => "Performance",
        };
        vec![
            settings::section()
                .title("Motion")
                .add(settings::item::builder("Animate the scene").toggler(c.animate, Message::Animate))
                .add(settings::item::builder("Keep moving while a game runs").description("Off leaves more power for the game").toggler(c.animate_while_gaming, Message::Gaming))
                .into(),
            settings::section()
                .title("Power profile")
                .add(settings::item("Current profile", widget::text::body(profile)))
                .add(settings::item::builder("Performance").description("Frames per second").control(speed(c.fps_performance, Message::FpsPerformance)))
                .add(settings::item::builder("Balanced").description("Frames per second").control(speed(c.fps_balanced, Message::FpsBalanced)))
                .add(settings::item("Power saver", widget::text::body("Still picture")))
                .into(),
        ]
    }
}

fn speed<'a>(value: i64, message: fn(i64) -> Message) -> Element<'a, Message> {
    slider(value, 5..=60, 1, message, "")
}

fn pixels<'a>(value: i64) -> Element<'a, Message> {
    slider(value, 0..=240, 4, Message::Margin, " px")
}

fn slider<'a>(value: i64, range: std::ops::RangeInclusive<i64>, step: i32, message: fn(i64) -> Message, unit: &str) -> Element<'a, Message> {
    let (low, high) = (*range.start() as i32, *range.end() as i32);
    widget::row::with_capacity(2)
        .push(widget::slider(low..=high, value as i32, move |v| message(v.into())).step(step).width(Length::Fixed(220.0)))
        .push(widget::text::body(format!("{value}{unit}")).width(Length::Fixed(52.0)))
        .spacing(cosmic::theme::spacing().space_xs)
        .align_y(Alignment::Center)
        .into()
}

impl Application for App {
    type Executor = executor::Default;
    type Flags = ();
    type Message = Message;
    const APP_ID: &'static str = "com.krabisko.CosmicExtAsciiWallpaper";

    fn core(&self) -> &Core {
        &self.core
    }

    fn core_mut(&mut self) -> &mut Core {
        &mut self.core
    }

    fn init(core: Core, (): ()) -> (Self, Task<Message>) {
        let mut nav = nav_bar::Model::default();
        for (page, name, symbol) in [
            (Page::Scene, "Scene", "preferences-desktop-wallpaper-symbolic"),
            (Page::Weather, "Weather", "weather-few-clouds-symbolic"),
            (Page::Motion, "Motion and power", "preferences-power-and-battery-symbolic"),
        ] {
            nav.insert().text(name).icon(icon::from_name(symbol)).data(page);
        }
        // `cosmic-ext-ascii-wallpaper-settings weather` opens that page.
        let page = match std::env::args().nth(1).as_deref() {
            Some("weather") => 1,
            Some("motion") => 2,
            _ => 0,
        };
        nav.activate_position(page);
        let (config, error) = match Config::load() {
            Ok(config) => (config, None),
            Err(error) => (Config::default(), Some(error)),
        };
        let scenes = scenes();
        let mut app = App {
            core,
            nav,
            city: config.city.clone(),
            scene_labels: scenes.iter().map(|(_, label)| label.clone()).collect(),
            scenes,
            clocks: vec!["Center", "Bottom right"],
            config,
            status: Status::default(),
            error,
            edit: 0,
            preview: None,
            preview_busy: false,
        };
        let title = match app.core.main_window_id() {
            Some(window) => app.set_window_title("ASCII Wallpaper".into(), window),
            None => Task::none(),
        };
        let preview = app.refresh_preview();
        (app, Task::batch([title, preview, cosmic::task::future(async { Message::Status(status().await) })]))
    }

    fn header_start(&self) -> Vec<Element<'_, Message>> {
        vec![widget::text::heading("ASCII Wallpaper").into()]
    }

    fn nav_model(&self) -> Option<&nav_bar::Model> {
        Some(&self.nav)
    }

    fn on_nav_select(&mut self, id: nav_bar::Id) -> Task<Message> {
        self.nav.activate(id);
        Task::none()
    }

    fn subscription(&self) -> Subscription<Message> {
        cosmic::iced::time::every(Duration::from_secs(2)).map(|_| Message::Tick)
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Enable(on) => {
                self.status.running = on;
                let action = if on { "enable" } else { "disable" };
                return cosmic::task::future(async move {
                    run("systemctl", &["--user", action, "--now", UNIT]).await;
                    Message::Enabled(run("systemctl", &["--user", "is-active", UNIT]).await == "active")
                });
            }
            Message::Enabled(running) => self.status.running = running,
            Message::Scene(i) => {
                self.config.scene = self.scenes[i].0.clone();
                return self.changed();
            }
            Message::Clock(i) => {
                self.config.clock_in_corner = i == 1;
                return self.changed();
            }
            Message::Margin(v) => {
                self.config.bottom_margin = v;
                return self.changed();
            }
            Message::City(text) => self.city = text,
            Message::CitySubmit => {
                self.config.city = self.city.trim().to_owned();
                self.status.weather_error = None;
                return self.changed();
            }
            Message::Animate(on) => {
                self.config.animate = on;
                return self.changed();
            }
            Message::Gaming(on) => {
                self.config.animate_while_gaming = on;
                return self.changed();
            }
            Message::FpsPerformance(v) => {
                self.config.fps_performance = v;
                return self.changed();
            }
            Message::FpsBalanced(v) => {
                self.config.fps_balanced = v;
                return self.changed();
            }
            Message::Save(edit) if edit == self.edit => {
                self.error = self.config.save().err();
                return self.refresh_preview();
            }
            Message::Save(_) => {}
            Message::Tick => return cosmic::task::future(async { Message::Status(status().await) }),
            Message::Status(status) => self.status = status,
            Message::Preview(edit, result) => {
                if let Ok(file) = &result {
                    if edit == self.edit {
                        self.preview = fs::read(file).ok().map(widget::image::Handle::from_bytes);
                    }
                    let _ = fs::remove_file(file);
                }
                if edit == self.edit {
                    self.preview_busy = false;
                }
            }
        }
        Task::none()
    }

    fn view(&self) -> Element<'_, Message> {
        let space = cosmic::theme::spacing();
        let (title, mut parts) = match self.nav.active_data::<Page>() {
            Some(Page::Weather) => ("Weather", self.weather_page()),
            Some(Page::Motion) => ("Motion and power", self.motion_page()),
            _ => ("Scene", self.scene_page()),
        };
        parts.insert(0, widget::text::title3(title).into());
        if let Some(error) = &self.error {
            parts.insert(1, widget::text::body(error).into());
        }
        let page = settings::view_column(parts).max_width(800.0).padding([0, space.space_m, space.space_l, space.space_m]);
        widget::scrollable(widget::container(page).center_x(Length::Fill)).height(Length::Fill).into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Use the controls like a person would and look at the file the wallpaper reads.
    #[test]
    fn controls_end_up_in_the_file() {
        let dir = std::env::temp_dir().join(format!("cosmic-ext-ascii-wallpaper-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        // SAFETY: the only test in this program that touches the environment.
        unsafe { std::env::set_var("HOME", &dir) };
        let (mut app, _) = App::init(Core::default(), ());
        assert!(app.scenes.len() > 13, "all scenes are offered");
        let pinned = app.scenes.iter().position(|(id, _)| id == "275850").unwrap();
        for message in [
            Message::Scene(pinned),
            Message::Clock(1),
            Message::Margin(120),
            Message::City(" Vienna ".into()),
            Message::CitySubmit,
            Message::Animate(false),
            Message::Gaming(true),
            Message::FpsPerformance(48),
            Message::FpsBalanced(12),
        ] {
            let _ = app.update(message);
        }
        let _ = app.update(Message::Save(app.edit - 1));
        assert!(!dir.join(".config/cosmic-ext-ascii-wallpaper/config.toml").exists(), "older edits are not saved");
        let _ = app.update(Message::Save(app.edit));
        assert_eq!(app.error, None);
        let expected = Config {
            city: "Vienna".into(),
            scene: "275850".into(),
            clock_in_corner: true,
            bottom_margin: 120,
            animate: false,
            animate_while_gaming: true,
            fps_performance: 48,
            fps_balanced: 12,
        };
        assert_eq!(Config::load().unwrap(), expected);
        fs::remove_dir_all(&dir).unwrap();
    }
}
