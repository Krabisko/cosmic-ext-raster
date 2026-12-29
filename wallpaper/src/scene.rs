//! Scene files: reading them, and telling their authors what is wrong with them.
//! The format is described in docs/SCENES.md.

use std::collections::{HashMap, HashSet};

/// Usual width of a scene. Finer ones say so with `cols:`; places and speeds of the sky,
/// weather and particles are always meant on this grid and get scaled.
pub const COLS: usize = 320;

/// Rows of a scene that is `cols` wide.
pub fn scene_rows(cols: usize) -> usize {
    cols * 88 / COLS
}

pub type Rgb = [f32; 3];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Sky,
    Static,
    Sway,
    Bob,
    Orbit,
    Fly,
    Drop,
    Scroll,
    Flow,
    Fall,
    Swirl,
    Spin,
    Shimmer,
    Pulse,
    Flicker,
    Blink,
    Type,
}

const KINDS: [(&str, Kind); 16] = [
    ("static", Kind::Static),
    ("sway", Kind::Sway),
    ("bob", Kind::Bob),
    ("orbit", Kind::Orbit),
    ("fly", Kind::Fly),
    ("drop", Kind::Drop),
    ("scroll", Kind::Scroll),
    ("flow", Kind::Flow),
    ("fall", Kind::Fall),
    ("swirl", Kind::Swirl),
    ("spin", Kind::Spin),
    ("shimmer", Kind::Shimmer),
    ("pulse", Kind::Pulse),
    ("flicker", Kind::Flicker),
    ("blink", Kind::Blink),
    ("type", Kind::Type),
];
/// Widths a scene may have.
const WIDTHS: std::ops::RangeInclusive<usize> = 160..=960;
/// Layer options that are numbers.
const NUMBERS: [&str; 31] = [
    "r", "c", "amp", "speed", "period", "fill", "glow", "mirror", "phase", "gap", "wiggle", "x", "span", "bob", "off", "wave", "n", "i",
    "fps", "cx", "cy", "squash", "arms", "twist", "rx", "ry", "hold", "line", "tilt", "every", "lasts",
];
/// Layer options that are words, with what they may say.
const WORDS: [(&str, &[&str]); 3] = [("foliage", &["leaf", "pine"]), ("when", &["dark", "day", "twilight", "night"]), ("cover", &["off"])];
const HEADERS: [&str; 16] =
    ["clouds", "cols", "title", "game", "colors", "plants", "particles", "sky", "season", "birds", "moons", "back", "stars", "accent", "tint", "author"];
/// Particle names, and whether they need a place (`name@column,row`).
pub const PARTICLES: [(&str, bool); 9] = [
    ("smoke", true),
    ("bubbles", false),
    ("plankton", false),
    ("embers", false),
    ("spores", false),
    ("dust", false),
    ("meteor", false),
    ("rain", false),
    ("snow", false),
];

#[derive(Clone, Debug)]
pub struct Cell {
    pub r: i32,
    pub c: i32,
    pub ch: u8,
    /// Colours of the upper and lower half, and which of them exist.
    pub rgb: [Rgb; 2],
    pub on: [bool; 2],
    /// How far a swaying cell moves, 0..1.
    pub up: f32,
    /// A lit window: gives off light at night.
    pub shine: bool,
}

#[derive(Clone, Debug)]
pub struct Layer {
    pub kind: Kind,
    pub cells: Vec<Cell>,
    pub r0: i32,
    pub c0: i32,
    pub w: i32,
    pub h: i32,
    pub numbers: HashMap<String, f32>,
    pub words: HashMap<String, String>,
    /// Not drawn on water (flowers).
    pub dry: bool,
    /// For `spin`: the art as a picture, two colours per cell, black where there is none.
    pub picture: Vec<Rgb>,
    /// For the light along the arms: sine and cosine of each picture place's place in the wave.
    pub wave: Vec<[f32; 2]>,
}

impl Layer {
    pub fn sky() -> Self {
        Self { kind: Kind::Sky, cells: vec![], r0: 0, c0: 0, w: 0, h: 0, numbers: HashMap::new(), words: HashMap::new(), dry: false, picture: vec![], wave: vec![] }
    }

