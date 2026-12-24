//! Settings window for the ASCII live wallpaper, in the style of COSMIC Settings.

mod clock_area;

use ascii_wallpaper_common::{ClockPlace, Config, NAME, find_scene, personal_scenes, scenes, state_file};
use cosmic::app::{Core, Settings, Task};
use cosmic::iced::{Alignment, Length, Size, Subscription};
use cosmic::widget::{self, icon, nav_bar, settings};
use cosmic::{Application, ApplicationExt, Element, executor};
use std::{fs, path::PathBuf, time::Duration};
use tokio::process::Command;

/// Height of the preview picture when it is 1920 wide.
const PREVIEW_HEIGHT: f64 = 1080.0;
const UNIT: &str = "cosmic-ext-ascii-wallpaper.service";

/// The wallpaper program: next to this one, or wherever the system finds it.
fn wallpaper() -> PathBuf {
    let beside = std::env::current_exe().ok().map(|p| p.with_file_name(NAME)).filter(|p| p.is_file());
    beside.unwrap_or_else(|| NAME.into())
}

fn main() -> cosmic::iced::Result {
    let settings = Settings::default().size(Size::new(960.0, 820.0)).size_limits(cosmic::iced::Limits::NONE.min_width(420.0).min_height(360.0));
    cosmic::app::run::<App>(settings, ())
}

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Scene,
    Panels,
    Metrics,
    Weather,
    Effects,
    Motion,
}

#[derive(Clone, Debug)]
enum Message {
    Enable(bool),
    Enabled(bool),
    GameSync(bool),
    Scene(usize),
    Style(usize),
    OpenFolder,
    Switch(&'static str, bool),
    Clock(usize),
    ClockSize(i64),
    ClockX(i64),
    ClockY(i64),
    /// Dragged: the new upper left corner on a screen 1920 wide.
    ClockMoved(f64, f64),
    Margin(i64),
    City(String),
    CitySubmit,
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
    /// There is a scene for that game.
    game_scene: bool,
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
    styles: Vec<&'static str>,
    status: Status,
    error: Option<String>,
    /// Counts edits, so only the last one in a quick series is saved and previewed.
    edit: u64,
    /// The last edit that was written, or could not be.
    saved: u64,
    /// config.toml has a mistake at the moment.
    broken_file: bool,
    /// The file was changed by something else; the preview must follow.
    outdated_preview: bool,
    preview: Option<widget::image::Handle>,
    preview_busy: bool,
}

/// File names and labels of all scenes.
fn scene_list() -> Vec<(String, String)> {
    let label = |title: String, game: Option<String>| game.map_or(title.clone(), |game| format!("{game} – {title}"));
    scenes().into_iter().map(|s| (s.id, label(s.title, s.game))).collect()
}

async fn run(program: &str, args: &[&str]) -> String {
    let out = Command::new(program).args(args).output().await;
    out.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned()).unwrap_or_default()
}

async fn status() -> Status {
    let state = fs::read(state_file()).unwrap_or_default();
    let state: serde_json::Value = serde_json::from_slice(&state).unwrap_or_default();
    let weather = &state["weather"];
    Status {
        running: run("systemctl", &["--user", "is-active", UNIT]).await == "active",
        profile: run("powerprofilesctl", &["get"]).await,
        game: state["seen"]["name"].as_str().map(str::to_owned),
        game_scene: state["seen"]["appid"].as_str().is_some_and(|id| find_scene(id).is_some()),
        weather: weather["temp"].as_f64().map(|t| format!("{}, {t:.0} °C", weather["place"]["name"].as_str().unwrap_or("?"))),
        weather_city: weather["place"]["query"].as_str().unwrap_or_default().to_owned(),
        weather_error: state["weather_error"].as_str().map(str::to_owned),
    }
}

