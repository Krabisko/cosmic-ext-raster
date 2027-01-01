//! Clock, system and weather panels as a see-through picture, redrawn only when their text changes.

use crate::canvas::{mix, scale};
use crate::metrics::{HISTORY, short};
use crate::painter::{Data, Desktop, Grid};
use crate::scene::Rgb;
use crate::times::{Phase, Season};
use crate::weather::{Icon, Weather, describe};
use crate::world::tone;
use crate::clockface::{self, Piece};
use raster_common::{Config, PANEL_WIDTH as WIDE, SCREEN, TH, TW, WEATHER_LINES};
use cairo::{Antialias, Context, FontOptions, FontSlant, FontWeight, Format, HintMetrics, ImageSurface, LinearGradient};
use chrono::{DateTime, Local, Timelike};

/// Panel width in characters.
const PANEL: usize = (WIDE / TW) as usize;
const WARM: Rgb = [255.0, 215.0, 130.0];

fn picture(icon: Icon, night: bool) -> [&'static str; 5] {
    match icon {
        Icon::Clear if night => ["    _..     ", "  .' .`   *", "  :  :     ", "  `. `._,' ", "    `--'  *"],
        Icon::Clear => ["   \\ | /   ", "    .-.    ", " --(   )-- ", "    `-'    ", "   / | \\   "],
        Icon::Partly => ["  \\ | /    ", "   .-..--. ", " -(  (    )", "   `(______)", "           "],
        Icon::Cloud => ["           ", "    .--.   ", " .-(    )-.", "(__________)", "           "],
        Icon::Fog => ["           ", " ~ ~ ~ ~ ~ ", "~ ~ ~ ~ ~ ~", " ~ ~ ~ ~ ~ ", "           "],
        Icon::Rain => ["    .--.   ", " .-(    )-.", "(__________)", "  / / / /  ", " / / / /   "],
        Icon::Snow => ["    .--.   ", " .-(    )-.", "(__________)", "  *  *  *  ", "    *  *   "],
        Icon::Storm => ["    .--.   ", " .-(    )-.", "(__________)", "  / /_ / / ", " /  / / /  "],
    }
}

/// The same as pixels; `pixel_color` knows the letters.
fn pixel_picture(icon: Icon, night: bool) -> [&'static str; 9] {
    match icon {
        Icon::Clear if night => ["   mmm    ", "  mm    s ", " mm       ", " mm       ", " mm       ", " mmm   m  ", "  mmmmmm  ", "   mmmm   ", "        s "],
        Icon::Clear => ["    y     ", " y     y  ", "   yyy    ", "  yyyyy   ", "y yyyyy y ", "  yyyyy   ", "   yyy    ", " y     y  ", "    y     "],
        Icon::Partly => ["  y  y    ", "   yyy    ", " yyyyy w  ", "  yyywwww ", " yyywwwwww", "  wwwwwwww", " wwwwwwwww", " ggggggggg", "          "],
        Icon::Cloud => ["          ", "    www   ", "   wwwww  ", " wwwwwwww ", "wwwwwwwwww", "wwwwwwwwww", "gggggggggg", " gggggggg ", "          "],
        Icon::Fog => ["          ", " gggggggg ", "          ", "ggggggg gg", "          ", "gg ggggggg", "          ", " gggggggg ", "          "],
        Icon::Rain => ["    ggg   ", "  gggggg  ", " gggggggg ", "gggggggggg", "          ", " b  b  b  ", " b  b  b  ", "  b  b  b ", "  b  b  b "],
        Icon::Snow => ["    www   ", "  wwwwww  ", " wwwwwwww ", "gggggggggg", "          ", " s   s   s", "   s   s  ", " s   s   s", "   s   s  "],
        Icon::Storm => ["    ggg   ", "  gggggg  ", " gggggggg ", "gggggggggg", "    yy    ", " b yy   b ", "  yyyy    ", " b yy  b  ", "   y      "],
    }
}

fn pixel_color(ch: u8) -> Rgb {
    match ch {
        b'y' => [255.0, 214.0, 96.0],
        b'm' => [232.0, 232.0, 208.0],
        b'w' => [226.0, 234.0, 246.0],
        b'g' => [146.0, 160.0, 186.0],
        b'b' => [110.0, 170.0, 255.0],
        _ => [250.0, 252.0, 255.0],
    }
}

fn rounded(cr: &Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    cr.new_sub_path();
    for (cx, cy, a) in [(x + w - r, y + r, -90.0f64), (x + w - r, y + h - r, 0.0), (x + r, y + h - r, 90.0), (x + r, y + r, 180.0)] {
        cr.arc(cx, cy, r, a.to_radians(), (a + 90.0).to_radians());
    }
    cr.close_path();
}

/// Add one lit cell of the clock to the path.
fn cell(cr: &Context, style: &str, x: f64, y: f64, w: f64, h: f64) {
    match style {
        "dots" | "led" => {
            cr.new_sub_path();
            cr.arc(x + w / 2.0, y + h / 2.0, 0.45 * w.min(h), 0.0, std::f64::consts::TAU);
        }
        "tiles" => rounded(cr, x + 0.06 * w, y + 0.06 * h, 0.88 * w, 0.88 * h, 0.22 * w.min(h)),
        // neighbours touch, so that they read as bars
        "segments" => cr.rectangle(x - 0.02 * w, y - 0.02 * h, 1.04 * w, 1.04 * h),
        "outline" => cr.rectangle(x + 0.1 * w, y + 0.1 * h, 0.8 * w, 0.8 * h),
        "stripes" => {
            for k in 0..3 {
                cr.rectangle(x, y + f64::from(k) * h / 3.0, w, h / 5.0);
            }
        }
        _ => cr.rectangle(x, y, w, h),
    }
}