    pub fn get(&self, key: &str) -> Option<f32> {
        self.numbers.get(key).copied()
    }

    pub fn or(&self, key: &str, usual: f32) -> f32 {
        self.get(key).unwrap_or(usual)
    }

    pub fn is(&self, key: &str, word: &str) -> bool {
        self.words.get(key).is_some_and(|w| w == word)
    }
}

#[derive(Clone, Debug, Default)]
pub struct SceneFile {
    pub head: HashMap<String, String>,
    pub layers: Vec<Layer>,
}

impl SceneFile {
    /// Width of the grid this scene is drawn on.
    pub fn cols(&self) -> usize {
        self.head("cols").parse().ok().filter(|c| WIDTHS.contains(c)).unwrap_or(COLS)
    }

    pub fn head(&self, key: &str) -> &str {
        self.head.get(key).map_or("", String::as_str)
    }
}

pub fn hex(text: &str) -> Option<Rgb> {
    let digits = text.strip_prefix('#').filter(|d| d.len() == 6 && d.is_ascii())?;
    let part = |i: usize| u8::from_str_radix(&digits[i..i + 2], 16).ok().map(f32::from);
    Some([part(0)?, part(2)?, part(4)?])
}

#[derive(Clone, Copy, PartialEq)]
enum Part {
    Head,
    Sky,
    Layer,
    Keys,
}

struct Block<'a> {
    part: Part,
    line: usize,
    words: Vec<&'a str>,
    rows: Vec<&'a str>,
}

/// Cut the text at its `---` lines.
fn blocks(text: &str) -> Vec<Block<'_>> {
    let mut list = vec![Block { part: Part::Head, line: 1, words: vec![], rows: vec![] }];
    for (n, line) in text.trim_end_matches('\n').split('\n').enumerate() {
        let line = line.trim_end_matches('\r');
        let mut words = line.strip_prefix("--- ").map(str::split_whitespace);
        let part = match words.as_mut().and_then(Iterator::next) {
            Some("layer") => Part::Layer,
            Some("keys") => Part::Keys,
            Some("sky") => Part::Sky,
            // A bare `---` starts the art, the next one its colour keys.
            _ if line == "---" => if list.last().unwrap().part == Part::Layer { Part::Keys } else { Part::Layer },
            _ => {
                list.last_mut().unwrap().rows.push(line);
                continue;
            }
        };
        list.push(Block { part, line: n + 1, words: words.map(Iterator::collect).unwrap_or_default(), rows: vec![] });
    }
    if list.len() == 1 {
        // only art, no header
        let art = std::mem::take(&mut list[0].rows);
        list.push(Block { part: Part::Layer, line: 0, words: vec![], rows: art });
    }
    list
}

