# Rust port and new wallpapers: design

**Why:** the Python version uses about 97% of one CPU core at 30 fps. People who download the project should also be able to use it without Steam, choose what is shown, and let an AI agent draw wallpapers for them.

## Approaches
- **CPU scene logic, GPU pixels (chosen):** the grid of 320 x 90 characters is computed on the CPU and uploaded; `wgpu` shaders do characters, glow, vignette and panels.
- CPU only: simpler, but keeps most of the load.
- On top of GlowBerry: ties the project to another program's surface and release cycle.

## Parts
- `common/`: config keys, defaults, paths, scene search. Used by both programs, so they cannot drift apart.
- `wallpaper/`: the wallpaper, `--preview` and `--check`. Does not depend on libcosmic.
- `settings/`: the settings app (libcosmic).
- `make_scenes.py` and `paint.py` stay Python; they only run when the art changes.

## Behaviour
- `game_sync` on: the scene follows the last Steam game, and falls back to the chosen scene. Off: the chosen scene. An old `scene = "auto"` means on, an old fixed scene means off. Running games are detected either way, because motion pauses for them.
- Scenes: `~/.local/share/cosmic-ext-ascii-wallpaper/scenes/` first (personal), then the installed `bundled/` folder. A changed file is reloaded while running.
- Every panel, metric and effect has a switch. New metrics are off by default, so the look does not change by itself.
- The disk metric only looks at local file systems: asking an offline network drive can hang.
- Metrics without data are hidden or say "no data"; motherboard sensors with known nonsense values are not shown.
- Logos of COSMIC, Arch Linux and Pop!_OS are fine to draw (user, 2026-12-24).

## Out of scope
Pixel-identical output: random details such as stars and clouds land in other places. Pushing or publishing.