/// Tubes of light from each piece to its neighbours.
fn neon(cr: &Context, glyphs: &[(f64, char, Vec<Piece>)], top: f64, bw: f64, bh: f64) -> Result<(), cairo::Error> {
    let near = |a: &Piece, x: f64, y: f64| (a.x - x).abs() < 0.3 && (a.y - y).abs() < 0.3;
    cr.save()?;
    cr.set_line_cap(cairo::LineCap::Round);
    for (x, _, pieces) in glyphs {
        let at = |p: &Piece| (x + (p.x + 0.5) * bw, top + (p.y + 0.5) * bh);
        for (i, a) in pieces.iter().enumerate().filter(|(_, p)| p.size > 0.02) {
            let (ax, ay) = at(a);
            cr.move_to(ax, ay);
            cr.line_to(ax, ay);
            for b in pieces[i + 1..].iter().filter(|p| p.size > 0.02) {
                let (dx, dy) = ((a.x - b.x).abs(), (a.y - b.y).abs());
                // a slant only where no corner leads there already
                if dx < 1.1 && dy < 1.1 && (dx < 0.3 || dy < 0.3 || !pieces.iter().any(|c| near(c, a.x, b.y) || near(c, b.x, a.y))) {
                    let (bx, by) = at(b);
                    cr.move_to(ax, ay);
                    cr.line_to(bx, by);
                }
            }
        }
    }
    cr.set_line_width(0.5 * bw);
    cr.stroke_preserve()?;
    cr.set_source_rgba(1.0, 1.0, 1.0, 0.9);
    cr.set_line_width(0.14 * bw);
    cr.stroke()?;
    cr.restore()
}

/// Select a monospace font so that every character is exactly `advance` pixels wide.
pub fn set_font(cr: &Context, name: &str, advance: f64) -> Result<(), cairo::Error> {
    let mut options = FontOptions::new()?;
    options.set_hint_metrics(HintMetrics::Off);
    options.set_antialias(Antialias::Gray);
    cr.set_font_options(&options);
    for name in [name, "monospace"] {
        cr.select_font_face(name, FontSlant::Normal, FontWeight::Bold);
        cr.set_font_size(100.0);
        // A missing font is replaced by one that may not be monospace.
        let (wide, slim) = (cr.text_extents("MMMMMMMMMM")?.x_advance(), cr.text_extents("iiiiiiiiii")?.x_advance());
        cr.set_font_size(1000.0 * advance / wide);
        if (wide - slim).abs() < 1.0 {
            break;
        }
    }
    Ok(())
}

/// What the panels are drawn from.
pub struct Facts<'a> {
    pub config: &'a Config,
    pub data: &'a Data,
    pub now: DateTime<Local>,
    pub phase: Phase,
    pub season: Season,
    pub sun: (f64, f64),
    pub weather: Option<&'a Weather>,
    /// The scene's own colour for clock and frames.
    pub accent: Option<Rgb>,
    /// For the COSMIC look.
    pub desktop: Option<Desktop>,
    /// False while the picture stands still: no seconds then.
    pub moving: bool,
}

pub struct Overlay {
    /// Premultiplied BGRA, `stride` bytes per line.
    pub pixels: Vec<u8>,
    pub stride: usize,
    /// Light the clock throws on the scene.
    pub light: Vec<[f32; 4]>,
    pub system_height: f64,
}

