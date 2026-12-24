# Let an AI draw a wallpaper

Works with Claude Code or any other AI agent that can write files. It is best if it may also run
commands and look at pictures, because then it can check its own work.

1. Install the wallpaper and open a terminal in this project's folder. (No folder? Then give the AI
   [SCENES.md](SCENES.md) along with the prompt.)
2. Copy the prompt, and change the first line to what you want.
3. Choose the new scene in the settings app. A scene for a Steam game appears by itself when
   "Follow my games" is on.

## The prompt

```text
Make a live wallpaper of: <A GAME, or any idea: "a lighthouse in a storm", "my cat as an astronaut">

It is for cosmic-ext-ascii-wallpaper, which draws animated scenes from coloured ASCII text files.

First read docs/SCENES.md: it explains the file format, every kind of movement and every option.
Look at one or two files in scenes/ as well, but only at the first 150 characters of each line.

Where to save it: ~/.local/share/cosmic-ext-ascii-wallpaper/scenes/NAME.txt
- For a Steam game NAME is its app id. Find it in the address of its store page, or in
  steamapps/appmanifest_<id>.acf on this computer. Do not guess it. Add a "game:" header.
- For anything else NAME is a short word in small letters.

What makes a good scene:
- One clear idea that is recognised at a glance, with a big main subject. Draw original art that
  captures the mood, places and colours of the theme. Do not copy screenshots or artwork.
- Depth: a background (own colours with "back:", or the sky), something far away, the main subject,
  and something close at the bottom.
- The clock covers columns 85 to 235, rows 23 to 50, and the panels cover columns 4 to 96 and 224 to
  316, rows 67 to 81. Keep important things out of there. Fill the whole width of 320 columns and
  the lowest rows, so there are no empty corners.
- 6 to 12 colours that belong together, each with a darker and a lighter shade, and an "accent:".
- Light from one side. Dense characters (@8&%#) are bright, thin ones (.,:') are dark.
- At least five things that move, slowly and at different speeds: something in the distance, something
  that crosses the screen, lights that pulse or flicker, and particles. Give them different "phase"
  values. It is a wallpaper: calm, never hectic.
- Everything that does not move belongs in "static" layers, the ones at the back first.

How to work:
- 320 x 88 characters with a matching grid of colours are easy to get wrong by hand. If you can run
  commands, write a small program that draws the scene and writes the file. In this project's folder
  the toolkit art/paint.py does that for you (it needs python-numpy and python-pillow): it paints on
  960 x 528 pixels, turns them into characters, and has trees, mountains, water, glow and moving
  parts. It saves two files: a fine one for characters, and one in "pixels/" for the pixel style.
  Check both. art/themes.py shows how it is used.
  Put your program in a folder of your own and start it like this:
      export SCENE_FOLDER=~/.local/share/cosmic-ext-ascii-wallpaper/scenes
      PYTHONPATH=art python my_scene.py
  The smallest program:
      from paint import H, W, Scene
      s = Scene(1)                                     # 1 = seed for the random textures
      s.land(s.line(400, 20), (90, 140, 80), (30, 60, 40))
      with s.move("bob", amp=2, period=7, glow=0.4):   # a kind of movement and its options
          s.ball(480, 330, 40, (255, 150, 60))
      s.save("NAME", title="My scene", accent="#ff9a3c")
- Without a way to run commands, write the file directly: use many small layers, each with its own
  r= and c=, rather than one huge one, and count the columns of every line.

Check your work:
1. cosmic-ext-ascii-wallpaper --check FILE          fix everything it reports
2. cosmic-ext-ascii-wallpaper --preview /tmp/scene.png --scene FILE --sample
   Look at the picture. Is the idea clear? Is anything empty, cut off, hidden or hard to see?
3. Draw it again with --at 23 and --at 40 to see the movement, and with --hour 23 for the night.
4. Draw it with --set style=pixels too: people can choose between characters and pixel art.
5. Improve what you do not like and repeat, at least twice.

At the end tell me the path of the file, and how to select it.
```

## Ideas for changes

- "Make it calmer: half the speed, and fewer particles."
- "Same scene, but in winter with northern lights."
- "Use the colours of my theme: #1a1b26, #7aa2f7, #bb9af7."
