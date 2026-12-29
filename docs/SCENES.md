# Scene files

A scene is one text file. Save it as

    ~/.local/share/cosmic-ext-raster/scenes/NAME.txt

and pick it in the settings app. When `NAME` is a Steam app id (the number in the address of the
game's store page), the scene also shows up by itself while "Follow my games" is on. The wallpaper
reloads a changed file within a few seconds.

    cosmic-ext-raster --check FILE                      mistakes, with line numbers
    cosmic-ext-raster --preview out.png --scene FILE    a picture of it
    cosmic-ext-raster --preview out.mp4 --scene FILE    a clip (needs ffmpeg)

## The grid

320 columns (0 to 319) by 88 rows (0 to 87), row 0 at the top. A character is twice as high as wide,
so a circle is twice as many columns wide as it is rows high. Only plain ASCII from space to `~`.

A finer grid is possible: `cols: 480` in the header gives 480 columns by 132 rows, `cols: 640` gives
640 by 176. On a 1920 pixel wide screen a character is then 4 or 3 pixels wide instead of 6. 4 is the
least that can still be told apart, so 480 is right for characters and 640 for the pixel style. The
bundled scenes come in both; the one for pixels is in a folder `pixels` beside the other, with the
same name. By hand, 320 is plenty. `r`, `c`, distances and speeds of layers count in the scene's own
characters; the place of `smoke@column,row` always counts on the usual grid of 320 by 88.

These parts are covered: the clock, unless it was moved, by columns 85 to 235, rows 23 to 50; the panels by columns 4 to 96
and 224 to 316, rows 67 to 81 (from row 55 with all metrics on). Put the important things between
them and at the sides.

## A complete example

    title: Little campfire
    colors: a=#2c5f3a b=#6b4a2f c=#ff9a3c d=#ffe070
    stars: 200
    particles: smoke@161,76
    --- layer sway r=70 c=120 amp=1.4 foliage=pine
       /\
      /##\
     /####\
       ||
    --- keys
       aa
      aaaa
     aaaaaa
       bb
    --- layer static n=2 i=0 fps=5 r=79 c=159 glow=0.9
     ,)
    ((
    --- keys
     dc
    cc
    --- layer static n=2 i=1 fps=5 r=79 c=159 glow=0.9
     (,
     ))
    --- keys
     cd
     cc

A file with nothing but ASCII art works too: it is put at the bottom, in the middle.

## Header

One `key: value` per line, before the first `---`. All are optional.

| Key | Meaning |
|---|---|
| `cols` | Width of the grid, 160 to 960; 320 if it is not there |
| `title` | Name in the settings app |
| `game` | Name of the game, if the scene is for one |
| `author` | You |
| `colors` | Colours for the keys: `a=#ff8800 b=#33aa55`. A key is any one character except space, `-` and `=` |
| `back` | Own background: three colours for top, middle and horizon, `#102030 #203040 #405060` |
| `accent` | Colour of the clock and the panel frames |
| `sky: off` | No sun, moon, clouds, rain or snow: for space, caves, indoors, under water. Use it with `back` |
| `tint: off` | Colours stay the same day and night, in any weather |
| `tint: weather` | Only bad weather darkens the colours: for scenes with own `when=` layers |
| `season: off` | No leaves, flowers or snow on the ground |
| `birds: off` | No birds |
| `clouds: own` | The scene draws its own clouds; others come only when the sky is covered |
| `moons: own` | The scene draws its own sun or moon |
| `stars` | Number of twinkling stars, always there: `stars: 300` |
| `plants` | Seasonal plants from this height down, `0.9` is the lowest tenth |
| `particles` | Any of `smoke@column,row` `bubbles` `plankton` `embers` `spores` `dust` `meteor` `rain` `snow` |

## Layers

`--- layer KIND option=value ...`, then the art. Later layers cover earlier ones. Spaces are holes.
`--- sky` puts sun, moon, clouds and stars at that point: in front of the layers above it in the
file, behind the ones below it. Without it they are behind everything.

After the art, `--- keys` gives the colours, in the same shape as the art, with a colour key in
place of each character. With twice as many lines, lines 1 and 2 colour the upper and lower half of
the first row, and so on. That doubles the resolution of the picture.

| Kind | What it does | Options (usual value) |
|---|---|---|
| `static` | Stands still. The cheapest: use it for everything that does not move | |
| `sway` | Bends in the wind; the top moves most, the lowest row not at all | `amp` 1.6, `wave` 0.02 |
| `bob` | Up and down | `amp` 1, `period` 6 |
| `orbit` | Around an ellipse | `rx` 12, `ry` 4, `period` 40 |
| `fly` | Across the screen and round again; negative = to the left | `speed` 8, `gap` 40, `bob` 0, `wiggle` 0, `wave` 0.15 |
| `drop` | From top to bottom; negative = upwards | `speed` 6, `gap` 10, `bob` 0 |
| `scroll` | Moves sideways and wraps around: for bands 320 columns wide | `speed` 4 |
| `flow` | The pattern runs sideways inside the shape: water, screens | `speed` 3 |
| `fall` | The pattern runs down inside the shape: waterfalls, lava, code | `speed` 14 |
| `swirl` | Light turns around a point: galaxies, portals, sun rays | `cx`, `cy` (middle), `squash` 1, `arms` 3, `twist` 3, `speed` 1 |
| `spin` | A shining disc that turns in perspective: galaxies. The art is the disc as it looks at the start, around the middle of the art. It adds its light to what is behind; black is clear. With `fill=0` each cell is a single star | `cx`, `cy` (where the middle is shown), `period` 300 seconds per turn (negative = the other way), `squash` 1 (height by width), `tilt` 0 degrees |
| `shimmer` | Waves of light: northern lights, crystals, neon | `speed` 1, `amp` 0, `fill` 0.4 |
| `pulse` | Slowly brighter and darker | `period` 4, `amp` 0.5 |
| `flicker` | Uneasy light: fire, old lamps | |
| `blink` | Off for `off` seconds in every `period` | `period` 6, `off` 0.3 |
| `type` | Characters appear one by one, then stay for `hold` seconds | `speed` 20, `hold` 8, `line` (rows per line of writing, for painted letters) |

Options for every kind:

| Option | Meaning |
|---|---|
| `r`, `c` | Row and column of the top left corner |
| `glow` | Light given off, 0 to about 1.5 |
| `fill` | How solid the cells are: 1 = solid, 0 = only the characters, between = see-through |
| `phase` | A number that shifts the movement, so that equal things do not move together |
| `mirror=1` | The layer is water and mirrors what is above it |
| `n`, `i`, `fps` | One of `n` pictures shown in turn; `i` counts from 0. Moving figures also need the same `x` and `span` (left edge and width) in all pictures |
| `foliage=leaf`, `foliage=pine` | A tree: changes with the seasons. Brown cells are its trunk |
| `cover=off` | No snow or leaves on this layer |
| `every`, `lasts` | A rare event: there only every so many minutes, for `lasts` seconds (30). See [CREATE.md](CREATE.md) |
| `when=day`, `when=twilight`, `when=night` | Only shown then; twilight is dawn and dusk. `when=dark` is both of the last two |

In the pixel style (`style = "pixels"`) every scene is drawn as squares, two per character, in the
colours of its keys; nothing has to be changed for it. Characters in `static` and `type` layers with
`fill=0` are taken for writing and stay readable. Look at your scene both ways:
`--preview out.png --scene FILE --set style=pixels`.

Speeds are in characters per second. `r` and `c` may lie outside the grid only for `fly` and `drop`.

Two things that surprise people:

- Yellow that is brighter than red 240 and green 200 with blue below 140, such as `#ffde70`, counts as
  a lit window: it shines at night by itself. Take a paler yellow if you do not want that.
- The colour behind a character is a darker copy of its colour. Dense characters (`@8&%#`) look
  bright, thin ones (`.',:`) look dark.

## Painting instead of typing

The bundled scene is painted with Python: `art/paint.py` has shapes, textures, trees and moving
parts, and turns the painting into a scene file. See `art/milkyway.py`.