/// A line in the system panel.
enum Row {
    Meter { name: &'static str, load: Option<f64>, text: String, past: Vec<f64> },
    /// Label and value, with the colour of the value.
    Text(&'static str, String, Rgb),
    Cores(Vec<f64>),
    Gap,
}

struct Pen<'a> {
    cr: &'a Context,
    size: Grid,
    color: Rgb,
    accent: Rgb,
    height: f64,
    /// Pixels per unit.
    k: f64,
    light: Vec<[f32; 4]>,
    pixels: bool,
    /// The panel style.
    frame: &'a str,
    /// Background of the panels in the COSMIC look.
    base: Option<Rgb>,
}

type Drawn = Result<(), cairo::Error>;

impl Overlay {
    pub fn draw(size: Grid, facts: &Facts) -> Result<Self, cairo::Error> {
        let mut surface = ImageSurface::create(Format::ARgb32, size.width as i32, size.height as i32)?;
        let k = size.width as f64 / SCREEN;
        let (light, system_height) = {
            let cr = Context::new(&surface)?;
            cr.scale(k, k);
            set_font(&cr, &facts.config.font, TW)?;
            let tone = tone(facts.phase);
            let color = if facts.desktop.is_some() { [255.0; 3] } else { facts.accent.map_or(tone.text, |a| mix([255.0; 3], a, 0.12)) };
            let mut pen = Pen {
                cr: &cr,
                size,
                color,
                accent: facts.desktop.map(|d| readable(d.accent)).or(facts.accent).unwrap_or(tone.accent),
                height: size.height as f64 / k,
                k,
                light: vec![[0.0; 4]; size.rows * size.cols],
                pixels: facts.config.pixels,
                frame: &facts.config.panel_style,
                base: facts.desktop.map(|d| d.base),
            };
            let on = &facts.config.on;
            let corner = |at, height| facts.config.panel_corner(at, height, pen.height, size.logical_height.into());
            let list = if on.show_system { rows(facts) } else { vec![] };
            let lines = system_lines(&list);
            let system_height = lines as f64 * TH;
            if lines > 0 {
                let (x, y) = corner(facts.config.system_at, system_height);
                pen.system(x, y, lines, &list)?;
            }
            if on.show_weather {
                let (x, y) = corner(facts.config.weather_at, WEATHER_LINES as f64 * TH);
                pen.weather(x, y, facts)?;
            }
            if on.show_clock {
                pen.clock(facts)?;
            }
            (pen.light, system_height)
        };
        surface.flush();
        let stride = surface.stride() as usize;
        let pixels = surface.data().map(|d| d.to_vec()).unwrap_or_else(|_| vec![0; stride * size.height as usize]);
        Ok(Self { pixels, stride, light, system_height })
    }
}

/// The rows of the system panel that are switched on and known.
fn rows(facts: &Facts) -> Vec<Row> {
    let (on, data) = (&facts.config.on, facts.data);
    let Some(m) = &data.metrics else { return vec![] };
    let past = |v: &Vec<f64>| if on.show_graphs { v.clone() } else { vec![] };
    let temp = |t: Option<f64>| t.filter(|_| on.show_temperatures).map_or(String::new(), |t| format!("{t:.0}°C"));
    let meter = |name, load: f64, t: Option<f64>, size: String, p: &Vec<f64>| Row::Meter {
        name,
        load: Some(load),
        text: format!("{load:3.0}% {:>5} {size:>8}", temp(t)),
        past: past(p),
    };
    let quiet = [205.0, 215.0, 235.0];
    let list = |parts: Vec<Option<String>>| parts.into_iter().flatten().collect::<Vec<_>>().join("   ");
    let mut out = Vec::new();
    if on.show_cpu {
        out.push(meter("CPU", m.cpu, m.cpu_temp, String::new(), &m.cpu_past));
    }
    if on.show_cores && !m.cores.is_empty() {
        out.push(Row::Cores(m.cores.clone()));
    }
    if on.show_cpu_details {
        let text = list(vec![
            m.cpu_mhz.map(|v| format!("{:.1} GHz", v / 1000.0)),
            Some(format!("{} threads", m.cores.len())),
            m.waiting.map(|v| format!("load {v:.2}")),
        ]);
        out.push(Row::Text("", text, quiet));
    }
    if on.show_gpu {
        match &m.gpu {
            Some(g) => out.push(meter("GPU", g.load, g.temp, amount(&g.memory), &m.gpu_past)),
            None => out.push(Row::Meter { name: "GPU", load: None, text: String::new(), past: vec![] }),
        }
        if let Some(g) = m.gpu.as_ref().filter(|_| on.show_gpu_details) {
            let text = list(vec![
                g.watts.map(|v| format!("{v:.0} W")),
                g.mhz.map(|v| format!("{:.1} GHz", v / 1000.0)),
                g.fan.map(|v| format!("fan {v:.0}%")),
                Some(format!("memory {:.0}%", g.memory.percent())),
            ]);
            out.push(Row::Text("", text, quiet));
        }
    }
    if on.show_ram {
        out.push(meter("RAM", m.ram.percent(), m.ram_temp, amount(&m.ram), &m.ram_past));
    }
    if on.show_swap && m.swap.total > 0.0 {
        out.push(meter("SWP", m.swap.percent(), None, amount(&m.swap), &vec![]));
    }
    if let Some(d) = m.disk.as_ref().filter(|_| on.show_disk) {
        out.push(meter("DSK", d.percent(), None, amount(d), &vec![]));
        out.push(Row::Text("disk", format!("read {:>5}/s   write {:>5}/s", short(m.disk_read), short(m.disk_write)), quiet));
    }
    if on.show_network {
        out.push(Row::Text("network", format!("down {:>5}/s   up {:>5}/s", short(m.net_down), short(m.net_up)), quiet));
    }
    if on.show_uptime {
        let minutes = m.uptime as u64 / 60;
        let days = if minutes >= 1440 { format!("{}d ", minutes / 1440) } else { String::new() };
        out.push(Row::Text("uptime", format!("{days}{}h {:02}m", minutes / 60 % 24, minutes % 60), quiet));
    }
    let mut last = Vec::new();
    if let Some(profile) = data.profile.as_deref().filter(|_| on.show_power_profile) {
        let tone = match profile {
            "performance" => [255.0, 150.0, 110.0],
            "power-saver" => [130.0, 230.0, 150.0],
            _ => [0.0; 3], // the accent
        };
        last.push(Row::Text("power profile", if profile == "power-saver" { "power-saver  (motion paused)".into() } else { profile.into() }, tone));
    }
    if let Some(game) = data.game.as_ref().filter(|g| on.show_game && !g.name.is_empty()) {
        let name = if game.name.chars().count() <= 48 { game.name.clone() } else { game.name.chars().take(45).chain("...".chars()).collect() };
        last.push(Row::Text(if game.running { "now playing" } else { "last played" }, name, WARM));
    }
    if !last.is_empty() && !out.is_empty() {
        out.push(Row::Gap);
    }
    out.extend(last);
    out
}

/// Height of a row in lines. A meter needs one; the last group is spaced wider.
fn step(list: &[Row], i: usize) -> f64 {
    let gap = list.iter().position(|r| matches!(r, Row::Gap)).unwrap_or(list.len());
    if i == gap { 0.7 } else if i > gap { 1.4 } else { 1.0 }
}

/// Lines of the whole system panel.
fn system_lines(list: &[Row]) -> usize {
    let used: f64 = (0..list.len()).map(|i| step(list, i)).sum();
    if list.is_empty() { 0 } else { ((1.3 + used + 0.9).ceil() as usize).max(4) }
}

fn amount(m: &crate::metrics::Memory) -> String {
    if m.total >= 1000.0 {
        format!("{:.1}/{:.1}T", m.used / 1024.0, m.total / 1024.0)
    } else if m.used >= 100.0 {
        format!("{:.0}/{:.0}G", m.used, m.total)
    } else {
        format!("{:.1}/{:.0}G", m.used, m.total)
    }
}

/// A dark colour such as #5000ff made light enough for text on a dark panel.
fn readable(rgb: Rgb) -> Rgb {
    let bright = 0.3 * rgb[0] + 0.6 * rgb[1] + 0.1 * rgb[2];
    mix(rgb, [255.0; 3], ((115.0 - bright) / (255.0 - bright)).max(0.0))
}

/// Green to red.
fn heat(f: f64) -> Rgb {
    let f = f as f32;
    [90.0 + 165.0 * (f * 1.6).min(1.0), 235.0 - 150.0 * (f - 0.45).max(0.0) * 1.8, 140.0 - 60.0 * f]
}

impl Pen<'_> {
    /// Colour of a load from 0 to 1. COSMIC draws bars in the accent colour.
    fn heat(&self, f: f64) -> Rgb {
        if self.base.is_some() { self.accent } else { heat(f) }
    }

