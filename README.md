# Raster

A live Milky Way made of coloured text characters, for the [COSMIC](https://system76.com/cosmic) desktop.

![The Milky Way turning](docs/showcase.webp)

[Watch the full video](../../releases/latest)

- **A galaxy that really turns,** as ASCII characters or pixel art.
- **Answers the cursor:** a soft light, hidden stars, stars that scatter and snap back.
- **Deep sky:** cosmic web, nebulae, dust, distant galaxies, your theme's colours.
- **Rare things to see:** comets, supernovae, a passing gravitational lens.
- **Clock, weather and system load,** each part with its own switch.
- **Easy on the computer:** drawn by the graphics card. It rests while windows cover it, while a game
  runs, and in the power saver profile.
- **Make your own** scenes and events: [the guide](docs/CREATE.md).

Effects beyond the turning galaxy start switched off. Turn them on under **Milky Way** in the app.
The cursor effects need COSMIC.

## Install

You need Rust 1.93 or newer, a C compiler, `pkg-config`, the development files of cairo, wayland and
libxkbcommon, and a graphics card with Vulkan. A Nerd Font such as JetBrainsMono looks best.

- Arch Linux: `sudo pacman -S --needed rust base-devel cairo wayland libxkbcommon ttf-jetbrains-mono-nerd`
- Pop!_OS, Ubuntu: `sudo apt install build-essential pkg-config libcairo2-dev libwayland-dev libxkbcommon-dev`, and Rust from
  [rustup.rs](https://rustup.rs) if the packaged one is too old

Then:

```bash
git clone https://github.com/Krabisko/cosmic-ext-raster.git
cd cosmic-ext-raster
./install.sh
```

It installs for your user only, needs no root, and starts the wallpaper now and at every login.
`./install.sh --remove` takes it off again.

It works on any desktop with `wlr-layer-shell`, but is made for and tested on COSMIC.

## Settings

Open **Raster** from the launcher.

| Page | What is there |
|---|---|
| Scene | On/off, ASCII or pixels, COSMIC look and its colour, lock screen, "Create your own" |
| Clock and panels | Drag the clock and both panels in the picture; clock size; seconds, date, panels, space for the dock; 11 clock styles, 7 digit animations at each new minute (off at first), 6 panel styles (`clock_style`, `clock_change`, `panel_style` in `config.toml`) |
| Metrics | A switch for every row of the system panel |
| Weather | Your city, and what the weather panel shows |
| Effects | Day and night, weather, seasons, particles, glow, darker corners |
| Milky Way | Cursor, galaxy, rare events, background |
| Motion and power | Animation, frames per second for each power profile |
| Create | Appears on request: guide, scene folder, hide or delete scenes, "Follow my games" (shows a scene named after a Steam app id once you play that game) |

The same settings are in `~/.config/cosmic-ext-raster/config.toml`; see
[config.example.toml](config.example.toml).

**Privacy:** the only thing sent out is the name of your city and its coordinates, to
[open-meteo.com](https://open-meteo.com), and only if you enter a city. Weather data by
[Open-Meteo](https://open-meteo.com), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).

## Command line

```bash
cosmic-ext-raster --list
cosmic-ext-raster --check my-scene.txt
cosmic-ext-raster --preview out.png --hour 22
cosmic-ext-raster --preview out.mp4 --event comet --seconds 10
```

`.mp4` previews need `ffmpeg`.

## For developers

| Folder | Contents |
|---|---|
| `wallpaper/` | The wallpaper: sources, panels, shaders, windows |
| `settings/` | The settings app (libcosmic) |
| `common/` | Settings file and scene search, used by both |
| `scenes/` | The Milky Way, painted by `python art/milkyway.py` (needs numpy and pillow) |
| `art/` | Python code that paints the bundled scenes |
| `examples/` | A second scene to learn from; not installed |

See [docs/CREATE.md](docs/CREATE.md). `cargo test` runs all tests.

## License

MIT, see [LICENSE](LICENSE). The art is original; the Milky Way is painted from noise by
`art/milkyway.py`. COSMIC and Pop!_OS belong to System76; this project is not connected with them.