/// Let the wallpaper program draw one still frame with the saved settings.
async fn draw_preview(edit: u64) -> Result<PathBuf, String> {
    let dir = std::env::var_os("XDG_RUNTIME_DIR").map_or_else(std::env::temp_dir, PathBuf::from);
    let file = dir.join(format!("cosmic-ext-ascii-wallpaper-preview-{}-{edit}.png", std::process::id()));
    let out = Command::new(wallpaper()).arg("--preview").arg(&file).output().await.map_err(|e| e.to_string())?;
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

    /// Take over what was changed in config.toml by hand or by another program.
    /// Otherwise the next click here would write the old values back.
    fn reload(&mut self) {
        if self.edit != self.saved {
            return; // our own change is not written yet
        }
        match Config::load() {
            Ok(new) => {
                if std::mem::take(&mut self.broken_file) {
                    self.error = None;
                }
                if new != self.config {
                    if self.city == self.config.city {
                        self.city = new.city.clone(); // nobody is typing there
                    }
                    self.config = new;
                    self.outdated_preview = true;
                }
            }
            Err(error) => (self.error, self.broken_file) = (Some(error), true),
        }
    }

    fn refresh_preview(&mut self) -> Task<Message> {
        self.preview_busy = true;
        self.outdated_preview = false;
        let edit = self.edit;
        cosmic::task::future(async move { Message::Preview(edit, draw_preview(edit).await) })
    }

    fn picture(&self) -> Element<'_, Message> {
        let space = cosmic::theme::spacing();
         match &self.preview {
            Some(handle) => widget::image(handle.clone())
                .content_fit(cosmic::iced::ContentFit::Contain)
                .border_radius([space.space_xs as f32; 4])
                .width(Length::Fill)
                .into(),
            None => widget::container(widget::text::body(if self.preview_busy { "Drawing preview…" } else { "No preview" }))
                .center_x(Length::Fill)
                .center_y(Length::Fixed(280.0))
                .into(),
        }
    }

    /// The preview with the clock ready to be dragged.
    fn clock_picture(&self) -> Element<'_, Message> {
        let mut layers = vec![self.picture()];
        if self.preview.is_some() && self.config.on.show_clock {
            let clock = self.config.clock_box(PREVIEW_HEIGHT, PREVIEW_HEIGHT);
            layers.push(widget::canvas(clock_area::ClockArea { clock }).width(Length::Fill).height(Length::Fill).into());
        }
        cosmic::iced::widget::Stack::with_children(layers).into()
    }

    fn scene_page(&self) -> Vec<Element<'_, Message>> {
        let scene = self.scenes.iter().position(|(id, _)| *id == self.config.scene);
        let sync = self.config.game_sync;
        let following = match &self.status.game {
            Some(game) if sync && self.status.game_scene => format!("Now showing: {game}"),
            Some(game) if sync => format!("No scene for {game}: showing the one below"),
            _ => "Shows the scene of the last Steam game you played".into(),
        };
        let scene_name = if sync { "Scene for other games" } else { "Scene" };
        vec![
            widget::container(self.picture()).max_width(720.0).center_x(Length::Fill).into(),
            settings::section()
                .add(settings::item::builder("Live wallpaper").description("Also starts at login").toggler(self.status.running, Message::Enable))
                .add(settings::item::builder("Follow my games").description(following).toggler(sync, Message::GameSync))
                .add(settings::item::builder(scene_name).control(widget::dropdown(&self.scene_labels, scene, Message::Scene)))
                .add(settings::item::builder("Style").control(widget::dropdown(&self.styles, Some(usize::from(self.config.pixels)), Message::Style)))
                .into(),
            settings::section()
                .title("Your own scenes")
                .add(
                    settings::item::builder("Scene folder")
                        .description("Put scene files here. An AI assistant can draw them for you, see docs/AI_PROMPT.md")
                        .control(widget::button::standard("Open").on_press(Message::OpenFolder)),
                )
                .into(),
        ]
    }

    /// A group of switches: key in the settings file, name, explanation.
    fn section(&self, title: &'static str, switches: &[(&'static str, &'static str, &'static str)]) -> Element<'_, Message> {
        let mut section = settings::section().title(title);
        for &(key, name, about) in switches {
            let item = settings::item::builder(name);
            let item = if about.is_empty() { item } else { item.description(about) };
            section = section.add(item.toggler(self.config.on.get(key), move |on| Message::Switch(key, on)));
        }
        section.into()
    }

    fn panels_page(&self) -> Vec<Element<'_, Message>> {
        let place = ClockPlace::ALL.iter().position(|p| *p == self.config.clock);
        let (x, y) = self.config.clock_box(PREVIEW_HEIGHT, PREVIEW_HEIGHT).percent(PREVIEW_HEIGHT);
        let (low, high) = Config::CLOCK_SIZES;
        vec![
            widget::container(self.clock_picture()).max_width(720.0).center_x(Length::Fill).into(),
            settings::section()
                .title("Clock size and position")
                .add(settings::item::builder("Position").description("Or drag the clock in the picture").control(widget::dropdown(&self.clocks, place, Message::Clock)))
                .add(settings::item::builder("Size").control(slider(self.config.clock_size, low..=high, 1, Message::ClockSize, "%")))
                .add(settings::item::builder("Left to right").control(slider(x.round() as i64, 0..=100, 1, Message::ClockX, "%")))
                .add(settings::item::builder("Top to bottom").control(slider(y.round() as i64, 0..=100, 1, Message::ClockY, "%")))
                .into(),
            self.section("Clock", &[("show_clock", "Clock", ""), ("show_seconds", "Seconds bar", ""), ("show_date", "Date", "")]),
            self.section("Panels", &[("show_system", "System panel", "Its rows are on the Metrics page"), ("show_weather", "Weather panel", "")]),
            settings::section()
                .title("Layout")
                .add(settings::item::builder("Space for the dock").description("Keeps the panels above it").control(pixels(self.config.bottom_margin)))
                .into(),
        ]
    }

    fn metrics_page(&self) -> Vec<Element<'_, Message>> {
        vec![
            self.section(
                "Processor",
                &[("show_cpu", "Load", ""), ("show_cores", "Every core", "One character per core"), ("show_cpu_details", "Details", "Clock speed, threads and system load")],
            ),
            self.section("Graphics card", &[("show_gpu", "Load and memory", ""), ("show_gpu_details", "Details", "Power, clock speed and fan")]),
            self.section(
                "Memory, disk and network",
                &[
                    ("show_ram", "Memory", ""),
                    ("show_swap", "Swap", ""),
                    ("show_disk", "System disk", "Space, reading and writing"),
                    ("show_network", "Network", "Download and upload"),
                ],
            ),
            self.section(
                "Other",
                &[
                    ("show_temperatures", "Temperatures", ""),
                    ("show_graphs", "Graphs", "The last 16 readings"),
                    ("show_uptime", "Uptime", ""),
                    ("show_power_profile", "Power profile", ""),
                    ("show_game", "Last game", ""),
                ],
            ),
        ]
    }

    fn effects_page(&self) -> Vec<Element<'_, Message>> {
        vec![
            self.section(
                "Outside world",
                &[
                    ("day_night", "Day and night", "Off: always day"),
                    ("weather_effects", "Weather in the scene", "Rain, snow, fog, clouds and wind of your city"),
                    ("seasons", "Seasons", "Leaves, flowers, snow on the ground, birds and fireflies"),
                ],
            ),
            self.section(
                "Look",
                &[("particles", "Particles", "Smoke, sparks, bubbles and the like"), ("glow", "Glow", "Soft light around bright things"), ("vignette", "Darker corners", "")],
            ),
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
            self.section(
                "Weather panel",
                &[("show_weather_details", "Feels like and wind", ""), ("show_sun_times", "Sunrise and sunset", ""), ("show_season", "Season", "")],
            ),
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
            self.section(
                "Motion",
                &[("animate", "Animate the scene", ""), ("animate_while_gaming", "Keep moving while a game runs", "Off leaves more power for the game")],
            ),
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
            (Page::Panels, "Clock and panels", "preferences-system-time-symbolic"),
            (Page::Metrics, "Metrics", "utilities-system-monitor-symbolic"),
            (Page::Weather, "Weather", "weather-few-clouds-symbolic"),
            (Page::Effects, "Effects", "applications-graphics-symbolic"),
            (Page::Motion, "Motion and power", "preferences-power-and-battery-symbolic"),
        ] {
            nav.insert().text(name).icon(icon::from_name(symbol)).data(page);
        }
        // `cosmic-ext-ascii-wallpaper-settings weather` opens that page.
        let page = match std::env::args().nth(1).as_deref() {
            Some("panels") => 1,
            Some("metrics") => 2,
            Some("weather") => 3,
            Some("effects") => 4,
            Some("motion") => 5,
            _ => 0,
        };
        nav.activate_position(page);
        let (config, error) = match Config::load() {
            Ok(config) => (config, None),
            Err(error) => (Config::default(), Some(error)),
        };
        let error_in_file = error.is_some();
        let scenes = scene_list();
        let mut app = App {
            core,
            nav,
            city: config.city.clone(),
            scene_labels: scenes.iter().map(|(_, label)| label.clone()).collect(),
            scenes,
            clocks: vec!["Center", "Bottom right", "Custom"],
            styles: vec!["ASCII characters", "Pixels"],
            config,
            status: Status::default(),
            error,
            edit: 0,
            saved: 0,
            broken_file: error_in_file,
            outdated_preview: false,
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
        self.reload();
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
            Message::GameSync(on) => {
                self.config.game_sync = on;
                return self.changed();
            }
            Message::Switch(key, on) => {
                self.config.on.set(key, on);
                return self.changed();
            }
            Message::OpenFolder => {
                let folder = personal_scenes();
                if let Err(e) = fs::create_dir_all(&folder) {
                    self.error = Some(format!("{}: {e}", folder.display()));
                    return Task::none();
                }
                return cosmic::task::future(async move {
                    run("xdg-open", &[&folder.to_string_lossy()]).await;
                    Message::Tick
                });
            }
            Message::Scene(i) => {
                // The list may have become shorter in the meantime.
                if let Some((id, _)) = self.scenes.get(i) {
                    self.config.scene = id.clone();
                    return self.changed();
                }
            }
            Message::Style(i) => {
                self.config.pixels = i == 1;
                return self.changed();
            }
            Message::Clock(i) => {
                if let Some(place) = ClockPlace::ALL.get(i) {
                    self.config.place_clock(*place, PREVIEW_HEIGHT);
                    return self.changed();
                }
            }
            Message::ClockSize(v) => {
                self.config.clock_size = v;
                return self.changed();
            }
            Message::ClockX(v) => {
                self.config.place_clock(ClockPlace::Custom, PREVIEW_HEIGHT);
                self.config.clock_x = v as f64;
                return self.changed();
            }
            Message::ClockY(v) => {
                self.config.place_clock(ClockPlace::Custom, PREVIEW_HEIGHT);
                self.config.clock_y = v as f64;
                return self.changed();
            }
            Message::ClockMoved(left, top) => {
                self.config.move_clock(left, top, PREVIEW_HEIGHT);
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
                self.saved = edit;
                return self.refresh_preview();
            }
            Message::Save(_) => {}
            Message::Tick => {
                // scenes that were added while the window is open
                let scenes = scene_list();
                if scenes != self.scenes {
                    self.scene_labels = scenes.iter().map(|(_, label)| label.clone()).collect();
                    self.scenes = scenes;
                }
                let status = cosmic::task::future(async { Message::Status(status().await) });
                return if self.outdated_preview { Task::batch([status, self.refresh_preview()]) } else { status };
            }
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
            Some(Page::Panels) => ("Clock and panels", self.panels_page()),
            Some(Page::Metrics) => ("Metrics", self.metrics_page()),
            Some(Page::Effects) => ("Effects", self.effects_page()),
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
        unsafe {
            std::env::set_var("HOME", &dir);
            for key in ["XDG_CONFIG_HOME", "XDG_DATA_HOME", "XDG_STATE_HOME"] {
                std::env::remove_var(key);
            }
            std::env::set_var("ASCII_WALLPAPER_SCENES", concat!(env!("CARGO_MANIFEST_DIR"), "/../scenes"));
        }
        let (mut app, _) = App::init(Core::default(), ());
        assert!(app.scenes.len() >= 13, "all scenes are offered");
        let pinned = app.scenes.iter().position(|(id, _)| id == "275850").unwrap();
        for message in [
            Message::Scene(pinned),
            Message::Clock(1),
            Message::ClockSize(120),
            Message::ClockMoved(-50.0, 300.0), // becomes custom, half the number for the same size
            Message::ClockY(70),
            Message::Style(1),
            Message::Margin(120),
            Message::City(" Vienna ".into()),
            Message::CitySubmit,
            Message::GameSync(false),
            Message::Switch("animate", false),
            Message::Switch("show_disk", true),
            Message::FpsPerformance(48),
            Message::FpsBalanced(12),
        ] {
            let _ = app.update(message);
        }
        let _ = app.update(Message::Save(app.edit - 1));
        assert!(!dir.join(".config/cosmic-ext-ascii-wallpaper/config.toml").exists(), "older edits are not saved");
        let _ = app.update(Message::Save(app.edit));
        assert_eq!(app.error, None);
        let mut expected = Config {
            city: "Vienna".into(),
            game_sync: false,
            scene: "275850".into(),
            pixels: true,
            clock: ClockPlace::Custom,
            clock_size: 60,
            clock_x: 0.0,
            clock_y: 70.0,
            bottom_margin: 120,
            fps_performance: 48,
            fps_balanced: 12,
            ..Config::default()
        };
        (expected.on.animate, expected.on.show_disk) = (false, true);
        assert_eq!(Config::load().unwrap(), expected);

        // A change made by hand while the app is open survives the next click.
        let file = ascii_wallpaper_common::config_file();
        let text = fs::read_to_string(&file).unwrap();
        fs::write(&file, text.replace("scene = \"275850\"", "scene = \"arch\"")).unwrap();
        let _ = app.update(Message::Switch("glow", false));
        let _ = app.update(Message::Save(app.edit));
        (expected.scene, expected.on.glow) = ("arch".into(), false);
        assert_eq!(Config::load().unwrap(), expected);

        // A half-written file is reported and left alone, and the message goes away with the mistake.
        let text = fs::read_to_string(&file).unwrap();
        fs::write(&file, "scene = ").unwrap();
        let _ = app.update(Message::Tick);
        assert!(app.error.is_some() && app.config == expected);
        fs::write(&file, text).unwrap();
        let _ = app.update(Message::Tick);
        assert_eq!((&app.error, &app.config), (&None, &expected));
        fs::remove_dir_all(&dir).unwrap();
    }

    /// No switch may be forgotten in the app, or stand there twice.
    #[test]
    fn every_switch_is_in_the_app() {
        let source = include_str!("main.rs");
        for key in ascii_wallpaper_common::Switches::KEYS {
            assert_eq!(source.matches(&format!("(\"{key}\", \"")).count(), 1, "{key}");
        }
    }
}
