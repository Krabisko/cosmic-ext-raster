//! Settings window for the Raster live wallpaper, in the style of COSMIC Settings.

mod drag;

use raster_common::{CLOCK_CHANGES, CLOCK_STYLES, PANEL_STYLES, ClockPlace, Config, NAME, PANEL_WIDTH, TH, WEATHER_LINES, find_scene, personal_scenes, scenes, state_file};
use cosmic::app::{Core, Settings, Task};
use cosmic::iced::{Alignment, Length, Size, Subscription};
use cosmic::widget::{self, icon, nav_bar, settings};
use cosmic::{Application, ApplicationExt, Element, executor};
use drag::{Item, Place};
use std::{fs, path::PathBuf, time::Duration};
use tokio::process::Command;

/// Height of the preview picture when it is 1920 wide.
const PREVIEW_HEIGHT: f64 = 1080.0;
const UNIT: &str = "cosmic-ext-raster.service";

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
    MilkyWay,
    Motion,
    Create,
}

#[derive(Clone, Debug)]
enum Message {
    Enable(bool),
    Enabled(bool),
    GameSync(bool),
    CreatorPage(bool),
    Guide,
    Scene(usize),
    Style(usize),
    Color(usize),
    /// Open or close the list of all wallpapers.
    Manage,
    Hide(String, bool),
    /// Asks once more, then moves the files to the trash.
    Delete(String),
    Deleted(Result<(), String>),
    OpenFolder,
    Switch(&'static str, bool),
    Clock(usize),
    ClockStyle(usize),
    ClockChange(usize),
    PanelStyle(usize),
    ClockSize(i64),
    ClockX(i64),
    ClockY(i64),
    /// Dragged: the new upper left corner on a screen 1920 wide.
    Moved(Item, f64, f64),
    /// Places of the panels, in percent.
    SystemX(i64),
    SystemY(i64),
    WeatherX(i64),
    WeatherY(i64),
    Margin(i64),
    City(String),
    CitySubmit,
    FpsPerformance(i64),
    CursorStrength(i64),
    ArmsStrength(i64),
    FlareEvery(i64),
    StarsStrength(i64),
    DeepStrength(i64),
    ShootEvery(i64),
    FpsBalanced(i64),
    Save(u64),
    Tick,
    Status(Status),
    /// The picture and the height of the system panel in it.
    Preview(u64, Result<(PathBuf, f64), String>),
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
    scenes: Vec<Entry>,
    /// Those that are not hidden, and their labels.
    choices: Vec<String>,
    scene_labels: Vec<String>,
    managing: bool,
    /// Waits for the second click.
    deleting: Option<String>,
    clocks: Vec<&'static str>,
    clock_styles: Vec<&'static str>,
    clock_changes: Vec<&'static str>,
    panel_styles: Vec<&'static str>,
    styles: Vec<&'static str>,
    colors: Vec<&'static str>,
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
    system_height: f64,
}

struct Entry {
    /// File name without `.txt`.
    id: String,
    label: String,
    /// Lies in the person's own folder, so it can be deleted.
    own: bool,
}

/// Colours for the COSMIC look: name, and what stands in the settings file.
const COLORS: [(&str, &str); 8] = [
    ("Desktop accent", "theme"),
    ("Violet", "#5000ff"),
    ("Orange", "#ff5000"),
    ("COSMIC cyan", "#63d0df"),
    ("Blue", "#3584ff"),
    ("Green", "#3ddc84"),
    ("Pink", "#ff4fa3"),
    ("Gold", "#ffb800"),
];

/// Move a scene from the person's own folder to the trash, with its pixel version.
async fn trash(id: String) -> Result<(), String> {
    let folder = personal_scenes();
    let name = format!("{id}.txt");
    for file in [folder.join("pixels").join(&name), folder.join(&name)].into_iter().filter(|f| f.is_file()) {
        let out = Command::new("gio").arg("trash").arg("--").arg(&file).output().await.map_err(|e| format!("gio: {e}"))?;
        if !out.status.success() {
            return Err(format!("Not deleted: {}", String::from_utf8_lossy(&out.stderr).trim()));
        }
    }
    Ok(())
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
async fn draw_preview(edit: u64) -> Result<(PathBuf, f64), String> {
    let dir = std::env::var_os("XDG_RUNTIME_DIR").map_or_else(std::env::temp_dir, PathBuf::from);
    let file = dir.join(format!("cosmic-ext-raster-preview-{}-{edit}.png", std::process::id()));
    let out = Command::new(wallpaper()).arg("--preview").arg(&file).output().await.map_err(|e| e.to_string())?;
    let height = String::from_utf8_lossy(&out.stdout).trim().strip_prefix("system panel height: ").and_then(|h| h.parse().ok());
    if out.status.success() { Ok((file, height.unwrap_or(0.0))) } else { Err("The preview could not be drawn.".into()) }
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

    /// Look for scenes again, also those added while the window is open.
    fn list_scenes(&mut self) {
        let own = personal_scenes();
        let label = |title: String, game: Option<String>| game.map_or(title.clone(), |game| format!("{game} – {title}"));
        self.scenes = scenes().into_iter().map(|s| Entry { own: s.path.starts_with(&own), label: label(s.title, s.game), id: s.id }).collect();
        // The scene in use stays, or the list would show nothing as chosen.
        let shown = self.scenes.iter().filter(|s| s.id == self.config.scene || !self.config.hidden.contains(&s.id));
        (self.choices, self.scene_labels) = shown.map(|s| (s.id.clone(), s.label.clone())).unzip();
    }

    /// Every wallpaper with a switch, and a button to delete the person's own.
    fn manage_section(&self) -> Element<'_, Message> {
        let button = widget::button::standard(if self.managing { "Done" } else { "Manage" }).on_press(Message::Manage);
        let mut section = settings::section()
            .title("Wallpapers in the list")
            .add(settings::item::builder("Hide or delete").description("Those that came with the program can only be hidden").control(button));
        for scene in self.scenes.iter().filter(|_| self.managing) {
            let mut row = widget::row::with_capacity(2).spacing(cosmic::theme::spacing().space_s).align_y(Alignment::Center);
            if scene.own {
                let sure = self.deleting.as_ref() == Some(&scene.id);
                let button = if sure { widget::button::destructive("Move to trash?") } else { widget::button::standard("Delete") };
                row = row.push(button.on_press(Message::Delete(scene.id.clone())));
            }
            let id = scene.id.clone();
            let row = row.push(widget::toggler(!self.config.hidden.contains(&scene.id)).on_toggle(move |on| Message::Hide(id.clone(), !on)));
            let in_use = if scene.id == self.config.scene { "In use" } else { "" };
            let item = settings::item::builder(scene.label.as_str());
            section = section.add(if in_use.is_empty() { item } else { item.description(in_use) }.control(row));
        }
        section.into()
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
                    self.creator_entry();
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

    /// The preview with clock and panels ready to be dragged.
    fn drag_picture(&self) -> Element<'_, Message> {
        let mut layers = vec![self.picture()];
        if self.preview.is_some() {
            let (config, mut places) = (&self.config, vec![]);
            let panel = |item, at, height| {
                let (left, top) = config.panel_corner(at, height, PREVIEW_HEIGHT, PREVIEW_HEIGHT);
                Place { item, left, top, width: PANEL_WIDTH, height }
            };
            if config.on.show_system && self.system_height > 0.0 {
                places.push(panel(Item::System, config.system_at, self.system_height));
            }
            if config.on.show_weather {
                places.push(panel(Item::Weather, config.weather_at, WEATHER_LINES as f64 * TH));
            }
            if config.on.show_clock {
                let c = config.clock_box(PREVIEW_HEIGHT, PREVIEW_HEIGHT);
                places.push(Place { item: Item::Clock, left: c.left, top: c.top, width: c.width, height: c.height });
            }
            layers.push(widget::canvas(drag::DragArea { places }).width(Length::Fill).height(Length::Fill).into());
        }
        cosmic::iced::widget::Stack::with_children(layers).into()
    }

    fn scene_page(&self) -> Vec<Element<'_, Message>> {
        let scene = self.choices.iter().position(|id| *id == self.config.scene);
        let color = COLORS.iter().position(|(_, value)| self.config.cosmic_color.eq_ignore_ascii_case(value));
        let mut main = settings::section()
            .add(settings::item::builder("Live wallpaper").description("Also starts at login").toggler(self.status.running, Message::Enable));
        // nothing to choose while there is only the one that came with the program
        if self.choices.len() > 1 {
            let name = if self.config.game_sync { "Scene for other games" } else { "Scene" };
            main = main.add(settings::item::builder(name).control(widget::dropdown(&self.scene_labels, scene, Message::Scene)));
        }
        main = main.add(settings::item::builder("Style").control(widget::dropdown(&self.styles, Some(usize::from(self.config.pixels)), Message::Style)));
        vec![
            widget::container(self.picture()).max_width(720.0).center_x(Length::Fill).into(),
            main.into(),
            self.section("Look", &[("cosmic_look", "COSMIC look", "Panels like COSMIC windows, and the scene in one colour")]),
            settings::section()
                .add(settings::item::builder("Colour of the COSMIC look").description("Any other: cosmic_color in config.toml").control(widget::dropdown(&self.colors, color, Message::Color)))
                .into(),
            self.section(
                "Lock screen",
                &[
                    ("lock_screen", "Show the scene there too", "Moving, and without our clock: the lock screen has its own. Needs a recent COSMIC"),
                    ("lock_system", "System panel there", "Its rows are on the Metrics page"),
                    ("lock_weather", "Weather panel there", ""),
                ],
            ),
            settings::section()
                .add(settings::item::builder("Create your own").description("Adds a page for your own scenes and events").toggler(self.config.creator_page, Message::CreatorPage))
                .into(),
        ]
    }