    fn source(&self, rgb: Rgb, alpha: f64) {
        let v = rgb.map(|v| f64::from(v.min(255.0)) / 255.0);
        self.cr.set_source_rgba(v[0], v[1], v[2], alpha);
    }

    fn text(&self, x: f64, y: f64, text: &str, rgb: Rgb, alpha: f64) -> Drawn {
        self.source(rgb, alpha);
        self.cr.move_to(x, y + TH * 0.76);
        self.cr.show_text(text)
    }

    /// Characters used as shapes, not to be read: drawn as blocks in the pixel style.
    fn shapes(&self, x: f64, y: f64, text: &str, rgb: Rgb, alpha: f64) -> Drawn {
        if !self.pixels {
            return self.text(x, y, text, rgb, alpha);
        }
        self.source(rgb, alpha);
        for (i, ch) in text.bytes().enumerate() {
            let (left, top, w, h) = match ch {
                b'#' => (0.0, 3.0, 7.0, 11.0),
                b'=' => (0.0, 5.0, 8.0, 7.0),
                b'>' => (0.0, 3.0, 5.0, 11.0),
                b'-' => (0.0, 8.0, 8.0, 2.0),
                b'.' => (0.0, 7.0, 7.0, 4.0),
                b'[' | b']' => (3.0, 3.0, 2.0, 11.0),
                _ => continue,
            };
            self.cr.rectangle(x + i as f64 * TW + left, y + top, w, h);
        }
        self.cr.fill()
    }

    /// One reading from 0 to 8, as a character from `ramp` or as a bar.
    fn level(&self, x: f64, y: f64, level: usize, ramp: &str, rgb: Rgb, alpha: f64) -> Drawn {
        if !self.pixels {
            return self.text(x, y, &ramp[level..][..1], rgb, alpha);
        }
        let h = 2.0 + level as f64 * 1.5;
        self.source(rgb, alpha);
        self.cr.rectangle(x, y + 15.0 - h, TW - 1.0, h);
        self.cr.fill()
    }

    /// A panel like a small COSMIC window: header with the title in the middle, frame in the accent colour.
    fn window(&self, x: f64, y: f64, h: f64, title: &str, base: Rgb) -> Drawn {
        let cr = self.cr;
        let middle = x + (WIDE - title.len() as f64 * TW) / 2.0;
        // Corners in steps, as pixels and characters have them.
        let shape = |left: f64, top: f64, w: f64, h: f64| {
            for inset in [0.0, 4.0, 8.0] {
                cr.rectangle(left + inset, top + 8.0 - inset, w - 2.0 * inset, h - 16.0 + 2.0 * inset);
            }
            cr.fill()
        };
        cr.save()?;
        cr.set_operator(cairo::Operator::Source); // a see-through inside, without the frame below it
        if self.pixels {
            self.source(self.accent, 1.0);
            shape(x, y - 5.0, WIDE, h)?;
            self.source(base, 0.92);
            shape(x + 3.0, y - 2.0, WIDE - 6.0, h - 6.0)?;
        } else {
            self.source(base, 0.92);
            shape(x, y + 4.0, WIDE, h - 8.0)?;
        }
        cr.restore()?;
        self.text(middle, y, title, self.color, 1.0)?;
        if self.pixels {
            // minimize, maximize, close
            self.source(self.color, 0.9);
            let (left, top) = (x + WIDE - 72.0, y + 4.0);
            cr.rectangle(left, top + 4.0, 10.0, 2.0);
            for (a, b, w, h) in [(0.0, 0.0, 10.0, 2.0), (0.0, 8.0, 10.0, 2.0), (0.0, 2.0, 2.0, 6.0), (8.0, 2.0, 2.0, 6.0)] {
                cr.rectangle(left + 22.0 + a, top + b, w, h);
            }
            for i in 0..5 {
                let i = f64::from(i) * 2.0;
                cr.rectangle(left + 44.0 + i, top + i, 2.0, 2.0);
                if i != 4.0 {
                    cr.rectangle(left + 52.0 - i, top + i, 2.0, 2.0);
                }
            }
            return cr.fill();
        }
        let name = " ".repeat(title.len() + 2);
        self.text(x, y, &format!(".{name:-^0$}.", PANEL - 2), self.accent, 1.0)?;
        cr.save()?;
        cr.set_operator(cairo::Operator::Source);
        self.source(base, 0.92);
        cr.rectangle(x + WIDE - 10.0 * TW, y + 4.0, 7.0 * TW, TH - 4.0);
        cr.fill()?;
        cr.restore()?;
        self.text(x + WIDE - 9.0 * TW, y, "_ o x", self.color, 0.9)?;
        let rows = (h / TH).round() as usize;
        for r in 1..rows - 1 {
            self.text(x, y + r as f64 * TH, "|", self.accent, 1.0)?;
            self.text(x + WIDE - TW, y + r as f64 * TH, "|", self.accent, 1.0)?;
        }
        self.text(x, y + h - TH, &format!("'{}'", "-".repeat(PANEL - 2)), self.accent, 1.0)
    }

