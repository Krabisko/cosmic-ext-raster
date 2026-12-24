# cosmic-ext-ascii-wallpaper

Animated ASCII wallpaper for COSMIC: clock, weather, system stats, and a scene for the last
Steam game played. Motion follows the season, the time of day, the local weather and the
power profile: 30 frames per second in "performance", 15 in "balanced", still in "power-saver".

Needs: gtk4-layer-shell, python-gobject, python-cairo, python-numpy, python-psutil,
python-requests, and a C compiler (render.c is compiled on first start).

- Settings app: "ASCII Wallpaper" in the launcher (source in `settings/`, Rust and libcosmic).
  It edits `~/.config/cosmic-ext-ascii-wallpaper/config.toml` (see `config.example.toml`)
- Rebuild the app: `cd settings && cargo build --release && install -m755 target/release/cosmic-ext-ascii-wallpaper-settings ~/.local/bin/`
- Restart: `systemctl --user restart cosmic-ext-ascii-wallpaper`
- Try a look: `python wallpaper.py --preview out.mp4 --appid 413150 --season autumn --weather 63 --hour 18`
- Redraw the bundled scenes: `python make_scenes.py` (needs python-pillow; drawing tools are in `paint.py`)
- Tests: `python -m unittest`

## Your own scene

Save ASCII art as `scenes/<steam appid>.txt`, up to 320 columns by 88 rows. That is enough;
it sits at the bottom of the screen. For motion and colour, split it into layers:

    title: My scene
    game: Name shown in the settings app
    plants: 0.9                     seasonal plants from 90% of the height down
    particles: smoke@228,60         also: bubbles plankton embers spores dust meteor
    colors: a=#ff8800 b=#33aa55
    --- sky                         sun, moon and clouds are drawn here
    --- layer static r=50 c=0       r, c = top left corner
    (art)
    --- keys
    (same shape, one colour letter per character; with twice as many lines,
    they colour the upper and lower half of each character)
    --- layer sway r=40 c=20 amp=1.6 foliage=leaf
    ...

Kinds: `static`, `sway`, `bob`, `fly`, `scroll`, `flow`, `fall`, `shimmer`, `flicker`, `blink`.
Layer options: `glow` (light given off), `fill` (0 to 1, how solid), `mirror=1` (water).
Header options: `sky: off`, `season: off`, `birds: off`, `moons: own`, `back: #top #middle #horizon`.

## License

MIT, see [LICENSE](LICENSE). Game names belong to their owners; the scenes are original art.