    fn create_page(&self) -> Vec<Element<'_, Message>> {
        let sync = self.config.game_sync;
        let following = match &self.status.game {
            Some(game) if sync && self.status.game_scene => format!("Now showing: {game}"),
            Some(game) if sync => format!("No scene for {game}: showing the chosen one"),
            _ => "A scene named after a Steam app id is shown after you play that game".into(),
        };
        vec![
            settings::section()
                .title("Your own scenes")
                .add(
                    settings::item::builder("Guide")
                        .description("Scenes, rare events and new settings, step by step")
                        .control(widget::button::standard("Read").on_press(Message::Guide)),
                )
                .add(
                    settings::item::builder("Scene folder")
                        .description("Put scene files here; they appear on the Scene page")
                        .control(widget::button::standard("Open").on_press(Message::OpenFolder)),
                )
                .add(settings::item::builder("Follow my games").description(following).toggler(sync, Message::GameSync))
                .into(),
            self.manage_section(),
        ]
    }

    /// The left bar has the page for creators only while it is wanted.
    fn creator_entry(&mut self) {
        let shown = self.nav.iter().find(|&id| matches!(self.nav.data::<Page>(id), Some(Page::Create)));
        match (self.config.creator_page, shown) {
            (true, None) => drop(self.nav.insert().text("Create").icon(icon::from_name("document-edit-symbolic")).data(Page::Create).id()),
            (false, Some(id)) => self.nav.remove(id),
            _ => {}
        }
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
        let place_of = |title: &'static str, at: (f64, f64), x: fn(i64) -> Message, y: fn(i64) -> Message| {
            settings::section()
                .title(title)
                .add(settings::item::builder("Left to right").description("Or drag the panel in the picture").control(slider(at.0.round() as i64, 0..=100, 1, x, "%")))
                .add(settings::item::builder("Top to bottom").control(slider(at.1.round() as i64, 0..=100, 1, y, "%")))
        };
        let chosen = |list: &[(&str, &str)], name: &str| list.iter().position(|c| c.0 == name);
        vec![
            widget::container(self.drag_picture()).max_width(720.0).center_x(Length::Fill).into(),
            settings::section()
                .title("Clock size and position")
                .add(settings::item::builder("Position").description("Or drag the clock in the picture").control(widget::dropdown(&self.clocks, place, Message::Clock)))
                .add(settings::item::builder("Size").control(slider(self.config.clock_size, low..=high, 1, Message::ClockSize, "%")))
                .add(settings::item::builder("Left to right").control(slider(x.round() as i64, 0..=100, 1, Message::ClockX, "%")))
                .add(settings::item::builder("Top to bottom").control(slider(y.round() as i64, 0..=100, 1, Message::ClockY, "%")))
                .into(),
            self.section("Clock", &[("show_clock", "Clock", ""), ("show_seconds", "Seconds bar", ""), ("show_date", "Date", "")]),
            self.section("Panels on the desktop", &[("show_system", "System panel", "Its rows are on the Metrics page"), ("show_weather", "Weather panel", "")]),
            settings::section()
                .title("Looks")
                .add(settings::item::builder("Clock style").control(widget::dropdown(&self.clock_styles, chosen(CLOCK_STYLES, &self.config.clock_style), Message::ClockStyle)))
                .add(settings::item::builder("When the time changes").description("Only while the wallpaper moves").control(widget::dropdown(&self.clock_changes, chosen(CLOCK_CHANGES, &self.config.clock_change), Message::ClockChange)))
                .add(settings::item::builder("Panel style").control(widget::dropdown(&self.panel_styles, chosen(PANEL_STYLES, &self.config.panel_style), Message::PanelStyle)))
                .into(),
            place_of("System panel position", self.config.system_at, Message::SystemX, Message::SystemY).into(),
            place_of("Weather panel position", self.config.weather_at, Message::WeatherX, Message::WeatherY).into(),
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

    /// A switch and, while it is on, the slider that belongs to it.
    fn tuned<'a>(&self, section: settings::Section<'a, Message>, (key, title, text): (&'static str, &'static str, &'static str), name: &'static str, control: Element<'a, Message>) -> settings::Section<'a, Message> {
        let on = self.config.on.get(key);
        let section = section.add(settings::item::builder(title).description(text).toggler(on, move |on| Message::Switch(key, on)));
        if on { section.add(settings::item::builder(name).control(control)) } else { section }
    }

    fn milky_way_page(&self) -> Vec<Element<'_, Message>> {
        let c = &self.config;
        let percent = |value, message| slider(value, 10..=100, 5, message, " %");

        let mut cursor = settings::section().title("Cursor");
        cursor = self.tuned(cursor, ("animate_cursor", "Light under the cursor", "Stars and dust brighten softly"), "Light strength", percent(c.cursor_strength, Message::CursorStrength));
        cursor = self.tuned(cursor, ("animate_stars", "Scatter the stars", "They snap back like magnets"), "Push strength", percent(c.stars_strength, Message::StarsStrength));
        if c.on.animate_stars {
            let (key, title, text) = ("animate_stars_recoil", "Recoil", "Stars bounce as they snap back");
            cursor = cursor.add(settings::item::builder(title).description(text).toggler(c.on.get(key), move |on| Message::Switch(key, on)));
        }

        if c.on.animate_cursor {
            let (key, title, text) = ("animate_cursor_reveal", "Reveal hidden stars", "The light finds faint stars");
            cursor = cursor.add(settings::item::builder(title).description(text).toggler(c.on.get(key), move |on| Message::Switch(key, on)));
        }

        let mut galaxy = settings::section().title("Galaxy");
        galaxy = self.tuned(galaxy, ("animate_arms", "Light along the arms", "A faint swell drifts outwards"), "Swell strength", percent(c.arms_strength, Message::ArmsStrength));
        galaxy = self.tuned(galaxy, ("animate_flares", "Star flares", "Now and then a star flares up"), "Seconds between flares", slider(c.flare_every, 10..=300, 5, Message::FlareEvery, " s"));

        let (key, title, text) = ("animate_variables", "Variable stars", "A few slowly brighten and dim");
        galaxy = galaxy.add(settings::item::builder(title).description(text).toggler(c.on.get(key), move |on| Message::Switch(key, on)));
        galaxy = galaxy.add(settings::item::builder("Seconds between shooting stars").control(slider(c.shoot_every, 10..=900, 10, Message::ShootEvery, " s")));

        let events = self.section("Rare events", &[("animate_comet", "Comet", "Every few hours, for 20 minutes"), ("animate_supernova", "Supernova", "About once a day, fading over half an hour"), ("animate_lens", "Gravitational lens", "A passing mass bends the light")]);

        let mut behind = vec![("deep_detail", "Fine detail", "Distant galaxies, star clusters, dust lanes, truer star colours"), ("deep_web", "Cosmic web", "Faint threads far away"), ("deep_nebula", "Nebulae", "Faint coloured clouds"), ("deep_dust", "Cosmic dust", "Specks and dark lanes")];
        behind.push(("deep_second", "Second colour", "Nebulae and some dust in your theme's accent colour, with the COSMIC look"));
        behind.push(("deep_apart", "Keep still under the cursor", "The cursor acts on the galaxy only"));
        let background = self.section("Background", &behind);

        let mut page = vec![cursor.into(), galaxy.into(), events, background];
        if c.on.deep_web || c.on.deep_nebula || c.on.deep_dust {
            page.push(settings::section().add(settings::item::builder("Background strength").control(percent(c.deep_strength, Message::DeepStrength))).into());
        }
        page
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
    const APP_ID: &'static str = "com.krabisko.CosmicExtRaster";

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
            (Page::MilkyWay, "Milky Way", "starred-symbolic"),
            (Page::Motion, "Motion and power", "preferences-power-and-battery-symbolic"),
        ] {
            nav.insert().text(name).icon(icon::from_name(symbol)).data(page);
        }
        // `cosmic-ext-raster-settings weather` opens that page.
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
        let mut app = App {
            core,
            nav,
            city: config.city.clone(),
            scenes: vec![],
            choices: vec![],
            scene_labels: vec![],
            managing: false,
            deleting: None,
            clocks: vec!["Center", "Bottom right", "Custom"],
            clock_styles: CLOCK_STYLES.iter().map(|c| c.1).collect(),
            clock_changes: CLOCK_CHANGES.iter().map(|c| c.1).collect(),
            panel_styles: PANEL_STYLES.iter().map(|c| c.1).collect(),
            styles: vec!["ASCII characters", "Pixels"],
            colors: COLORS.map(|c| c.0).to_vec(),
            config,
            status: Status::default(),
            error,
            edit: 0,
            saved: 0,
            broken_file: error_in_file,
            outdated_preview: false,
            preview: None,
            preview_busy: false,
            system_height: 0.0,
        };
        app.list_scenes();
        app.creator_entry();
        let title = match app.core.main_window_id() {
            Some(window) => app.set_window_title("Raster".into(), window),
            None => Task::none(),
        };
        let preview = app.refresh_preview();
        (app, Task::batch([title, preview, cosmic::task::future(async { Message::Status(status().await) })]))
    }

    fn header_start(&self) -> Vec<Element<'_, Message>> {
        vec![widget::text::heading("Raster").into()]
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
            Message::CreatorPage(on) => {
                self.config.creator_page = on;
                self.creator_entry();
                return self.changed();
            }
            Message::Guide => {
                return cosmic::task::future(async move {
                    run("xdg-open", &["https://github.com/Krabisko/cosmic-ext-raster/blob/main/docs/CREATE.md"]).await;
                    Message::Tick
                });
            }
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
                if let Some(id) = self.choices.get(i) {
                    self.config.scene = id.clone();
                    return self.changed();
                }
            }
            Message::Style(i) => {
                self.config.pixels = i == 1;
                return self.changed();
            }
            Message::Color(i) => {
                if let Some((_, value)) = COLORS.get(i) {
                    self.config.cosmic_color = (*value).into();
                    return self.changed();
                }
            }
            Message::Manage => (self.managing, self.deleting) = (!self.managing, None),
            Message::Hide(id, hide) => {
                self.config.hidden.retain(|h| *h != id);
                if hide {
                    self.config.hidden.push(id);
                }
                self.list_scenes();
                return self.changed();
            }
            Message::Delete(id) => {
                if self.deleting.as_ref() != Some(&id) {
                    self.deleting = Some(id);
                    return Task::none();
                }
                self.deleting = None;
                return cosmic::task::future(async move { Message::Deleted(trash(id).await) });
            }
            Message::Deleted(result) => {
                self.error = result.err();
                self.list_scenes();
                if !self.scenes.iter().any(|s| s.id == self.config.scene) && !self.config.scene.contains('/') {
                    self.config.scene = "milkyway".into();
                    self.list_scenes();
                    return self.changed();
                }
            }
            Message::Clock(i) => {
                if let Some(place) = ClockPlace::ALL.get(i) {
                    self.config.place_clock(*place, PREVIEW_HEIGHT);
                    return self.changed();
                }
            }
            Message::ClockStyle(i) | Message::ClockChange(i) | Message::PanelStyle(i) => {
                let (value, list) = match message {
                    Message::ClockStyle(_) => (&mut self.config.clock_style, CLOCK_STYLES),
                    Message::ClockChange(_) => (&mut self.config.clock_change, CLOCK_CHANGES),
                    _ => (&mut self.config.panel_style, PANEL_STYLES),
                };
                if let Some(choice) = list.get(i) {
                    *value = choice.0.into();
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
            Message::Moved(item, left, top) => {
                match item {
                    Item::Clock => self.config.move_clock(left, top, PREVIEW_HEIGHT),
                    Item::System => self.config.system_at = self.config.panel_percent((left, top), self.system_height, PREVIEW_HEIGHT),
                    Item::Weather => self.config.weather_at = self.config.panel_percent((left, top), WEATHER_LINES as f64 * TH, PREVIEW_HEIGHT),
                }
                return self.changed();
            }
            Message::SystemX(v) => {
                self.config.system_at.0 = v as f64;
                return self.changed();
            }
            Message::SystemY(v) => {
                self.config.system_at.1 = v as f64;
                return self.changed();
            }
            Message::WeatherX(v) => {
                self.config.weather_at.0 = v as f64;
                return self.changed();
            }
            Message::WeatherY(v) => {
                self.config.weather_at.1 = v as f64;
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
            Message::CursorStrength(v) => {
                self.config.cursor_strength = v;
                return self.changed();
            }
            Message::ArmsStrength(v) => {
                self.config.arms_strength = v;
                return self.changed();
            }
            Message::ShootEvery(v) => {
                self.config.shoot_every = v;
                return self.changed();
            }
            Message::DeepStrength(v) => {
                self.config.deep_strength = v;
                return self.changed();
            }
            Message::StarsStrength(v) => {
                self.config.stars_strength = v;
                return self.changed();
            }
            Message::FlareEvery(v) => {
                self.config.flare_every = v;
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
                self.list_scenes();
                let status = cosmic::task::future(async { Message::Status(status().await) });
                return if self.outdated_preview { Task::batch([status, self.refresh_preview()]) } else { status };
            }
            Message::Status(status) => self.status = status,
            Message::Preview(edit, result) => {
                if let Ok((file, system_height)) = &result {
                    if edit == self.edit {
                        self.system_height = *system_height;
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
            Some(Page::MilkyWay) => ("Milky Way", self.milky_way_page()),
            Some(Page::Motion) => ("Motion and power", self.motion_page()),
            Some(Page::Create) => ("Create", self.create_page()),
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
        let dir = std::env::temp_dir().join(format!("cosmic-ext-raster-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        // SAFETY: the only test in this program that touches the environment.
        unsafe {
            std::env::set_var("HOME", &dir);
            for key in ["XDG_CONFIG_HOME", "XDG_DATA_HOME", "XDG_STATE_HOME"] {
                std::env::remove_var(key);
            }
            std::env::set_var("RASTER_SCENES", dir.join("scenes"));
        }
        fs::create_dir_all(dir.join("scenes")).unwrap();
        for (id, head) in [("milkyway", ""), ("275850", "game: A game\n"), ("arch", ""), ("pop", "")] {
            fs::write(dir.join(format!("scenes/{id}.txt")), format!("title: {id}\n{head}--- layer\n#\n")).unwrap();
        }
        let (mut app, _) = App::init(Core::default(), ());
        assert_eq!(app.scenes.len(), 4, "all scenes are offered");
        let pinned = app.choices.iter().position(|id| id == "275850").unwrap();
        for message in [
            Message::Scene(pinned),
            Message::Clock(1),
            Message::ClockSize(120),
            Message::Moved(Item::Weather, 24.0, 24.0),
            Message::SystemX(40),
            Message::Moved(Item::Clock, -50.0, 300.0), // becomes custom, half the number for the same size
            Message::ClockY(70),
            Message::Style(1),
            Message::ClockStyle(5),
            Message::ClockChange(2),
            Message::PanelStyle(3),
            Message::Color(1),
            Message::Hide("arch".into(), true),
            Message::Hide("pop".into(), true),
            Message::Hide("pop".into(), false),
            Message::Margin(120),
            Message::City(" Vienna ".into()),
            Message::CitySubmit,
            Message::GameSync(false),
            Message::CreatorPage(true),
            Message::Switch("animate", false),
            Message::Switch("show_disk", true),
            Message::FpsPerformance(48),
            Message::FpsBalanced(12),
        ] {
            let _ = app.update(message);
        }
        assert!(!app.choices.contains(&"arch".into()) && app.choices.contains(&"pop".into()) && app.scenes.iter().any(|s| s.id == "arch"));
        let _ = app.update(Message::Save(app.edit - 1));
        assert!(!dir.join(".config/cosmic-ext-raster/config.toml").exists(), "older edits are not saved");
        let _ = app.update(Message::Save(app.edit));
        assert_eq!(app.error, None);
        let mut expected = Config {
            city: "Vienna".into(),
            game_sync: false,
            creator_page: true,
            scene: "275850".into(),
            pixels: true,
            clock_style: "neon".into(),
            clock_change: "debris".into(),
            panel_style: "glass".into(),
            cosmic_color: "#5000ff".into(),
            hidden: vec!["arch".into()],
            clock: ClockPlace::Custom,
            clock_size: 60,
            clock_x: 0.0,
            clock_y: 70.0,
            system_at: (40.0, 100.0),
            weather_at: (0.0, 0.0),
            bottom_margin: 120,
            fps_performance: 48,
            fps_balanced: 12,
            ..Config::default()
        };
        (expected.on.animate, expected.on.show_disk) = (false, true);
        assert_eq!(Config::load().unwrap(), expected);

        // A change made by hand while the app is open survives the next click.
        let file = raster_common::config_file();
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

        // Deleting needs two clicks. When the scene in use is gone, the usual one takes its place.
        let own = personal_scenes();
        fs::create_dir_all(&own).unwrap();
        fs::write(own.join("mine.txt"), "title: Mine\n").unwrap();
        app.list_scenes();
        let mine = app.choices.iter().position(|id| id == "mine").unwrap();
        let _ = app.update(Message::Scene(mine));
        let _ = app.update(Message::Save(app.edit));
        assert_eq!(app.scenes.iter().filter(|s| s.own).map(|s| s.id.as_str()).collect::<Vec<_>>(), ["mine"]);
        let _ = app.update(Message::Delete("mine".into()));
        assert_eq!(app.deleting.as_deref(), Some("mine"));
        let _ = app.update(Message::Delete("mine".into()));
        assert_eq!(app.deleting, None);
        fs::remove_file(own.join("mine.txt")).unwrap();
        let _ = app.update(Message::Deleted(Ok(())));
        assert_eq!(app.config.scene, "milkyway");
        fs::remove_dir_all(&dir).unwrap();
    }

    /// No switch may be forgotten in the app, or stand there twice.
    #[test]
    fn every_switch_is_in_the_app() {
        let source = include_str!("main.rs");
        for key in raster_common::Switches::KEYS {
            assert_eq!(source.matches(&format!("(\"{key}\", \"")).count(), 1, "{key}");
        }
    }
}