    /// The other panel styles; the rows inside stay where they are.
    fn framed(&self, x: f64, y: f64, h: f64, title: &str) -> Drawn {
        let (cr, base) = (self.cr, self.base.unwrap_or([10.0, 14.0, 28.0]));
        let r = if self.frame == "double" || self.frame == "brackets" { 1.0 } else { 14.0 };
        let (top, high) = (y + 6.0, h - 10.0);
        cr.new_path();
        rounded(cr, x, top, WIDE, high, r);
        self.source(base, match self.frame { "minimal" => 0.35, "glass" => 0.45, "card" => 0.96, _ => 0.7 });
        cr.fill()?;
        cr.save()?;
        match self.frame {
            "card" => {
                self.source(self.accent, 1.0);
                cr.rectangle(x + 14.0, top, WIDE - 28.0, 3.0);
                cr.fill()?;
            }
            "glass" => {
                let sheen = LinearGradient::new(0.0, top, 0.0, top + high);
                sheen.add_color_stop_rgba(0.0, 1.0, 1.0, 1.0, 0.16);
                sheen.add_color_stop_rgba(0.5, 1.0, 1.0, 1.0, 0.03);
                sheen.add_color_stop_rgba(1.0, 1.0, 1.0, 1.0, 0.07);
                rounded(cr, x, top, WIDE, high, r);
                cr.set_source(&sheen)?;
                cr.fill_preserve()?;
                cr.set_source_rgba(1.0, 1.0, 1.0, 0.3);
                cr.set_line_width(1.0);
                cr.stroke()?;
            }
            "double" => {
                self.source(self.accent, 0.9);
                cr.set_line_width(1.5);
                for inset in [1.0, 5.0] {
                    cr.rectangle(x + inset, top + inset, WIDE - 2.0 * inset, high - 2.0 * inset);
                }
                cr.stroke()?;
            }
            "brackets" => {
                self.source(self.accent, 1.0);
                cr.set_line_width(3.0);
                for (cx, cy, dx, dy) in [(x, top, 1.0, 1.0), (x + WIDE, top, -1.0, 1.0), (x, top + high, 1.0, -1.0), (x + WIDE, top + high, -1.0, -1.0)] {
                    cr.move_to(cx + dx * 22.0, cy);
                    cr.line_to(cx, cy);
                    cr.line_to(cx, cy + dy * 18.0);
                }
                cr.stroke()?;
            }
            _ => {}
        }
        cr.restore()?;
        if self.frame == "double" || self.frame == "card" {
            // the title breaks the lines instead of being crossed by them
            self.source(base, 1.0);
            cr.rectangle(x + 4.0 * TW, y + 3.0, (title.len() + 2) as f64 * TW, TH - 2.0);
            cr.fill()?;
        }
        self.text(x + 5.0 * TW, y + 3.0, title, self.accent, 1.0)
    }

    fn panel(&self, x: f64, y: f64, lines: usize, title: &str) -> Drawn {
        let (cr, h) = (self.cr, lines as f64 * TH);
        if self.frame != "classic" {
            return self.framed(x, y, h, title);
        }
        if let Some(base) = self.base {
            return self.window(x, y, h, title, base);
        }
        cr.new_path();
        let corners = [(x + WIDE - 10.0, y + 14.0, -90.0), (x + WIDE - 10.0, y + h - 12.0, 0.0), (x + 10.0, y + h - 12.0, 90.0), (x + 10.0, y + 14.0, 180.0f64)];
        for (cx, cy, a) in corners {
            cr.arc(cx, cy, 8.0, a.to_radians(), (a + 90.0).to_radians());
        }
        cr.close_path();
        let fill = LinearGradient::new(0.0, y, 0.0, y + h);
        fill.add_color_stop_rgba(0.0, 0.05, 0.07, 0.14, 0.84);
        fill.add_color_stop_rgba(1.0, 0.015, 0.02, 0.05, 0.92);
        cr.set_source(&fill)?;
        cr.fill()?;
        if self.pixels {
            self.source(self.accent, 0.8);
            for (left, top, w, h) in [(4.0, 8.0, WIDE - 8.0, 3.0), (4.0, h - 11.0, WIDE - 8.0, 3.0), (1.0, 11.0, 3.0, h - 22.0), (WIDE - 4.0, 11.0, 3.0, h - 22.0)] {
                cr.rectangle(x + left, y + top, w, h);
            }
            cr.fill()?;
            cr.set_source_rgb(0.04, 0.055, 0.12);
            cr.rectangle(x + 4.0 * TW, y, (title.len() + 2) as f64 * TW, TH);
            cr.fill()?;
            return self.text(x + 5.0 * TW, y, title, self.color, 1.0);
        }
        let edge = "-".repeat(PANEL - 2);
        self.text(x, y, &format!(".{edge}."), self.accent, 0.75)?;
        for r in 1..lines - 1 {
            self.text(x, y + r as f64 * TH, "|", self.accent, 0.55)?;
            self.text(x + WIDE - TW, y + r as f64 * TH, "|", self.accent, 0.55)?;
        }
        self.text(x, y + h - TH, &format!("'{edge}'"), self.accent, 0.75)?;
        cr.set_source_rgb(0.04, 0.055, 0.12);
        cr.rectangle(x + 3.0 * TW, y, (title.len() + 4) as f64 * TW, TH);
        cr.fill()?;
        self.text(x + 3.0 * TW, y, "[ ", self.accent, 0.8)?;
        self.text(x + 5.0 * TW, y, title, self.color, 1.0)?;
        self.text(x + (5 + title.len()) as f64 * TW, y, " ]", self.accent, 0.8)
    }

