# ASCII Wallpaper for COSMIC

Live wallpapers made of coloured text characters, for the [COSMIC](https://system76.com/cosmic) desktop.

![Five wallpapers in turn](docs/showcase.webp)

[Watch the full video](../../releases/latest)

- **19 animated scenes:** the Milky Way turning, a cyberpunk street, the COSMIC desktop in orbit, a black hole, an Arch Linux ice
  mountain, a Pop!_OS launch day, a quiet lake, and 12 scenes for games.
- **Two styles:** ASCII characters or pixel art, for every scene.
- **Follows your games, if you like:** shows the scene of the last Steam game you played.
- **Lives with the world outside:** day and night, seasons, moon phase and the weather of your city.
- **Clock, weather and system load,** each part with its own switch: processor and every core, graphics
  card, memory, swap, disk, network, temperatures, uptime.
- **Easy on the computer:** drawn by the graphics card. It rests while windows cover it, while a game
  runs, and in the power saver profile.
- **Make your own,** or [let an AI draw one for you](docs/AI_PROMPT.md).

## Install

You need Rust 1.93 or newer, a C compiler, `pkg-config`, the development files of cairo, wayland and
libxkbcommon, and a graphics card with Vulkan. A Nerd Font such as JetBrainsMono looks best.

- Arch Linux: `sudo pacman -S --needed rust base-devel cairo wayland libxkbcommon ttf-jetbrains-mono-nerd`
- Pop!_OS, Ubuntu: `sudo apt install build-essential pkg-config libcairo2-dev libwayland-dev libxkbcommon-dev`, and Rust from
  [rustup.rs](https://rustup.rs) if the packaged one is too old

Then, in this folder:

```bash
./install.sh
```

It installs for your user only, needs no root, and starts the wallpaper now and at every login.
`./install.sh --remove` takes it off again.

It works on any desktop with `wlr-layer-shell`, but is made for and tested on COSMIC.

## Settings

Open **ASCII Wallpaper** from the launcher.

| Page | What is there |
|---|---|
| Scene | On/off, "Follow my games", choice of scene, ASCII or pixels, hide or delete wallpapers, COSMIC look (panels like COSMIC windows, scene in your accent colour or another), the lock screen with its own choice of panels, folder for your own scenes |
| Clock and panels | Drag the clock and both panels in the picture; clock size; seconds, date, panels, space for the dock |
| Metrics | A switch for every row of the system panel |
| Weather | Your city, and what the weather panel shows |
| Effects | Day and night, weather, seasons, particles, glow, darker corners |
| Milky Way | Cursor effects, galaxy effects, background (cosmic web, nebulae, dust, second colour) |
| Motion and power | Animation, frames per second for each power profile |

The same settings are in `~/.config/cosmic-ext-ascii-wallpaper/config.toml`; see
[config.example.toml](config.example.toml).

**Privacy:** the only thing sent out is the name of your city and its coordinates, to
[open-meteo.com](https://open-meteo.com), and only if you enter a city.

## Your own wallpapers

A scene is a text file: ASCII art, colours, and a word that says how each layer moves. Put it in
`~/.local/share/cosmic-ext-ascii-wallpaper/scenes/` and pick it in the settings app.

- [docs/AI_PROMPT.md](docs/AI_PROMPT.md): a prompt for Claude Code or another AI agent. Write "Make a
  live wallpaper of my favourite game" and let it work.
- [docs/SCENES.md](docs/SCENES.md): the file format, all kinds of movement, and how to check a file.

## Command line

```bash
cosmic-ext-ascii-wallpaper --list
cosmic-ext-ascii-wallpaper --check my-scene.txt
cosmic-ext-ascii-wallpaper --preview out.png --scene cosmos --hour 22
cosmic-ext-ascii-wallpaper --preview out.mp4 --scene arch --seconds 10
```

## For developers

| Folder | Contents |
|---|---|
| `wallpaper/` | The wallpaper: sources, panels, shaders, windows |
| `wallpaper/src/world/` | The picture: `layers` of a scene file, `sky`, `weather`, `seasons`, `particles` |
| `settings/` | The settings app (libcosmic) |
| `common/` | Settings file and scene search, used by both |
| `scenes/` | Bundled scenes; made by `python art/make_scenes.py` (needs numpy and pillow) |

`cargo test` runs all tests. To work on scenes without installing, set
`ASCII_WALLPAPER_SCENES=$PWD/scenes`.

## License

MIT, see [LICENSE](LICENSE). The scenes are original art. Names and logos of games, COSMIC, Pop!_OS and
Arch Linux belong to their owners; this project is not connected with them.