/// Read a scene. Mistakes are skipped, so a half-written file still shows something; `check` reports them.
pub fn parse(text: &str) -> SceneFile {
    let list = blocks(text);
    let head: HashMap<_, _> =
        list[0].rows.iter().filter_map(|l| l.split_once(": ")).map(|(k, v)| (k.to_owned(), v.trim().to_owned())).collect();
    let mut file = SceneFile { head, layers: Vec::new() };
    let (cols, rows) = (file.cols() as i32, scene_rows(file.cols()) as i32);
    let usual: Rgb = [170.0, 200.0, 190.0];
    let mut colors = HashMap::from([(' ', usual)]);
    for item in file.head("colors").split_whitespace() {
        if let Some((key, rgb)) = color(item) {
            colors.insert(key, rgb);
        }
    }
    let layers = &mut file.layers;
    for (n, block) in list.iter().enumerate().skip(1) {
        if block.part == Part::Sky {
            layers.push(Layer::sky());
        }
        if block.part != Part::Layer || block.rows.iter().all(|l| l.trim().is_empty()) {
            continue;
        }
        let art: Vec<Vec<char>> = block.rows.iter().map(|l| l.chars().collect()).collect();
        let keys: Vec<Vec<char>> =
            list.get(n + 1).filter(|b| b.part == Part::Keys).map_or(vec![], |b| b.rows.iter().map(|l| l.chars().collect()).collect());
        let (h, w) = (art.len() as i32, art.iter().map(Vec::len).max().unwrap_or(0) as i32);
        let mut numbers = HashMap::new();
        let mut words = HashMap::new();
        let mut kind = Kind::Static;
        for word in &block.words {
            match word.split_once('=') {
                None => kind = KINDS.iter().find(|(name, _)| name == word).map_or(kind, |k| k.1),
                Some((key, v)) => match v.parse::<f32>() {
                    Ok(v) if v.is_finite() => drop(numbers.insert(key.to_owned(), v)),
                    _ => drop(words.insert(key.to_owned(), v.to_owned())),
                },
            }
        }
        let place = |key: &str, usual: i32| numbers.get(key).map_or(usual, |v| v.clamp(-9999.0, 9999.0) as i32);
        let (r0, c0) = (place("r", rows - h), place("c", (cols - w).div_euclid(2)));
        // Two key lines per art line colour the upper and lower half of each character.
        let double = keys.len() >= 2 * art.len();
        let pick = |r: usize, c: usize| keys.get(r).and_then(|l| l.get(c)).copied().unwrap_or(' ');
        let mut cells = Vec::new();
        for (r, line) in art.iter().enumerate() {
            for (c, &ch) in line.iter().enumerate().filter(|(_, ch)| **ch != ' ') {
                let pair = if double { [pick(2 * r, c), pick(2 * r + 1, c)] } else { [pick(r, c); 2] };
                cells.push(Cell {
                    r: r as i32 + r0,
                    c: c as i32 + c0,
                    ch: if ch.is_ascii_graphic() { ch as u8 } else { b'?' },
                    rgb: pair.map(|k| colors.get(&k).copied().unwrap_or(usual)),
                    on: pair.map(|k| k != ' ' || !double),
                    up: 0.0,
                    shine: false,
                });
            }
        }
        layers.push(Layer { kind, cells, r0, c0, w, h, numbers, words, dry: false, picture: vec![], wave: vec![] });
    }
    if !layers.iter().any(|l| l.kind == Kind::Sky) {
        layers.insert(0, Layer::sky());
    }
    file
}

fn color(item: &str) -> Option<(char, Rgb)> {
    let key = item.chars().next()?;
    Some((key, hex(item[key.len_utf8()..].strip_prefix('=')?)?))
}