    fn system(&self, x: f64, y: f64, lines: usize, list: &[Row]) -> Drawn {
        self.panel(x, y, lines, "system")?;
        let mut top = y + 1.3 * TH;
        for (i, row) in list.iter().enumerate() {
            match row {
                Row::Gap => {}
                Row::Text(label, text, rgb) => {
                    let rgb = if *rgb == [0.0; 3] { self.accent } else { *rgb };
                    self.text(x + 2.0 * TW, top, label, self.color, 0.6)?;
                    self.text(x + if label.is_empty() { 7.0 } else { 17.0 } * TW, top, text, rgb, if step(list, i) > 1.0 { 1.0 } else { 0.8 })?;
                }
                Row::Cores(cores) => {
                    // one coloured character per core; more than 56 cores are drawn in groups
                    let group = cores.len().div_ceil(56);
                    for (k, some) in cores.chunks(group).enumerate() {
                        let load = some.iter().sum::<f64>() / some.len() as f64 / 100.0;
                        let level = (load * 8.0).round() as usize;
                        self.level(x + (7 + k) as f64 * TW, top, level, "._-:=+*#@", self.heat(load), 0.55 + 0.45 * load)?;
                    }
                }
                Row::Meter { name, load, text, past } => {
                    self.text(x + 2.0 * TW, top, name, self.color, 1.0)?;
                    let Some(load) = load else {
                        self.text(x + 7.0 * TW, top, "no data", self.color, 0.6)?;
                        top += TH;
                        continue;
                    };
                    let n = (load / 100.0 * 20.0).round().clamp(0.0, 20.0) as usize;
                    self.shapes(x + 6.0 * TW, top, &format!("[{}]", " ".repeat(20)), self.color, 0.6)?;
                    self.shapes(x + (7 + n) as f64 * TW, top, &".".repeat(20 - n), self.color, 0.3)?;
                    for k in 0..n {
                        self.shapes(x + (7 + k) as f64 * TW, top, "#", self.heat(k as f64 / 19.0), 1.0)?;
                    }
                    self.text(x + 29.0 * TW, top, text, self.color, 1.0)?;
                    for (k, load) in past.iter().enumerate() {
                        // recent use, newest on the right
                        let level = ((load / 100.0 * 9.0 + 0.5) as usize).min(8);
                        self.level(x + (50 + HISTORY - past.len() + k) as f64 * TW, top, level, "_.:-=+*#@", self.accent, 0.35 + 0.65 * (HISTORY - past.len() + k + 1) as f64 / HISTORY as f64)?;
                    }
                }
            }
            top += step(list, i) * TH;
        }
        Ok(())
    }

    fn weather(&self, x: f64, y: f64, facts: &Facts) -> Drawn {
        let (on, now) = (&facts.config.on, &facts.now);
        let hms = |h: f64| format!("{:02}:{:02}", h as i64, (h.fract() * 60.0).round() as i64 % 60);
        self.panel(x, y, WEATHER_LINES, "weather")?;
        let Some(w) = facts.weather else {
            if facts.config.city.is_empty() {
                self.text(x + 2.0 * TW, y + 1.5 * TH, "set your city in the app", self.color, 1.0)?;
                self.text(x + 2.0 * TW, y + 2.7 * TH, "Raster > Weather", self.accent, 1.0)?;
            } else {
                self.text(x + 2.0 * TW, y + 1.5 * TH, "loading...", self.color, 1.0)?;
            }
            if on.show_season {
                self.text(x + 2.0 * TW, y + 6.4 * TH, facts.season.name(), self.color, 0.75)?;
            }
            return Ok(());
        };
        let (icon, text) = describe(w.code);
        let rgb = match icon {
            Icon::Clear => [255.0, 220.0, 120.0],
            Icon::Storm => [255.0, 235.0, 150.0],
            Icon::Rain => [140.0, 190.0, 255.0],
            _ => [205.0, 222.0, 245.0],
        };
        let night = !(facts.sun.0..=facts.sun.1).contains(&Weather::hour(facts.weather, now));
        if self.pixels {
            for (r, line) in pixel_picture(icon, night).iter().enumerate() {
                for (c, ch) in line.bytes().enumerate().filter(|(_, ch)| *ch != b' ') {
                    self.source(pixel_color(ch), 1.0);
                    self.cr.rectangle(x + 4.0 * TW + c as f64 * 9.0, y + 1.9 * TH + r as f64 * 9.0, 9.0, 9.0);
                    self.cr.fill()?;
                }
            }
        } else {
            for (i, line) in picture(icon, night).iter().enumerate() {
                self.text(x + 3.0 * TW, y + (1.7 + i as f64) * TH, line, rgb, 1.0)?;
            }
        }
        let age = now.timestamp() - w.at;
        let old = if age > 3000 { format!(" (old, {}h)", (age as f64 / 3600.0).round()) } else { String::new() };
        let place: String = w.place.name.chars().take(28).collect();
        let mut lines = vec![(format!("{:.0}°C  {text}", w.temp), self.color, 1.0)];
        if on.show_weather_details {
            lines.push((format!("feels like {:.0}°C, wind {:.0} km/h", w.feels, w.wind), self.color, 0.75));
        }
        lines.push((place + &old, self.accent, 1.0));
        if on.show_sun_times {
            lines.push((format!("sunrise {}   sunset {}", hms(facts.sun.0), hms(facts.sun.1)), self.color, 0.75));
        }
        if on.show_season {
            lines.push((facts.season.name().into(), self.color, 0.75));
        }
        for (i, (line, rgb, alpha)) in lines.iter().enumerate() {
            self.text(x + 20.0 * TW, y + (1.4 + i as f64 * 1.18) * TH, line, *rgb, *alpha)?;
        }
        Ok(())
    }

