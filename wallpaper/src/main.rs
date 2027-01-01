//! Raster live wallpaper for COSMIC (or any desktop with wlr-layer-shell).

mod canvas;
mod clockface;
mod gpu;
mod metrics;
mod overlay;
mod painter;
mod physics;
mod preview;
mod scene;
mod steam;
mod times;
mod weather;
mod window;
mod worker;
mod world;

use raster_common as common;
use std::process::ExitCode;

const HELP: &str = "\
Raster, a live wallpaper of text characters for COSMIC.

  cosmic-ext-raster                   run as the wallpaper
  cosmic-ext-raster --list            list the scenes
  cosmic-ext-raster --check FILE      look for mistakes in a scene file
  cosmic-ext-raster --preview OUT     draw to OUT: .png, or a clip as .mp4 (needs ffmpeg)

Options for --preview:
  --scene NAME|FILE   scene to draw (default: the one in the settings)
  --set KEY=VALUE     use another setting, for example --set show_disk=true
  --hour H            time of day, for example 18.5
  --second S          second of the minute; digits change during the first 1.4
  --season NAME       winter, spring, summer or autumn
  --weather CODE      sample weather: 0 clear, 3 overcast, 45 fog, 63 rain, 73 snow, 95 storm
  --temp C --wind KMH for the sample weather
  --sample            made-up system load instead of the real one
  --game NAME         name of the game in the system panel
  --profile NAME      power profile in the system panel
  --at SECONDS        moment of the animation (default 20)
  --cursor X,Y        try the reaction to the cursor there, X and Y from 0 to 1
  --event NAME        show a rare event: comet, supernova, lens, or own (layers with every=)
  --seconds S --fps N --crf N    length, speed and quality of a clip
  --size WxH          default 1920x1080
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        None => window::run(),
        Some("--help" | "-h") => {
            print!("{HELP}");
            Ok(())
        }
        Some("--version") => {
            println!("{} {}", common::NAME, env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        Some("--list") => {
            for s in common::scenes() {
                println!("{:<12} {}{}", s.id, s.title, s.game.map_or(String::new(), |g| format!(" ({g})")));
            }
            println!("\nYour own scenes go to {}", common::personal_scenes().display());
            Ok(())
        }
        Some("--check") if args.len() == 2 => check(&args[1]),
        Some("--preview") if args.len() >= 2 => preview::run(&args[1], &args[2..]),
        _ => Err(format!("unknown command\n\n{HELP}")),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(text) => {
            eprintln!("{}", text.trim_end());
            ExitCode::FAILURE
        }
    }
}

fn check(file: &str) -> Result<(), String> {
    let text = std::fs::read(file).map_err(|e| format!("{file}: {e}"))?;
    let text = String::from_utf8(text).map_err(|_| format!("{file}: not a UTF-8 text file"))?;
    let found = scene::check(&text);
    if found.is_empty() {
        let layers = scene::parse(&text).layers;
        let moving = layers.iter().filter(|l| l.get("n").is_some() || !matches!(l.kind, scene::Kind::Static | scene::Kind::Sky)).count();
        println!("{file}: correct, {} layers, {moving} of them moving", layers.len());
        return Ok(());
    }
    let lines: Vec<String> = found.iter().take(40).map(|(line, text)| format!("{file}:{line}: {text}")).collect();
    let more = if found.len() > 40 { format!("\n... and {} more", found.len() - 40) } else { String::new() };
    Err(lines.join("\n") + &more)
}