/// Problems in a scene file as (line, text), in the order they appear.
pub fn check(text: &str) -> Vec<(usize, String)> {
    let list = blocks(text);
    let mut out = Vec::new();
    let mut colors = HashSet::from([' ']);
    let cols = list[0].rows.iter().find_map(|l| l.strip_prefix("cols: ")?.trim().parse().ok()).filter(|c| WIDTHS.contains(c)).unwrap_or(COLS);
    let (cols, rows) = (cols as i32, scene_rows(cols) as i32);
    let names = |all: &[&str]| all.join(", ");
    for (i, line) in list[0].rows.iter().enumerate().filter(|(_, l)| !l.trim().is_empty()) {
        let at = i + 1;
        let Some((key, value)) = line.split_once(": ") else {
            out.push((at, format!("header lines look like `key: value`, this is not one: {line:?}. Art starts after `--- layer`")));
            continue;
        };
        let mut need = |ok: bool, what: &str| if !ok { out.push((at, format!("{key}: {what}, not {value:?}"))) };
        match key {
            "colors" => {
                for item in value.split_whitespace() {
                    match color(item) {
                        Some((key, _)) if !colors.insert(key) => out.push((at, format!("colour key {key:?} is defined twice"))),
                        Some(_) => {}
                        None => out.push((at, format!("a colour looks like a=#ff8800, not {item:?}"))),
                    }
                }
            }
            "particles" => {
                for item in value.split_whitespace() {
                    let (name, place) = item.split_once('@').unwrap_or((item, ""));
                    match PARTICLES.iter().find(|p| p.0 == name) {
                        None => out.push((at, format!("unknown particles {name:?}; there are {}", names(&PARTICLES.map(|p| p.0))))),
                        Some((_, true)) if place.split(',').filter(|v| v.parse::<f32>().is_ok()).count() != 2 => {
                            out.push((at, format!("{name} needs a place: {name}@column,row")));
                        }
                        _ => {}
                    }
                }
            }
            "back" => need(value.split_whitespace().filter_map(hex).count() == 3, "needs three colours like #102030, for top, middle and horizon"),
            "cols" => need(value.parse().is_ok_and(|v| WIDTHS.contains(&v)), "needs a number from 160 to 960"),
            "accent" => need(hex(value).is_some(), "needs a colour like #ff8800"),
            "plants" => need(value.parse::<f32>().is_ok_and(|v| (0.0..=1.0).contains(&v)), "needs a number from 0 to 1"),
            "stars" => need(value.parse::<u16>().is_ok_and(|v| v <= 2000), "needs a number up to 2000"),
            "sky" | "season" | "birds" => need(value == "off", "can only be off"),
            "tint" => need(["off", "weather"].contains(&value), "can be off or weather"),
            "moons" | "clouds" => need(value == "own", "can only be own"),
            _ if HEADERS.contains(&key) => {}
            _ => out.push((at, format!("unknown header {key:?}; there are {}", names(&HEADERS)))),
        }
    }
    if !list.iter().any(|b| b.part == Part::Layer) {
        out.push((1, "there is no `--- layer` with art".into()));
    }
    for (n, block) in list.iter().enumerate().skip(1) {
        let at = block.line;
        match block.part {
            Part::Layer => {
                let mut place = HashMap::new();
                for word in &block.words {
                    match word.split_once('=') {
                        None if KINDS.iter().any(|(name, _)| name == word) => {}
                        None => out.push((at, format!("unknown kind {word:?}; there are {}", names(&KINDS.map(|k| k.0))))),
                        Some((key, v)) if NUMBERS.contains(&key) => match v.parse::<f32>() {
                            Ok(v) if v.is_finite() => drop(place.insert(key, v)),
                            _ => out.push((at, format!("{key} needs a number, not {v:?}"))),
                        },
                        Some((key, v)) => match WORDS.iter().find(|w| w.0 == key) {
                            Some((_, allowed)) if allowed.contains(&v) => {}
                            Some((_, allowed)) => out.push((at, format!("{key} can be {}, not {v:?}", names(allowed)))),
                            None => out.push((at, format!("unknown option {key:?}; there are {}, foliage, when, cover", names(&NUMBERS)))),
                        },
                    }
                }
                if block.words.first().is_some_and(|w| w.contains('=')) && block.words.iter().any(|w| !w.contains('=')) {
                    out.push((at, "write the kind first: `--- layer sway r=10 c=20`".into()));
                }
                if place.contains_key("n") != place.contains_key("i") {
                    out.push((at, "n (number of pictures) and i (which one this is, from 0) belong together".into()));
                }
                if block.rows.iter().all(|l| l.trim().is_empty()) {
                    out.push((at, "this layer has no art".into()));
                    continue;
                }
                let (h, w) = (block.rows.len(), block.rows.iter().map(|l| l.chars().count()).max().unwrap_or(0));
                let (r, c) = (place.get("r").map_or(rows - h as i32, |v| v.clamp(-9999.0, 9999.0) as i32), place.get("c").map_or(0, |v| v.clamp(-9999.0, 9999.0) as i32));
                let own_place = block.words.iter().any(|w| matches!(*w, "fly" | "drop"));
                if !own_place && (r < 0 || r + h as i32 > rows) {
                    out.push((at, format!("the art covers rows {r} to {}, but there are rows 0 to {}", r + h as i32 - 1, rows - 1)));
                }
                if !own_place && (c < 0 || c + w as i32 > cols) {
                    out.push((at, format!("the art covers columns {c} to {}, but there are columns 0 to {}", c + w as i32 - 1, cols - 1)));
                }
                for (i, line) in block.rows.iter().enumerate() {
                    if let Some((c, bad)) = line.chars().enumerate().find(|(_, x)| !(' '..='~').contains(x)) {
                        out.push((at + 1 + i, format!("column {}: {bad:?} cannot be drawn, use plain ASCII characters", c + 1)));
                    }
                }
            }
            Part::Keys => {
                let art = &list[n - 1];
                if art.part != Part::Layer {
                    out.push((at, "`--- keys` must follow the layer it colours".into()));
                    continue;
                }
                let (have, want) = (block.rows.len(), art.rows.len());
                if have != want && have != 2 * want {
                    out.push((at, format!("{have} lines of keys for {want} lines of art: use {want}, or {} to colour half characters", 2 * want)));
                }
                let double = have >= 2 * want;
                let mut unknown = HashSet::new();
                for (i, line) in block.rows.iter().enumerate() {
                    let drawn: Vec<char> = art.rows.get(if double { i / 2 } else { i }).map_or(vec![], |l| l.chars().collect());
                    let keys: Vec<char> = line.chars().collect();
                    for key in &keys {
                        if !colors.contains(key) && unknown.insert(*key) {
                            out.push((at + 1 + i, format!("colour key {key:?} is not in the `colors:` header")));
                        }
                    }
                    if !double && let Some(c) = (0..drawn.len()).find(|&c| drawn[c] != ' ' && keys.get(c).is_none_or(|k| *k == ' ')) {
                        out.push((at + 1 + i, format!("column {}: the character {:?} has no colour key", c + 1, drawn[c])));
                    }
                }
            }
            _ => {}
        }
    }
    out.sort_by_key(|p| p.0);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_art() {
        for text in ["/\\\n\\/\n", "title: x\n---\n/\\\n\\/\n", "colors: a=#ff0000\n---\n/\\\n\\/\n---\naa\naa\n"] {
            let scene = parse(text);
            let layer = scene.layers.iter().find(|l| l.kind == Kind::Static).unwrap();
            assert_eq!((layer.cells.len(), layer.r0), (4, 86), "{text}");
        }
        assert_eq!(parse("colors: a=#ff0000\n---\n/\n---\na\n").layers[1].cells[0].rgb[0], [255.0, 0.0, 0.0]);
    }

    #[test]
    fn broken_files_still_load() {
        for text in ["", "\n\n", "---", "--- keys\nabc", "--- layer nonsense r=x c=NaN\nab\n--- keys\n", "colors: é=#12 =\n--- layer\n\u{fffd}é\n", "--- layer r=-500 c=9999\nxx"] {
            parse(text);
            check(text);
        }
    }

    #[test]
    fn check_names_the_line() {
        assert!(check("title: x\ncols: 480\n--- layer r=131 c=479\n#\n--- keys\n \n").iter().all(|p| !p.1.contains("covers")));
        assert!(check("cols: 5\n--- layer r=88\n#\n").iter().filter(|p| p.1.contains("cols") || p.1.contains("covers")).count() == 2);
        let text = "title: x\ncolor: a=#fff\ncolors: a=#ff0000 b=red\n--- layer swai r=87 c=319 amp=big\nab\nc→\n--- keys\naz\n";
        let found = check(text);
        for (line, part) in [(2, "unknown header"), (3, "a=#ff8800"), (4, "unknown kind"), (4, "amp needs a number"), (4, "rows 87 to 88"), (4, "columns 319 to 320"), (6, "column 2"), (7, "1 lines of keys"), (8, "'z'")] {
            assert!(found.iter().any(|(l, t)| *l == line && t.contains(part)), "line {line}: {part}\n{found:#?}");
        }
    }

    #[test]
    fn bundled_scenes_are_correct() {
        let mut count = 0;
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/..");
        for path in ["scenes", "scenes/pixels", "examples", "examples/pixels"].map(|d| format!("{root}/{d}")).iter().flat_map(|dir| std::fs::read_dir(dir).unwrap()).map(|e| e.unwrap().path()).filter(|p| p.is_file()) {
            let found = check(&std::fs::read_to_string(&path).unwrap());
            assert!(found.is_empty(), "{}: {found:#?}", path.display());
            count += 1;
        }
        assert!(count >= 4);
    }
}