    /// Big digits with a colour gradient, a shadow, and light spilling onto the scene.
    fn clock(&mut self, facts: &Facts) -> Drawn {
        let (cr, now, on) = (self.cr, &facts.now, &facts.config.on);
        let place = facts.config.clock_box(self.height, self.size.logical_height.into());
        let (left, top, width, high, small) = (place.left, place.top, place.width, place.digits, place.text);
        let (bw, bh) = (4.0 * TW * place.scale, 2.0 * TH * place.scale);
        let style = facts.config.clock_style.as_str();
        let progress = clockface::progress(facts.config, now, facts.moving);
        let text = now.format("%H:%M").to_string();
        let before = if progress.is_some() { (*now - chrono::Duration::minutes(1)).format("%H:%M").to_string() } else { text.clone() };
        // Each character: its left edge, itself and the pieces it is made of right now.
        let (mut glyphs, mut x) = (Vec::new(), left);
        for (new, old) in text.chars().zip(before.chars()) {
            let pieces = clockface::change(&clockface::digit(old, style), &clockface::digit(new, style), &facts.config.clock_change, progress.unwrap_or(1.0));
            glyphs.push((x, new, pieces));
            x += (clockface::wide(new) + 1.0) * bw;
        }
        // x, y and size of every piece; too small ones are left out, cairo cannot scale to nothing.
        let blocks: Vec<(f64, f64, f64, char)> = glyphs.iter().flat_map(|(x, ch, pieces)| pieces.iter().filter(|p| p.size > 0.02).map(move |p| (x + p.x * bw, top + p.y * bh, p.size, *ch))).collect();
        if style == "flip" {
            for (x, ch, _) in &glyphs {
                let (x, y, w, h) = (x - 0.4 * bw, top - 0.4 * bh, (clockface::wide(*ch) + 0.8) * bw, 7.8 * bh);
                rounded(cr, x, y, w, h, 0.5 * bw);
                cr.set_source_rgba(0.04, 0.05, 0.09, 0.88);
                cr.fill()?;
            }
        }
        for (grow, alpha) in [(13.0, 0.10), (8.0, 0.16), (4.0, 0.30)] {
            // soft dark edge
            let grow = grow * small;
            for &(bx, by, s, _) in &blocks {
                cr.rectangle(bx + bw * (1.0 - s) / 2.0 - grow, by + bh * (1.0 - s) / 2.0 - grow + 3.0 * small, bw * s + 2.0 * grow, bh * s + 2.0 * grow);
            }
            cr.set_source_rgba(0.01, 0.015, 0.05, alpha);
            cr.fill()?;
        }
        // what is not lit, faintly
        if style == "led" || style == "segments" {
            self.source(self.accent, 0.16);
            for (x, ch, _) in &glyphs {
                let all = if !ch.is_ascii_digit() { vec![] } else if style == "segments" { clockface::digit('8', style) } else { (0..35).map(|i| (f64::from(i % 5), f64::from(i / 5))).collect() };
                for (c, r) in all {
                    cell(cr, style, x + c * bw, top + r * bh, bw, bh);
                }
            }
            cr.fill()?;
        }
        let shade = LinearGradient::new(0.0, top, 0.0, top + high);
        for (at, rgb) in [(0.0, [255.0; 3]), (0.45, self.color), (1.0, self.accent)] {
            let v = rgb.map(|v: f32| f64::from(v.min(255.0)) / 255.0);
            shade.add_color_stop_rgb(at, v[0], v[1], v[2]);
        }
        // The number of characters per block follows the size, so that these stay about as large.
        let (sx, sy) = if place.scale < 0.75 { (2, 1) } else if place.scale < 1.5 { (4, 2) } else { (8, 4) };
        let char_size = bw / (sx as f64 * TW);
        let hashes = "#".repeat(sx);
        for shadow in [true, false] {
            let off = if shadow { 5.0 * small } else { 0.0 };
            if shadow { self.source(scale(self.accent, 0.35), 0.8) } else { cr.set_source(&shade)? }
            if style == "neon" {
                if !shadow {
                    neon(cr, &glyphs, top, bw, bh)?;
                }
                continue;
            }
            if style == "cubes" && !shadow {
                // sides: darker copies stepping down to the right
                cr.save()?;
                self.source(scale(self.accent, 0.55), 1.0);
                for step in (1..=6).rev() {
                    let d = f64::from(step) * 0.05;
                    for &(bx, by, s, _) in &blocks {
                        cr.rectangle(bx + bw * (1.0 - s) / 2.0 + d * bw, by + bh * (1.0 - s) / 2.0 + d * bw, bw * s * 0.86, bh * s * 0.86);
                    }
                    cr.fill()?;
                }
                cr.restore()?;
            }
            for &(bx, by, s, ch) in &blocks {
                let (w, h) = (bw * s, bh * s);
                let (px, py) = (bx + off + (bw - w) / 2.0, by + off + (bh - h) / 2.0);
                match style {
                    "blocks" | "flip" if !self.pixels => {
                        cr.save()?;
                        cr.translate(px, py);
                        cr.scale(char_size * s, char_size * s);
                        for k in 0..sy {
                            cr.move_to(0.0, (k as f64 + 0.76) * TH);
                            cr.show_text(&hashes)?;
                        }
                        cr.restore()?;
                    }
                    "numbers" => {
                        // two small copies of the digit fill the cell
                        cr.save()?;
                        cr.translate(px, py);
                        cr.scale(w / (2.0 * TW), h / TH);
                        cr.move_to(0.0, 0.76 * TH);
                        let ch = if ch == ':' { '#' } else { ch };
                        cr.show_text(&format!("{ch}{ch}"))?;
                        cr.restore()?;
                    }
                    "cubes" => cr.rectangle(px, py, w * 0.86, h * 0.86),
                    _ => cell(cr, style, px, py, w, h),
                }
            }
            if style == "outline" {
                cr.set_line_width(2.5 * small);
                cr.stroke()?;
            } else {
                cr.fill()?;
            }
        }
        if style == "flip" {
            cr.set_source_rgba(0.0, 0.0, 0.0, 0.75);
            for (x, ch, _) in &glyphs {
                cr.rectangle(x - 0.4 * bw, top + 3.5 * bh - small, (clockface::wide(*ch) + 0.8) * bw, 2.0 * small);
            }
            cr.fill()?;
        }
        // The same blocks as light on the grid of the scene.
        let (cell_w, cell_h) = (self.size.cw as f64 / self.k, self.size.ch as f64 / self.k);
        let offset = (self.size.rows * self.size.ch) as f64 / self.k - self.height;
        let glow = if facts.phase == Phase::Day { 0.4 } else { 0.75 };
        let light = scale(self.accent, glow);
        for &(bx, by, ..) in &blocks {
            let (r0, c0) = (((by + offset) / cell_h) as usize, (bx / cell_w) as usize);
            for r in r0..(r0 + ((bh / cell_h).round() as usize).max(1)).min(self.size.rows) {
                for c in c0..(c0 + ((bw / cell_w).round() as usize).max(1)).min(self.size.cols) {
                    self.light[r * self.size.cols + c] = [light[0], light[1], light[2], 0.0];
                }
            }
        }

        let date = if on.show_date { now.format("%A %d %B %Y").to_string() } else { String::new() };
        let lines = usize::from(on.show_seconds) + usize::from(on.show_date);
        if lines == 0 {
            return Ok(());
        }
        // Below the digits, with x = 0 in the middle.
        cr.save()?;
        cr.translate(left + width / 2.0, top + high);
        cr.scale(small, small);
        let n = (31.0 + 58.0 * (place.scale - 0.5).clamp(0.0, 0.5)).round() as usize;
        let mut y = 0.5 * TH;
        let bar = (n + 2) as f64 * TW / -2.0;
        let wide = (if on.show_seconds { n + 4 } else { 0 }).max(date.len() + 4) as f64 * TW;
        cr.set_source_rgba(0.02, 0.03, 0.08, 0.62);
        cr.rectangle(wide / -2.0, y - 2.0, wide, lines as f64 * TH + 8.0);
        cr.fill()?;
        if on.show_seconds {
            if facts.moving {
                let done = (now.second().min(59) as f64 / 59.0 * (n - 1) as f64).round() as usize;
                self.shapes(bar, y, &format!("[{}]", " ".repeat(n)), self.accent, 0.7)?;
                self.shapes(bar + (2 + done) as f64 * TW, y, &"-".repeat(n - 1 - done), self.color, 0.25)?;
                self.shapes(bar + TW, y, &"=".repeat(done), self.accent, 1.0)?;
                self.shapes(bar + (1 + done) as f64 * TW, y, ">", self.color, 1.0)?;
            } else {
                self.shapes(bar, y, &"-".repeat(n + 2), self.accent, 0.5)?;
            }
            y += 1.15 * TH;
        }
        self.text(date.len() as f64 * TW / -2.0, y, &date, self.color, 1.0)?;
        cr.restore()
    }
}

