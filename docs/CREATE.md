# Make your own

From a first scene to a rare event of your own, and on to adding a setting to the program.
In the settings app, turn on **Create your own** (Scene page) for a page with the scene folder,
hiding and deleting scenes, and "Follow my games".

## 1. A first scene

A scene is a text file in `~/.local/share/cosmic-ext-raster/scenes/`. Save this as `first.txt`:

    title: My first scene
    stars: 200
    colors: a=#ff9a3c
    --- layer bob amp=2 period=6 r=60 c=150
     /\
    <  >
     \/
    --- keys
     aa
    a  a
     aa

Check it, look at it, then pick it on the Scene page:

```bash
cosmic-ext-raster --check ~/.local/share/cosmic-ext-raster/scenes/first.txt
cosmic-ext-raster --preview first.png --scene first
```

A changed file is reloaded within a few seconds. [examples/lake.txt](../examples/lake.txt) is a
complete scene to read, and [SCENES.md](SCENES.md) explains every header, movement and option.

- **Pixel style:** every scene also works as pixel art (`--set style=pixels`). For a finer version,
  put a second file with the same name in `scenes/pixels/`.
- **Painting instead of typing:** `art/paint.py` turns shapes and textures into a scene file;
  `art/milkyway.py` shows how.
- **Let an AI do it:** [AI_PROMPT.md](AI_PROMPT.md).
- **Galaxy effects:** a scene with a `spin` layer gets everything on the Milky Way page: the cursor
  effects, the background, variable stars and the rare events.

## 2. Your own rare events

Give any layer `every=` (minutes) and it is only there now and then, for `lasts=` seconds (30 if you
leave it out). The moment differs each time and goes by the clock on the wall. The layer's movement
starts when it appears, so a `fly` layer enters from the side:

    --- layer fly speed=6 every=90 lasts=80 r=12 c=0 glow=0.6
    <=o=>

Layers with the same `every` and `lasts` appear together, so one event can have several layers. See
it without waiting:

```bash
cosmic-ext-raster --preview event.mp4 --scene first --event own --seconds 10
```

The clip stretches or squeezes the whole event into its length.

The built-in comet, supernova and gravitational lens have their own intervals in `config.toml`
(`comet_minutes`, `supernova_minutes`, `lens_minutes`), and `--event comet` shows one.

## 3. Settings

Everything the app shows is in `~/.config/cosmic-ext-raster/config.toml`, and more: see
[config.example.toml](../config.example.toml). To try a value without saving it:

```bash
cosmic-ext-raster --preview out.png --set cursor_strength=80 --set animate_arms=true
```

## 4. Changing the program

Build and test with `cargo build --release` and `cargo test`. To run without installing, set
`RASTER_SCENES=$PWD/scenes`.

### Add a switch

1. `common/src/config.rs`: add it to `switches!`, off by default. A name starting with `animate_` or
   `deep_` is for things the painter's switch test cannot see in its test scene.
2. `settings/src/main.rs`: add it to a page as `("key", "Title", "Explanation")`. A test fails if a
   switch is missing or there twice.
3. `config.example.toml`: add a line.
4. Read it where you draw, usually `wallpaper/src/painter.rs`. If it changes what `World::new`
   prepares, add it to the world's `key` there, or it only takes effect later.

A number works the same way: field, default, `parse` and `apply` in `config.rs`, and a slider with
its own `Message` in the app.

### Add a built-in rare event

1. `wallpaper/src/world/extras.rs`: add a number beside `COMET`, its length to `LASTS`, and a
   function that draws it. `self.event(canvas, KIND)` says which time round it is and how far along.
2. `wallpaper/src/world/mod.rs`: call it in `frame`.
3. Add its switch and interval as above, and its name to `--event` in `wallpaper/src/preview.rs`.

The drawing code is in `wallpaper/src/world/`: `layers` draws scene files, `sky`, `weather`,
`seasons` and `particles` what surrounds them, `deep` the far background. Every frame is a function
of the time, so it can pause and resume anywhere.