/// The characters from `!` to `~`, 3 wide and 5 high: each digit is one row of dots, as in `chmod`.
pub const TINY: &str = "22202 55000 57575 36736 51245 25253 22000 12221 42224 05250 02720 00024 00700 00002 11244
    75557 26227 71747 71717 55711 74717 74757 71122 75757 75717 02020 02024 12421 07070 42124 71202
    75547 25755 65656 34443 65556 74647 74644 34553 55755 72227 11152 55655 44447 57755 57775 25552
    65644 25573 65655 34216 72222 55557 55552 55775 55255 55222 71247 64446 44211 31113 25000 00007
    42000 06357 44656 03443 13553 03563 12722 03536 44655 20222 10152 45665 62227 07755 06555 02552
    06564 03531 03444 03216 27221 05553 05552 05577 05225 05536 07367 12621 22222 42324 03600";

/// Characters 0..128 side by side, `cw` x `ch` pixels each, as one byte per pixel.
pub fn atlas(font: &str, cw: usize, ch: usize) -> Result<Vec<u8>, cairo::Error> {
    let mut out = vec![0; 128 * cw * ch];
    if cw <= 4 {
        // No outline font can be read at this size: use letters drawn by hand.
        let top = (ch.saturating_sub(5)) / 2;
        for (code, rows) in (33..127).zip(TINY.split_ascii_whitespace()) {
            for (r, bits) in rows.bytes().enumerate() {
                for c in (0..3.min(cw)).filter(|c| (bits - b'0') >> (2 - c) & 1 == 1) {
                    out[((top + r).min(ch - 1) * 128 + code) * cw + c] = 255;
                }
            }
        }
        return Ok(out);
    }
    for code in 33..127u8 {
        let mut surface = ImageSurface::create(Format::A8, cw as i32, ch as i32)?;
        {
            let cr = Context::new(&surface)?;
            set_font(&cr, font, cw as f64)?;
            cr.move_to(0.0, (ch as f64 * 0.76).round());
            cr.show_text(&(code as char).to_string())?;
        }
        surface.flush();
        let stride = surface.stride() as usize;
        if let Ok(data) = surface.data() {
            for y in 0..ch {
                out[(y * 128 + code as usize) * cw..][..cw].copy_from_slice(&data[y * stride..][..cw]);
            }
        }
    }
    Ok(out)
}

