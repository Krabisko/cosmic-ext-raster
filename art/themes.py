"""Scenes that belong to no game: cyberpunk, cosmic, cosmos, arch, pop and milkyway. Drawn by make_scenes.py."""
import math
import re

import numpy as np
from PIL import Image

from paint import H, W, XX, YY, Scene, curve, dim, mix

X = np.arange(W)

# Letters for signs as lines on a grid 4 wide and 6 high.
STROKES = {
    "A": ("0,6 0,2 2,0 4,2 4,6", "0,4 4,4"), "B": ("0,0 3,0 4,1 4,2 3,3 0,3", "3,3 4,4 4,5 3,6 0,6 0,0"), "C": ("4,1 3,0 1,0 0,1 0,5 1,6 3,6 4,5",),
    "D": ("0,0 3,0 4,1 4,5 3,6 0,6 0,0",), "E": ("4,0 0,0 0,6 4,6", "0,3 3,3"), "H": ("0,0 0,6", "4,0 4,6", "0,3 4,3"), "I": ("2,0 2,6",),
    "M": ("0,6 0,0 2,3 4,0 4,6",), "N": ("0,6 0,0 4,6 4,0",), "O": ("1,0 3,0 4,1 4,5 3,6 1,6 0,5 0,1 1,0",), "P": ("0,6 0,0 3,0 4,1 4,2 3,3 0,3",),
    "R": ("0,6 0,0 3,0 4,1 4,2 3,3 0,3", "2,3 4,6"), "S": ("4,1 3,0 1,0 0,1 0,2 1,3 3,3 4,4 4,5 3,6 1,6 0,5",), "T": ("0,0 4,0", "2,0 2,6"),
    "Y": ("0,0 2,3 4,0", "2,3 2,6"), "2": ("0,1 1,0 3,0 4,1 4,2 0,6 4,6",), "4": ("3,6 3,0 0,4 4,4",), "!": ("2,0 2,4", "2,6 2,6.2"), "_": ("0,6 4,6",),
}


def letters(s, x, y, text, size, color, width=4, gap=0.45, lean=0.0):
    """Write a sign; `size` is the height in pixels."""
    k = size / 6
    for ch in text:
        for part in STROKES.get(ch, ()):
            pts = [tuple(map(float, p.split(","))) for p in part.split()]
            pts = [(x + a * k + (6 - b) * k * lean, y + b * k) for a, b in pts]
            s.stroke(pts, color, width)
            for px, py in pts:
                s.oval(px, py, width / 2 - 0.5, width / 2 - 0.5, color)
        x += k * (2.4 if ch in "I!" else 4) + size * gap


def outline(path, scale, dx, dy, steps=14):
    """Points along an SVG path with m, l, h, v, c and z."""
    words = re.findall(r"[a-zA-Z]|-?\d*\.?\d+(?:e-?\d+)?", path)
    pts, at, i, cmd = [], np.zeros(2), 0, ""
    while i < len(words):
        if words[i].isalpha():
            cmd, i = words[i], i + 1
            continue
        n = {"m": 2, "l": 2, "h": 1, "v": 1, "c": 6}[cmd]
        v = [float(w) for w in words[i:i + n]]
        i += n
        if cmd == "c":
            a, b, c = (at + np.array(v[k:k + 2]) for k in (0, 2, 4))
            for t in np.linspace(0, 1, steps)[1:]:
                pts.append(at * (1 - t)**3 + 3 * a * t * (1 - t)**2 + 3 * b * t * t * (1 - t) + c * t**3)
            at = c
        else:
            at = at + np.array({"h": (v[0], 0), "v": (0, v[0])}.get(cmd, v[:2]))
            pts.append(at)
    return [(x * scale + dx, y * scale + dy) for x, y in pts]


ARCH_LOGO = ("m127.98 12.07c-10.316 25.309-16.543 41.855-28.031 66.41 7.043 7.4609 15.691 16.156 29.734 25.977-15.098-6.207-25.395-12.445-33.094-18.918"
             "-14.703 30.68-37.742 74.391-84.492 158.39 36.746-21.219 65.23-34.293 91.773-39.289-1.1406-4.8945-1.7852-10.195-1.7422-15.734l0.042969-1.1719"
             "c0.58203-23.551 12.828-41.645 27.336-40.418 14.508 1.2266 25.781 21.316 25.199 44.867-0.10938 4.4219-0.60938 8.6914-1.4805 12.641"
             " 26.258 5.1328 54.438 18.18 90.684 39.105-7.1484-13.156-13.527-25.016-19.621-36.316-9.5938-7.4336-19.605-17.117-40.023-27.594"
             " 14.035 3.6406 24.082 7.8516 31.914 12.555-61.941-115.32-66.957-130.66-88.199-180.5")


def ring(cx, cy, rx, ry, inner):
    """Mask of an elliptic ring, soft at both edges."""
    d = np.hypot((XX - cx) / rx, (YY - cy) / ry)
    return np.clip((1 - d) * 12, 0, 1) * np.clip((d - inner) * 12, 0, 1), d


def haze(s, back, clouds):
    """Sky with coloured gas in it. Half see-through paint would get hard edges as text, so the whole sky is painted.

    back: the three colours of the `back` header. clouds: pairs of a colour and an amount per pixel."""
    stops = np.array([[int(c[i:i + 2], 16) for i in (1, 3, 5)] for c in back.split()], float)
    sky = np.stack([np.interp(YY[:, 0] / H, (0, 0.38, 0.74), stops[:, k]) for k in range(3)], -1)[:, None, :] * 1.35
    for color, amount in clouds:
        sky = sky + np.array(color, float) * np.clip(amount, 0, 1)[..., None]
    s.paint(np.ones((H, W)), sky)


# --------------------------------------------------------------------------------------------

def cyberpunk():
    """A rainy street between neon towers."""
    s = Scene(2077)
    pink, cyan, violet, amber, lime = (255, 60, 170), (60, 230, 255), (150, 90, 255), (255, 176, 60), (120, 255, 150)
    # a huge striped sun behind the city
    d = np.hypot(XX - 480, YY - 236)
    bars = (YY < 196) | ((YY - 196) % 17 > 2 + (YY - 196) / 17)
    f = np.clip((YY - 90) / 290, 0, 1)[..., None]
    s.paint((d < 150) & bars, np.array((214, 92, 96)) * (1 - f) + np.array((190, 16, 120)) * f)
    # hazy far towers
    for x in range(-8, W, 26):
        h = s.rng.randrange(90, 250) * (0.75 if 300 < x < 660 else 1.0)
        w = s.rng.randrange(18, 30)
        s.rect(x, 430 - h, w, h, (62, 26, 96), (120, 36, 120))
        if s.rng.random() < 0.5:
            s.rect(x + w / 2, 408 - h, 2, 24, (96, 40, 126))
        for _ in range(int(h / 14)):
            s.rect(x + s.rng.randrange(2, w - 4), 434 - s.rng.randrange(10, int(h)), 3, 3, s.rng.choice(((190, 90, 200), (110, 150, 230))))
    with s.move("fly", speed=-4, gap=60, bob=1.2, glow=0.5):  # advertising airship
        s.oval(790, 72, 84, 26, (70, 44, 110))
        s.rect(728, 58, 124, 28, (24, 16, 48))
        s.rect(776, 97, 30, 8, (46, 30, 80))
        s.poly([(860, 72), (896, 50), (888, 72), (896, 94)], (96, 54, 140))
        letters(s, 736, 62, "COSMIC", 20, cyan, 3, 0.36)

    def tower(x, w, top, tone, light, base=448):
        s.rect(x, top, w, base - top, tone, dim(tone, 0.5))
        s.rect(x + w - 6, top, 6, base - top, dim(tone, 0.45))
        s.rect(x - 3, top - 4, w + 6, 6, dim(tone, 1.7))
        for y in range(top + 10, base - 12, 12):
            for wx in range(x + 6, x + w - 10, 10):
                roll = s.rng.random()
                if roll < 0.52:
                    c = light if roll < 0.30 else s.rng.choice(((255, 214, 120), (200, 120, 255), (90, 190, 235)))
                    s.rect(wx, y, 6, 6, dim(c, s.rng.uniform(0.55, 1.0)) if c[0] < 250 else c)
                else:
                    s.rect(wx, y, 6, 6, dim(tone, 0.62))
    tower(-10, 96, 60, (44, 28, 84), (80, 170, 230))
    tower(196, 62, 150, (52, 30, 92), (220, 90, 190))
    tower(96, 90, 104, (36, 30, 78), (230, 110, 200))
    tower(884, 90, 44, (46, 26, 86), (230, 110, 200))
    tower(704, 60, 160, (50, 32, 96), (90, 190, 235))
    tower(780, 92, 118, (34, 28, 76), (80, 170, 230))
    for x, top in ((38, 60), (141, 104), (930, 44), (826, 118)):  # masts
        s.rect(x, top - 44, 3, 44, (90, 70, 140))
        s.rect(x - 7, top - 26, 17, 2, (90, 70, 140))
        with s.move("blink", period=2.2, off=1.0, glow=1.4):
            s.oval(x + 1, top - 46, 4, 4, (255, 60, 70))
    # searchlights
    for x, lean in ((141, 90), (826, -80)):
        with s.move("shimmer", speed=0.8, amp=0, fill=0.13, glow=0.05):
            s.poly([(x - 2, 60), (x + 4, 60), (x + lean + 40, 0), (x + lean - 30, 0)], (150, 170, 255))

    # signs on the towers
    def upright(x, y, text, color, kind="flicker", **more):
        h = len(text) * 32 + 8
        s.rect(x - 7, y - 6, 32, h, (18, 12, 36))
        with s.move(kind, glow=0.95, **more):
            for i, ch in enumerate(text):
                letters(s, x, y + i * 32, ch, 24, color, 4)
            s.rect(x - 7, y - 6, 32, 2, color)
            s.rect(x - 7, y + h - 8, 32, 2, color)
    upright(176, 160, "RAMEN", pink)
    upright(762, 150, "COSMIC", cyan, "pulse", period=5, amp=0.45)
    upright(60, 236, "BAR", lime, "blink", period=7, off=0.35)
    upright(900, 210, "BYTE", amber)
    # a screen with a running picture
    s.rect(102, 122, 60, 78, (14, 10, 34))
    with s.move("fall", speed=9, glow=0.5):
        for y in range(125, 197, 6):
            s.rect(105, y, 54, 6, mix(cyan, violet, (y - 125) / 72) if (y // 6) % 4 else (250, 250, 255))
    with s.move("static", glow=0.2):
        s.oval(132, 160, 17, 20, (30, 12, 60))
        s.rect(119, 154, 26, 6, pink)
    s.rect(800, 138, 56, 26, (14, 10, 34))
    with s.move("flow", speed=12, glow=0.6):
        for x in range(803, 853, 3):
            h = 10 + 7 * math.sin(x * 0.31) + 4 * math.sin(x * 0.9)
            s.rect(x, 161 - h, 3, h, mix(pink, amber, h / 21))

    # raised railway with a train
    s.rect(0, 352, W, 8, (74, 48, 118), (36, 24, 66))
    for x in range(30, W, 128):
        s.poly([(x - 5, 360), (x + 5, 360), (x + 9, 446), (x - 9, 446)], (52, 34, 90), (28, 18, 54))
    with s.move("shimmer", speed=6, amp=0, fill=1, glow=0.5):
        s.rect(0, 361, W, 3, violet)
    with s.move("fly", speed=34, gap=520, bob=0, glow=0.22):
        s.poly([(330, 352), (330, 326), (610, 326), (640, 340), (644, 352)], (190, 200, 235), (90, 84, 150))
        for x in range(338, 606, 24):
            s.rect(x, 331, 17, 9, (255, 226, 130))
        s.rect(330, 345, 312, 3, cyan)

    # wet street that mirrors everything
    s.rect(0, 440, W, 8, (58, 44, 92), (34, 24, 60))
    with s.move("flow", speed=1.4, mirror=1):
        s.poly([(0, 448), (W, 448), (W, H), (0, H)], (44, 26, 78), (14, 8, 34))
        for _ in range(70):
            x, y = s.rng.randrange(W), s.rng.randrange(454, 524)
            s.stroke([(x, y), (x + s.rng.randrange(12, 60), y)], s.rng.choice((pink, cyan, violet)), 2)

    # noodle stall
    s.rect(392, 398, 176, 52, (70, 34, 60), (40, 20, 44))
    s.rect(400, 392, 160, 24, (255, 224, 130), (255, 150, 80))
    for x in (424, 470, 520):  # guests and cook
        s.oval(x, 402, 6, 7, (60, 30, 50))
        s.rect(x - 8, 407, 16, 10, (60, 30, 50))
    s.rect(392, 414, 176, 5, (150, 80, 70))
    s.poly([(378, 396), (392, 368), (568, 368), (582, 396)], (220, 46, 96), (130, 24, 80))
    for x in range(386, 580, 24):
        s.poly([(x - 4, 394), (x + 10, 394), (x + 3, 402)], (250, 210, 220))
    for x in (404, 556):
        with s.move("sway", amp=0.7, glow=0.9):
            s.oval(x, 408, 7, 9, (255, 120, 60))
            s.rect(x - 1, 394, 2, 6, (120, 50, 50))
    with s.move("pulse", period=3, amp=0.35, glow=0.8):
        letters(s, 434, 373, "RAMEN", 18, (255, 236, 190), 3, 0.36)
    for x in (430, 450, 500, 530):
        s.rect(x, 436, 3, 14, (120, 90, 130))
        s.rect(x - 5, 433, 13, 4, (170, 80, 120))
    # lamps
    for x in (330, 628):
        s.rect(x, 372, 4, 76, (60, 50, 100))
        with s.move("flicker", glow=0.8):
            s.oval(x + 2, 368, 8, 6, (170, 240, 255))

    # walker with a lit umbrella
    def walker(k):
        x, y = 660, 456
        for side in (-1, 1):
            s.stroke([(x, y - 20), (x + side * (3 + 4 * k), y)], (26, 20, 46), 4)
        s.poly([(x - 8, y - 18), (x - 5, y - 42), (x + 5, y - 42), (x + 9, y - 18)], (40, 32, 74))
        s.oval(x, y - 47, 5, 5, (190, 140, 140))
        s.stroke([(x + 5, y - 36), (x + 8, y - 66)], (150, 150, 190), 2)
        s.poly([(x - 18, y - 58), (x - 8, y - 70), (x + 8, y - 75), (x + 24, y - 70), (x + 34, y - 58)], (70, 236, 255), (120, 90, 255))
    s.frames(3, [lambda k=k: walker(k) for k in (0, 1)], kind="fly", speed=-2.6, gap=40, bob=0, glow=0.12)

    # hologram fish between the towers
    with s.move("fly", speed=5, gap=30, bob=2, wiggle=1.6, wave=0.09, fill=0.45, glow=0.55):
        body = curve([(330, 116), (370, 98), (430, 100), (480, 112), (520, 118)], 40)
        under = curve([(520, 122), (480, 128), (430, 134), (370, 132), (330, 116)], 40)
        s.poly([*body, *under], (255, 120, 190), (120, 200, 255))
        s.poly([(516, 120), (560, 96), (548, 120), (560, 146)], (150, 220, 255))
        s.poly([(400, 100), (430, 80), (452, 102)], (255, 170, 220))
        s.poly([(400, 132), (424, 152), (440, 132)], (150, 220, 255))
        for x, y in ((372, 112), (410, 118), (450, 114), (486, 120)):
            s.oval(x, y, 11, 6, (255, 240, 250))
        s.oval(346, 112, 3, 3, (30, 20, 60))

    # flying cars
    for x, y, speed, c in ((120, 212, 17, cyan), (520, 178, -21, pink), (760, 306, 26, amber), (300, 318, -15, lime), (620, 60, 12, violet)):
        way = 1 if speed > 0 else -1
        with s.move("fly", speed=speed, gap=90, bob=0.8, glow=0.75):
            s.stroke([(x - way * 60, y + 1), (x - way * 20, y + 1)], dim(c, 0.8), 3)
            s.poly([(x - 22, y), (x - 14, y - 9), (x + 10, y - 9), (x + 24, y), (x + 18, y + 6), (x - 18, y + 6)], (90, 80, 140), (40, 34, 80))
            s.poly([(x - 9, y - 7), (x + 8, y - 7), (x + 13, y - 1), (x - 11, y - 1)], (170, 240, 255))
            s.rect(x - 14, y + 6, 30, 3, c)
            s.oval(x + way * 24, y + 1, 4, 3, (255, 250, 215))
    s.save("cyberpunk", title="Neon rain", sky="off", tint="off", season="off", stars=60, accent="#ff4fb8",
           back="#070418 #1b0a3a #5c1656", particles="smoke@148,64 rain")


# --------------------------------------------------------------------------------------------

def cosmic():
    """The COSMIC desktop in orbit: tiled windows, panel and dock above a planet."""
    s = Scene(76)
    teal, orange, pane, bar, line = (99, 208, 223), (255, 173, 0), (27, 32, 44), (44, 52, 70), (72, 84, 110)
    back = "#070a16 #0e1830 #1a3350"
    spot = lambda x, y, r: np.clip(1 - np.hypot(XX - x, YY - y) / r, 0, 1) ** 1.6 * (0.2 + 0.7 * s.field(90, 60, 4))
    haze(s, back, (((40, 120, 150), spot(150, 130, 400)), ((170, 84, 36), spot(830, 170, 380)), ((80, 60, 170), spot(480, 40, 340))))
    s.sky()
    # planet with an atmosphere
    cx, cy, r = 480, 1330, 900
    far = np.hypot(XX - cx, YY - cy)
    s.paint(np.clip(1 - np.abs(far - r) / 34, 0, 1) ** 2 * 0.8, (120, 230, 245))
    bands = s.field(150, 12, 3)
    land = s.field(60, 22, 3)
    light = np.clip(1.15 - np.abs(XX - 480) / 900 - (YY - 430) / 210, 0.2, 1.2)
    tone = np.where((land > 0.53)[..., None], np.array((236, 150, 70)), np.array((36, 130, 160))) * (0.7 + 0.6 * bands)[..., None]
    s.paint(far < r, tone * light[..., None])
    clouds = s.field(90, 9, 3)
    s.paint((far < r - 4) * np.clip((clouds - 0.56) * 6, 0, 0.75), (225, 240, 250))
    with s.move("shimmer", speed=1.6, amp=0, fill=0.55, glow=0.35):
        s.paint(np.abs(far - r) < 3, (170, 245, 255))
    with s.move("blink", period=9, off=0.4, glow=0.7):  # cities
        for x in (330, 352, 366, 590, 612, 640, 655):
            s.oval(x, cy - math.sqrt((r - 26)**2 - (x - cx)**2) + s.rng.randrange(0, 12), 2, 2, (255, 226, 130))

    # wordmark
    with s.move("pulse", period=7, amp=0.3, glow=0.6):
        for i, ch in enumerate("COSMIC"):
            letters(s, 322 + i * 56 - (14 if i == 5 else 0) + (-6 if i == 4 else 0), 62, ch, 40, mix(teal, orange, i / 5), 8)

    def window(x, y, w, h, active=False):
        s.rect(x - 2, y - 2, w + 4, h + 4, teal if active else line)
        s.rect(x, y, w, h, pane, dim(pane, 0.7))
        s.rect(x, y, w, 12, bar)
        for i, c in enumerate(((150, 160, 185), (150, 160, 185), (235, 110, 100))):
            s.oval(x + w - 27 + i * 10, y + 6, 3, 3, c)

    # terminal
    x, y = 26, 44
    with s.move("static", glow=0.05):
        window(x, y, 200, 118, True)
    s.text(x + 6, y + 4, "Terminal", (215, 225, 240))
    s.text(x + 9, y + 18, ["~ > cargo build --release", "  Compiling libcosmic", "  Compiling cosmic-comp", "   Finished in 42.0s", "",
                           "~ > echo $XDG_CURRENT_DESKTOP", "COSMIC", "", "~ > uptime --in-orbit", "up 1138 days, 4 users", "~ > _"],
           (130, 235, 200), "type", speed=16, hold=14, glow=0.12)
    # settings with switches
    x, y = 26, 178
    window(x, y, 200, 104)
    s.text(x + 6, y + 4, "Settings", (215, 225, 240))
    for i, (name, on) in enumerate((("Auto tiling", 1), ("Active hint", 1), ("Dark style", 1), ("Bubbles", 0))):
        yy = y + 24 + i * 19
        s.rect(x + 8, yy - 4, 184, 15, (38, 45, 62))
        s.text(x + 15, yy + 1, name, (205, 214, 232))
        s.rect(x + 160, yy - 2, 26, 10, teal if on else (84, 92, 112))
        s.oval(x + (180 if on else 166), yy + 3, 5, 5, (250, 252, 255))
    # files
    x, y = 734, 44
    window(x, y, 200, 118)
    s.text(x + 6, y + 4, "Files", (215, 225, 240))
    s.rect(x, y + 12, 46, 106, (34, 40, 56))
    for i in range(6):
        s.rect(x + 7, y + 22 + i * 14, 32, 5, teal if i == 1 else (92, 104, 130))
    for i in range(8):
        fx, fy = x + 58 + i % 4 * 36, y + 26 + i // 4 * 46
        s.rect(fx, fy - 4, 12, 6, dim(teal, 0.8))
        s.rect(fx, fy, 26, 20, teal if i != 5 else orange, dim(teal if i != 5 else orange, 0.6))
        s.rect(fx + 3, fy + 26, 20, 3, (150, 160, 185))
    # load graph
    x, y = 734, 178
    window(x, y, 200, 104)
    s.text(x + 6, y + 4, "Observatory", (215, 225, 240))
    with s.move("flow", speed=7, glow=0.3):
        for i in range(62):
            v = 30 + 17 * math.sin(i * 0.41) + 11 * math.sin(i * 1.13 + 1)
            s.rect(x + 7 + i * 3, y + 96 - v, 3, v, mix(teal, orange, min(v / 60, 1)))
    s.text(x + 12, y + 20, "CPU  GPU  RAM", (170, 182, 208))

    # dock floating over the horizon; its icons hop now and then
    with s.move("bob", amp=0.6, period=9):
        s.rect(336, 404, 288, 42, (60, 72, 98))
        s.rect(338, 406, 284, 38, (30, 36, 52), (24, 28, 42))
    icons = (teal, orange, (120, 130, 240), (235, 95, 100), (110, 205, 130), (200, 120, 230), (240, 240, 245))
    for i, c in enumerate(icons):
        ix = 350 + i * 38
        with s.move("bob", amp=1.1, period=5.0 + i * 0.7, glow=0.12):
            s.rect(ix, 412, 26, 25, c, dim(c, 0.6))
            s.rect(ix + 7, 419, 12, 3, (255, 255, 255))
            s.rect(ix + 7, 425, 8, 3, (255, 255, 255))
        if i in (0, 1, 4):
            s.rect(ix + 9, 440, 8, 2, teal)

    # rocket and an astronaut on a line
    with s.move("fly", speed=9, gap=200, bob=3, glow=0.3):
        s.poly([(90, 342), (150, 326), (186, 336), (150, 350), (96, 352)], (244, 246, 250), (150, 160, 190))
        s.poly([(150, 326), (186, 336), (152, 340)], orange)
        s.oval(140, 336, 5, 5, teal)
        s.poly([(98, 340), (82, 326), (112, 336)], orange)
        s.poly([(98, 350), (84, 364), (114, 351)], orange)
        s.poly([(90, 342), (58, 347), (94, 352)], (255, 214, 120))
    with s.move("orbit", rx=9, ry=3, period=26):
        x, y = 636, 346
        s.stroke(curve([(x - 6, y + 6), (x - 40, y + 26), (x - 74, y + 10), (x - 100, y + 40)], 24), (180, 190, 210), 2)
        s.ball(x, y - 12, 13, (240, 244, 250))
        s.oval(x + 3, y - 12, 8, 7, (30, 44, 70))
        s.oval(x + 5, y - 14, 3, 2, orange)
        s.rect(x - 10, y, 20, 20, (232, 238, 246), (160, 170, 194))
        s.rect(x - 4, y + 5, 8, 5, teal)
        s.tube([(x - 9, y + 4), (x - 21, y + 12)], 7, (224, 230, 240))
        s.tube([(x + 9, y + 4), (x + 22, y - 6)], 7, (224, 230, 240))
        s.tube([(x - 5, y + 20), (x - 9, y + 34)], 8, (224, 230, 240))
        s.tube([(x + 5, y + 20), (x + 11, y + 33)], 8, (224, 230, 240))
    s.save("cosmic", title="COSMIC desktop in orbit", sky="off", tint="off", season="off", stars=330, accent="#63d0df", back=back)


# --------------------------------------------------------------------------------------------

def cosmos():
    """A black hole over a moon base."""
    s = Scene(42)
    # clouds of gas
    back = "#020208 #060718 #0c0a22"
    a, b, fine = s.field(210, 130, 4), s.field(150, 100, 4), s.field(34, 24, 3)
    down = np.exp(-(((YY - 40 - XX * 0.36) / 150) ** 2))
    up = np.exp(-(((YY - 350 + XX * 0.34) / 130) ** 2))
    thick = lambda f, low: np.clip((f - low) * 2.6, 0, 1) * (0.1 + 0.8 * fine)
    haze(s, back, (((150, 50, 190), down * thick(a, 0.34)), ((30, 130, 200), down * thick(b, 0.42)), ((210, 60, 100), up * thick(b, 0.36)), ((90, 50, 190), up * thick(a, 0.4))))
    s.sky()
    # spiral galaxy
    gx, gy = 852, 92
    turn = np.arctan2((YY - gy) / 0.55, XX - gx)
    far = np.hypot(XX - gx, (YY - gy) / 0.55)
    arms = 0.5 + 0.5 * np.cos(2 * turn - 3.2 * np.log(np.maximum(far, 4)))
    glow = np.exp(-far / 34) + arms * np.exp(-far / 46) * 0.9
    with s.move("swirl", cx=round(gx / 3, 1), cy=round(gy / 6, 1), squash=0.55, arms=2, twist=3.2, speed=0.45, glow=0.35):
        rgb = np.array((255, 226, 200)) * np.clip(1 - far / 60, 0, 1)[..., None] + np.array((120, 130, 255)) * np.clip(far / 60, 0, 1)[..., None]
        s.paint((glow > 0.24) & (far < 96), rgb * np.clip(glow * 1.5, 0.25, 1.1)[..., None])

    # black hole: bent light behind, dark ball, disc in front
    hx, hy, hot, warm, red = 480, 226, np.array((255, 246, 220)), np.array((255, 170, 70)), np.array((190, 50, 40))

    def fire(d, inner):
        f = np.clip((d - inner) / (1 - inner), 0, 1)[..., None]
        return np.where(f < 0.35, hot + (warm - hot) * f / 0.35, warm + (red - warm) * (f - 0.35) / 0.65)
    place = dict(cx=hx / 3, cy=round(hy / 6, 1), arms=3)
    mask, d = ring(hx, hy, 430, 124, 0.55)
    grain = 0.8 + 0.4 * s.field(120, 4, 2)
    with s.move("swirl", **place, squash=0.29, twist=5, speed=1.5, glow=0.32, fill=0.95):
        s.paint((mask > 0.5) & (YY < hy + 4), fire(d, 0.55) * grain[..., None])
    with s.move("swirl", **place, squash=1, twist=2, speed=1.5, glow=0.4):
        mask, d = ring(hx, hy, 192, 192, 0.80)
        s.paint((mask > 0.35), fire(d, 0.80))
    s.oval(hx, hy, 154, 154, (3, 3, 8))
    with s.move("pulse", period=6, amp=0.25, glow=0.55):  # last light around the edge
        s.paint(np.abs(np.hypot(XX - hx, YY - hy) - 155) < 3, (255, 236, 200))
    with s.move("swirl", **place, squash=0.29, twist=5, speed=1.5, glow=0.32, fill=0.97):
        mask, d = ring(hx, hy, 430, 124, 0.55)
        s.paint((mask > 0.5) & (YY > hy + 2), fire(d, 0.55) * grain[..., None])

    # ringed planet, its ring behind and in front
    px, py = 128, 122
    for front in (False, True):
        if front:
            s.ball(px, py, 46, (226, 178, 120), light=(0.7, 0.35), bands=0.16, tex=0.12)
        u, v = (XX - px) * 0.95 + (YY - py) * 0.31, -(XX - px) * 0.31 + (YY - py) * 0.95
        d = np.hypot(u / 92, v / 20)
        tone = (0.62 + 0.38 * np.sin(d * 46))[..., None] * np.array((236, 206, 170))
        s.paint((d < 1) & (d > 0.62) & ((v > 0) == front), tone)
    with s.move("orbit", rx=36, ry=9, period=34):
        s.ball(px, py + 4, 9, (170, 190, 220), light=(0.7, 0.35))

    # comet
    with s.move("fly", speed=-11, gap=260, bob=2, glow=0.7):
        for i in range(34):
            s.oval(560 + i * 4, 352 - i * 1.3, max(8 - i * 0.22, 1), max(6 - i * 0.17, 1), mix((235, 250, 255), (50, 90, 190), i / 34))
        s.oval(556, 354, 8, 7, (255, 255, 255))
    # rocks drifting by
    for x, y, r, speed in ((200, 330, 12, 2.2), (330, 372, 7, 3.4), (700, 352, 15, 1.6), (840, 300, 8, 2.8), (60, 262, 6, 3.8), (760, 392, 6, 4.2)):
        with s.move("fly", speed=speed, gap=20, bob=1.6):
            s.lump(x, y, r * 1.3, r, (150, 132, 128), 0.35, 0.9, 6, light=(0.5, -0.5))

    # moon with a base
    top = s.line(446, 12, 0.5, 5)
    s.land(top, (150, 150, 166), (54, 54, 72), 0.34, (30, 8), 90)
    for x, y, r in ((70, 500, 40), (250, 474, 22), (690, 490, 34), (880, 470, 26), (420, 512, 30), (590, 476, 16)):
        s.oval(x, y, r, r * 0.27, (70, 70, 90))
        s.oval(x + 2, y + r * 0.08, r * 0.85, r * 0.19, (104, 104, 122))
    s.ball(400, 452, 38, (214, 222, 236), cut=452)
    s.rect(362, 450, 76, 8, (150, 158, 180))
    for x in (376, 394, 412):
        s.window(x, 434, 9, 9, (255, 226, 130), (120, 130, 156), False)
    s.rect(436, 440, 44, 16, (190, 198, 216), (120, 128, 150))
    s.rect(478, 430, 34, 26, (206, 214, 230), (130, 138, 160))
    s.window(488, 438, 14, 9, (150, 236, 255), (100, 110, 140), False)
    # dish
    s.rect(590, 416, 6, 40, (150, 158, 180))
    s.poly([(566, 398), (578, 424), (612, 420), (618, 392)], (226, 232, 244), (150, 158, 184))
    s.stroke([(592, 408), (584, 386)], (190, 196, 212), 2)
    with s.move("blink", period=1.8, off=0.9, glow=1.3):
        s.oval(584, 384, 4, 4, (255, 80, 70))
        s.oval(400, 412, 3, 3, (255, 80, 70))
    # astronaut looking up
    x, y = 545, 462
    s.oval(x, y - 26, 8, 8, (240, 244, 250))
    s.oval(x + 1, y - 27, 5, 5, (230, 150, 70))
    s.rect(x - 7, y - 19, 14, 14, (226, 232, 242), (150, 158, 180))
    s.rect(x - 6, y - 5, 5, 9, (200, 208, 224))
    s.rect(x + 2, y - 5, 5, 9, (200, 208, 224))
    s.rect(x + 18, y - 34, 2, 38, (190, 196, 212))
    with s.move("sway", amp=0.8):
        s.rect(x + 20, y - 34, 22, 13, (70, 130, 240))
        s.oval(x + 31, y - 28, 4, 4, (250, 250, 255))
    s.save("cosmos", title="Edge of the black hole", sky="off", tint="off", season="off", stars=620, accent="#ffb464", back=back)


# --------------------------------------------------------------------------------------------

def arch():
    """An ice mountain in the shape of the Arch Linux logo."""
    s = Scene(20020311)
    blue, ice, deep = (23, 147, 209), (190, 236, 255), (10, 60, 110)
    s.sky()
    # northern lights
    for n, (base, color, seed) in enumerate(((96, (60, 240, 190), 0), (62, (40, 170, 255), 2), (128, (130, 110, 255), 4))):
        with s.move("shimmer", speed=0.7 + n * 0.4, amp=1.8, glow=0.42, fill=0.45):
            edge = base + 26 * np.sin(X * 0.011 + seed) + 13 * np.sin(X * 0.027 + seed * 2)
            depth = (edge[None, :] - YY) / 74
            rays = 0.5 + 0.5 * np.sin(X * 0.21 + 3 * np.sin(X * 0.033 + seed))[None, :]
            s.paint(((depth > 0) & (depth < 0.35 + 0.65 * rays)), np.array(color) * (1.1 - 0.75 * np.clip(depth, 0, 1))[..., None])
    s.mountain(s.line(330, 74, 0.55, 6), (52, 96, 146), (206, 232, 250), 70, 40)
    s.fade((24, 84, 134), 0.4)

    # the logo
    logo = outline(ARCH_LOGO, 1.86, 480 - 128 * 1.86, 6)
    mask = s.poly_mask(logo)
    door = np.clip(1 - np.hypot((XX - 481) / 48, (YY - 372) / 76), 0, 1)
    with s.move("pulse", period=6, amp=0.4, glow=0.75):  # light behind the gate
        s.paint((door > 0) & (YY < 424), np.array((255, 250, 225)) * door[..., None] ** 0.5 + np.array((40, 190, 250)) * (1 - door[..., None] ** 0.5))
    rock = s.field(26, 60, 3)
    facet = np.sign(np.sin((XX - 480) * 0.045 + YY * 0.03) + 0.7 * np.sin(YY * 0.05 - (XX - 480) * 0.02)) * 0.09
    relief = (np.roll(rock, 5, 1) - np.roll(rock, -5, 1)) * 2.4
    side = np.clip(1.12 - (XX - 380) / 560, 0.72, 1.25)
    f = np.clip((YY - 28) / 420, 0, 1)[..., None]
    body = np.array((74, 196, 245)) * (1 - f) + np.array(blue) * f
    s.shadow(s.poly_mask([(x + 8, y + 5) for x, y in logo]), 0.4)
    s.paint(mask, body * np.clip(side + facet + relief, 0.42, 1.35)[..., None])
    snow = (YY < 92 + 44 * (rock - 0.4) * 3 + 14 * np.sin(XX * 0.16)) & (mask > 0.5)
    s.paint(snow, np.array((240, 250, 255)) * np.clip(side + relief * 0.5, 0.7, 1.05)[..., None])
    inner = mask.copy()
    for shift, axis in ((3, 0), (-3, 0), (3, 1), (-3, 1)):
        inner = np.minimum(inner, np.roll(mask, shift, axis))
    with s.move("shimmer", speed=2.2, amp=0, fill=0.85, glow=0.42):  # glowing outline
        s.paint((mask > 0.5) & (inner < 0.5), (150, 232, 255))

    # frozen lake
    for x in list(range(-10, 270, 34)) + list(range(700, W, 34)):
        y = 440 + s.rng.randrange(-8, 8)
        s.pine(x + s.rng.randrange(-8, 8), y, s.rng.randrange(74, 132), (40, 120, 130), (232, 246, 255), amp=0.9)
    s.mountain(s.line(440, 7, 0.5, 8), (150, 200, 228), (240, 250, 255), 30, 24, 0.4)
    with s.move("shimmer", speed=0.8, amp=0, fill=1, mirror=1):
        s.poly([(0, 456), (W, 456), (W, H), (0, H)], (58, 132, 178), (14, 48, 88))
        for _ in range(60):
            x, y = s.rng.randrange(W), s.rng.randrange(460, 524)
            s.stroke([(x, y), (x + s.rng.randrange(14, 60), y + s.rng.randrange(-3, 4))], (150, 214, 240), 2)

    # penguins
    def penguin(x, y, k, flap):
        s.oval(x, y - 13 * k, 9 * k, 14 * k, (22, 26, 40))
        s.oval(x + 1, y - 11 * k, 6 * k, 10 * k, (244, 248, 252))
        s.oval(x, y - 28 * k, 7 * k, 7 * k, (22, 26, 40))
        for side in (-1, 1):
            s.oval(x + side * 2.6 * k, y - 29 * k, 1.8 * k, 2 * k, (255, 255, 255))
            s.stroke([(x + side * 8 * k, y - 19 * k), (x + side * (11 + 5 * flap) * k, y - (9 + 7 * flap) * k)], (22, 26, 40), 4 * k)
            s.oval(x + side * 4 * k, y, 4 * k, 2 * k, (255, 170, 40))
        s.poly([(x - 3 * k, y - 26 * k), (x + 4 * k, y - 26 * k), (x + 1 * k, y - 22 * k)], (255, 170, 40))
    for x, y, k in ((350, 474, 1.0), (384, 484, 1.3), (598, 478, 1.15)):
        s.frames(1.5, [lambda k=k, x=x, y=y, a=a: penguin(x, y - 3 * a, k, a) for a in (0, 1)], cover="off")
    # sign
    s.rect(520, 440, 5, 44, (110, 76, 52))
    s.rect(488, 426, 72, 26, (166, 116, 74), (120, 80, 52))
    s.text(494, 430, ["I use Arch", "   btw"], (255, 250, 235), glow=0.1)

    # package manager
    x, y = 30, 156
    s.rect(x - 3, y - 3, 200, 136, (60, 150, 200))
    s.rect(x, y, 194, 130, (8, 18, 32), (6, 12, 24))
    s.rect(x, y, 194, 12, (22, 60, 92))
    s.text(x + 6, y + 4, "archie: ~", (200, 232, 250))
    s.text(x + 9, y + 18, ["$ sudo pacman -Syu", ":: Synchronizing databases", " core         100%", " extra        100%", " multilib     100%", ":: Starting full upgrade",
                           " (1/3) linux-zen", " (2/3) cosmic-comp", " (3/3) more-snow", ":: Running hooks", "   mkinitcpio ... ok", "$ _"],
           (150, 226, 250), "type", speed=13, hold=16, glow=0.14)

    # pacman -> ILoveCandy
    def eater(k):
        x, y, r = 700, 506, 15
        s.oval(x, y, r, r, (255, 226, 60))
        s.erase([(x, y), (x + r * 1.5, y - r * (0.15 + 0.75 * k)), (x + r * 1.5, y + r * (0.15 + 0.75 * k))])
        s.oval(x + 1, y - 8, 2, 2, (20, 20, 30))
        for i in range(1 + k, 6):
            s.oval(x + 6 + i * 22 - 11 * k, y, 4, 4, (250, 240, 210))
    s.frames(5, [lambda k=k: eater(k) for k in (0, 1)], kind="fly", speed=9, gap=40, bob=0, glow=0.35)
    # parcels under parachutes
    for i, (x, c) in enumerate(((744, blue), (836, (255, 170, 60)), (922, (120, 220, 160)))):
        with s.move("drop", speed=2.0 + i * 0.7, gap=20 + i * 14, bob=2):
            s.poly(curve([(x - 26, 86), (x - 16, 64), (x, 58), (x + 16, 64), (x + 26, 86)], 24), (240, 248, 255), c)
            for side in (-24, 0, 24):
                s.stroke([(x + side, 86), (x, 108)], (200, 214, 230), 1)
            s.rect(x - 12, 108, 24, 20, (200, 150, 96), (140, 98, 62))
            s.rect(x - 2, 108, 4, 20, (240, 220, 170))
            s.rect(x - 12, 116, 24, 3, (240, 220, 170))
    s.save("arch", title="Arch Linux: the ice gate", sky="off", tint="off", season="off", stars=300, accent="#38b6f1", back="#030a18 #07203c #135a86", particles="snow")


# --------------------------------------------------------------------------------------------

def pop():
    """Pop!_OS: robots, balloons and a rocket in a teal and orange desert."""
    s = Scene(1804)
    teal, orange, cream, brown = (72, 185, 199), (250, 164, 26), (255, 243, 222), (87, 79, 74)
    # sun
    for r, c in ((210, (250, 176, 90)), (165, (252, 190, 100)), (122, (255, 206, 120))):
        s.oval(480, 330, r, r, c)
    s.sky()
    with s.move("swirl", cx=160, cy=55, squash=1, arms=16, twist=0, speed=0.6, fill=0.22, glow=0.03):  # turning rays
        far = np.hypot(XX - 480, YY - 330)
        s.paint((far > 216) & (np.sin(np.arctan2(YY - 330, XX - 480) * 16) > 0) & (YY < 372), (255, 214, 150))
    for k, (base, c) in enumerate((((346), (52, 132, 142)), ((372), (38, 108, 120)))):
        for i in range(7):
            x = (i * 151 + k * 74) % 1000 - 30
            w, h = s.rng.randrange(60, 120), s.rng.randrange(40, 110)
            if 330 < x + w / 2 < 640:
                h *= 0.45
            s.mesa(x, x + w, base - h, base + 60, dim(c, s.rng.uniform(0.9, 1.2)), 16)
        s.fade((250, 176, 90), 0.16)
    s.land(s.line(404, 8, 0.4, 4), (226, 140, 62), (120, 66, 48), 0.2, (40, 7), 120)

    def logo(cx, cy, r, face=cream):
        """The P! of Pop!_OS."""
        k = r / 40
        at = lambda pts: [(cx + (x * math.cos(-0.2) - y * math.sin(-0.2)) * k, cy + (x * math.sin(-0.2) + y * math.cos(-0.2)) * k) for x, y in pts]
        s.stroke(at([(-13, 17), (-13, -19)]), face, 9 * k)
        s.stroke(at([(-13, -18), (-2, -19), (4, -14), (5, -7), (1, -1), (-12, 2)]), face, 8 * k)
        s.stroke(at([(17, -20), (15, 3)]), face, 9 * k)
        x, y = at([(14, 14)])[0]
        s.oval(x, y, 5 * k, 5 * k, face)
        s.stroke(at([(-15, 27), (15, 27)]), face, 5 * k)

    def balloon(x, y, r, color, mark):
        s.ball(x, y, r, color, light=(-0.5, -0.5))
        s.poly([(x - r * 0.74, y + r * 0.66), (x + r * 0.74, y + r * 0.66), (x + r * 0.24, y + r * 1.28), (x - r * 0.24, y + r * 1.28)], dim(color, 0.8), dim(color, 0.55))
        for side in (-0.2, 0.2):
            s.stroke([(x + side * r, y + r * 1.28), (x + side * r, y + r * 1.55)], brown, 2)
        s.rect(x - r * 0.24, y + r * 1.55, r * 0.48, r * 0.32, (170, 110, 66), (110, 70, 48))
        if mark:
            logo(x, y, r * 0.8)
        else:
            for k in (-0.5, 0, 0.5):
                s.stroke(curve([(x + k * r * 0.4, y - r * 0.94), (x + k * r * 1.5, y), (x + k * r * 0.9, y + r * 0.9)], 20), cream, 4)
    with s.move("bob", amp=2.2, period=11, glow=0.04):
        balloon(140, 112, 70, teal, True)
    with s.move("orbit", rx=8, ry=3, period=30):
        balloon(812, 92, 40, orange, False)
    with s.move("fly", speed=1.8, gap=30, bob=2):
        balloon(300, 70, 22, (235, 100, 90), False)

    # rocket on its pad
    x = 846
    s.rect(x - 62, 446, 124, 12, (110, 100, 98), (70, 62, 62))
    for y in range(236, 446, 22):  # tower
        s.stroke([(x + 46, y), (x + 62, y + 22)], (130, 96, 80), 3)
        s.stroke([(x + 62, y), (x + 46, y + 22)], (130, 96, 80), 3)
    s.rect(x + 44, 232, 4, 216, (150, 110, 90))
    s.rect(x + 60, 232, 4, 216, (150, 110, 90))
    s.rect(x + 22, 262, 24, 5, (150, 110, 90))
    with s.move("pulse", period=1.3, amp=0.4, glow=0.95):
        s.poly([(x - 15, 424), (x + 15, 424), (x + 9, 440), (x, 454), (x - 9, 440)], (255, 230, 130), (255, 120, 40))
    s.cylinder(x - 26, 268, 52, 146, cream, 0.5)
    s.poly([(x - 26, 268), (x - 16, 226), (x, 200), (x + 16, 226), (x + 26, 268)], orange, (210, 110, 30))
    s.rect(x - 26, 268, 52, 7, teal)
    s.oval(x, 302, 13, 13, brown)
    s.oval(x, 302, 9, 9, (130, 230, 245))
    s.rect(x - 26, 382, 52, 10, orange)
    for side in (-1, 1):
        s.poly([(x + side * 25, 366), (x + side * 48, 412), (x + side * 46, 432), (x + side * 24, 412)], teal, (36, 110, 124))
    s.poly([(x - 18, 414), (x + 18, 414), (x + 13, 426), (x - 13, 426)], brown)
    logo(x, 346, 22, teal)

    # billboard
    for bx in (384, 570):
        s.rect(bx, 398, 7, 56, brown)
    s.rect(352, 322, 256, 80, brown)
    s.rect(358, 328, 244, 68, (24, 60, 70), (16, 42, 52))
    with s.move("flicker", glow=0.6):
        letters(s, 374, 344, "P", 34, orange, 7)
        letters(s, 417, 344, "O", 34, orange, 7)
        letters(s, 460, 344, "P!", 34, orange, 7, 0.36)
    with s.move("pulse", period=4, amp=0.25, glow=0.6):
        letters(s, 521, 350, "_OS", 26, teal, 5, 0.32)
    with s.move("blink", period=1.6, off=0.8, glow=0.9):
        for bx in range(364, 604, 20):
            s.oval(bx, 325, 3, 3, (255, 230, 130))
    with s.move("blink", period=1.6, off=0.8, glow=0.9):
        for bx in range(374, 604, 20):
            s.oval(bx, 399, 3, 3, (255, 230, 130))

    # cacti
    for cx, h in ((316, 74), (650, 88), (30, 96), (716, 60), (250, 54)):
        s.tube([(cx, 462), (cx, 462 - h)], h * 0.2, (70, 150, 110))
        s.tube([(cx, 462 - h * 0.35), (cx - h * 0.3, 462 - h * 0.4), (cx - h * 0.3, 462 - h * 0.7)], h * 0.14, (70, 150, 110))
        s.tube([(cx, 462 - h * 0.5), (cx + h * 0.28, 462 - h * 0.52), (cx + h * 0.28, 462 - h * 0.85)], h * 0.14, (70, 150, 110))
        s.oval(cx, 460 - h, 4, 3, (250, 120, 130))
    s.land(s.line(470, 7, 0.5, 6), (206, 116, 56), (84, 46, 42), 0.3, (20, 6), 70)
    for _ in range(26):
        s.lump(s.rng.randrange(W), s.rng.randrange(484, 522), s.rng.randrange(5, 14), s.rng.randrange(3, 7), (150, 92, 66), 0.3, 0.7, 6)

    def robot(x, y, k, color, arm):
        s.rect(x - 15 * k, y - 34 * k, 30 * k, 26 * k, color, dim(color, 0.6))
        s.rect(x - 9 * k, y - 28 * k, 18 * k, 11 * k, cream)
        s.rect(x - 6 * k, y - 25 * k, 5 * k, 5 * k, orange)
        s.rect(x + 2 * k, y - 25 * k, 5 * k, 5 * k, teal)
        s.rect(x - 18 * k, y - 62 * k, 36 * k, 24 * k, dim(color, 1.12), dim(color, 0.75))
        s.rect(x - 13 * k, y - 56 * k, 26 * k, 12 * k, (26, 36, 44))
        for side in (-1, 1):
            s.oval(x + side * 6 * k, y - 50 * k, 3.4 * k, (3.4 if arm != 1 else 1.2) * k, (130, 245, 255))
            s.rect(x + side * 9 * k - 4 * k, y - 8 * k, 8 * k, 8 * k, brown)
        s.rect(x - 1 * k, y - 72 * k, 3 * k, 10 * k, brown)
        s.oval(x, y - 74 * k, 4 * k, 4 * k, orange)
        s.stroke([(x - 15 * k, y - 30 * k), (x - 26 * k, y - 18 * k)], brown, 5 * k)
        s.stroke([(x + 15 * k, y - 30 * k), (x + 28 * k, y - (36 + 9 * arm) * k), (x + (30 + 5 * (arm % 2)) * k, y - (50 + 8 * arm) * k)], brown, 5 * k)
    for x, y, k, c, fps in ((430, 492, 0.95, teal, 2.4), (556, 496, 1.05, (235, 120, 90), 3.0)):
        s.frames(fps, [lambda a=a, x=x, y=y, k=k, c=c: robot(x, y, k, c, a) for a in (0, 1, 2, 1)], cover="off")
    # laptop between them
    s.rect(478, 472, 36, 23, brown)
    with s.move("flicker", glow=0.45):
        s.rect(481, 475, 30, 17, teal)
        logo(496, 483, 8)
    s.poly([(472, 495), (520, 495), (526, 501), (466, 501)], (190, 180, 172))
    # tumbleweed
    with s.move("fly", speed=10, gap=240, bob=1.5):
        for a in range(0, 360, 30):
            t = math.radians(a)
            s.stroke(curve([(230, 474), (230 + 14 * math.cos(t), 474 + 12 * math.sin(t)), (230 + 9 * math.cos(t + 1.2), 474 + 8 * math.sin(t + 1.2))], 10), (170, 120, 70), 2)
    s.save("pop", title="Pop!_OS launch day", sky="off", tint="off", season="off", stars=90, accent="#ffb84d",
           back="#0c2c38 #1f6a76 #f2a55c", particles="smoke@282,76 dust")


# --------------------------------------------------------------------------------------------

def spectrum_noise(gen, h, w, power):
    """Cloudy noise that closes at all edges, about -1 to 1."""
    f = np.hypot(np.fft.fftfreq(h)[:, None] * h, np.fft.fftfreq(w)[None] * w)
    f[0, 0] = 1
    n = np.fft.ifft2(np.fft.fft2(gen.normal(size=(h, w))) / f ** power).real
    return n / (2.2 * n.std())


def milkyway():
    """Our galaxy from outside, turning: a bar, spiral arms, dust, red nebulae and young blue stars."""
    s = Scene(13800)
    gen = s.np
    squash, tilt, size = 0.44, math.radians(-17), 462  # half as high as wide, leaning; radius in pixels
    ts, tc = math.sin(tilt), math.cos(tilt)

    def disc(x, y):
        """Pixels from the middle -> distance (0 to 1) and angle on the disc."""
        u, v = x * tc + y * ts, (y * tc - x * ts) / squash
        return np.hypot(u, v) / size, np.arctan2(v, u)

    def seen(r, a):
        u, v = r * size * np.cos(a), r * size * np.sin(a) * squash
        return u * tc - v * ts, u * ts + v * tc

    wind = 1 / math.tan(math.radians(18.5))  # how tightly the arms are wound

    def look(noise, r, a, turns, along):
        """Noise pulled out along the arms, as the turning of the galaxy does it."""
        h, w = noise.shape
        q = np.log(np.maximum(r, 0.02))
        x, y = (a - wind * q) / (2 * math.pi) * turns * w, q * along * h
        x0, y0 = np.floor(x).astype(int), np.floor(y).astype(int)
        fx, fy = x - x0, y - y0
        at = lambda dy, dx: noise[(y0 + dy) % h, (x0 + dx) % w]
        return (at(0, 0) * (1 - fx) + at(0, 1) * fx) * (1 - fy) + (at(1, 0) * (1 - fx) + at(1, 1) * fx) * fy

    big, fine, dust = (spectrum_noise(gen, 512, 512, p) for p in (1.6, 1.0, 1.35))

    def arms(r, a, shift=0.0, sharp=1.9):
        """1 on the spiral arms, 0 between them: two strong ones, two weaker, and spurs that leave them."""
        q = wind * np.log(np.maximum(r, 0.02) / 0.23) + 0.75 * look(big, r, a, 1, 0.45) + 0.16 * look(fine, r, a, 3, 1.2) + shift
        two, four, spurs = np.cos(2 * (a - q)), np.cos(4 * (a - q) + 0.5), np.cos(7 * (a - q * 0.72) + 1.3)
        return np.exp(sharp * (0.50 * two + 0.50 * four + 0.20 * spurs - 1))

    # every pixel is worked out four times and averaged
    total = np.zeros((H, W, 3))
    for ox, oy in ((-0.25, -0.25), (0.25, -0.25), (-0.25, 0.25), (0.25, 0.25)):
        r, a = disc(XX + 0.5 + ox - W / 2, YY + 0.5 + oy - H / 2)
        x, y = r * np.cos(a + 0.45), r * np.sin(a + 0.45)
        fade = np.clip((1 - r) / 0.30, 0, 1) ** 1.5
        start = np.clip((r - 0.13) / 0.12, 0, 1)
        clumps, grain = look(big, r, a, 3, 1.0), look(fine, r, a, 5, 2.4)
        arm = arms(r, a) * start
        old = np.exp(-r / 0.23)
        smooth = old * (0.50 + 0.24 * grain) * fade
        young = arm * np.exp(-r / 0.50) * np.clip(0.50 + 0.80 * clumps + 0.75 * grain, 0.02, 3.0) * fade
        bar = np.exp(-(np.abs(x / 0.21) ** 2.6 + np.abs(y / 0.062) ** 2)) * (1 + 0.12 * grain)
        core = np.exp(-r / 0.045) * 2.6 + np.exp(-((r / 0.10) ** 1.3)) * 1.1
        light = (smooth[..., None] * np.array((1.0, 0.80, 0.62)) * 1.05 + young[..., None] * np.array((0.42, 0.66, 1.25)) * 2.3
                 + bar[..., None] * np.array((1.0, 0.76, 0.46)) * 0.95 + core[..., None] * np.array((1.0, 0.84, 0.60)))
        # dust: lanes on the inner side of the arms, feathers across them, and two along the bar
        lane = arms(r, a, -0.34, 5.0) * start
        wisps = np.clip(look(dust, r, a, 4, 1.6) * 1.5 - 0.10, 0, 1.4) * np.clip((r - 0.10) / 0.1, 0, 1)
        along = np.exp(-(((np.abs(y) - 0.030 - 0.25 * np.maximum(np.abs(x) - 0.12, 0)) / 0.011) ** 2)) * (np.abs(x) > 0.035) * (np.abs(x) < 0.23) * (np.sign(x) == np.sign(y))
        thick = (3.6 * lane * np.clip(0.75 + 0.9 * look(dust, r, a, 6, 2.2), 0, 2) + 2.6 * wisps * (0.35 + arm) + 1.2 * along) * np.clip(1.15 - r, 0, 1)
        total += light * np.exp(-np.maximum(thick, 0)[..., None] * np.array((0.66, 0.95, 1.25)))
    total /= 4

    # nebulae and star clusters sit on the arms
    def places(n, low, high, sharp):
        r, a = gen.uniform(low, high, n * 60), gen.uniform(0, 2 * math.pi, n * 60)
        keep = gen.random(n * 60) < arms(r, a, 0.02, sharp) * np.exp(-r / 0.6)
        return r[keep][:n], a[keep][:n]

    def spots(n, low, high, colors, width, power):
        for r, a in zip(*places(n, low, high, 7)):
            px, py = seen(r, a)
            px, py, w = px + W / 2, py + H / 2, width * gen.uniform(0.6, 1.5)
            box = slice(max(int(py - 4 * w), 0), int(py + 4 * w) + 2), slice(max(int(px - 4 * w), 0), int(px + 4 * w) + 2)
            far = ((XX[box] - px) / w) ** 2 + ((YY[box] - py) / (w * 0.6)) ** 2
            total[box] += np.exp(-far / 2)[..., None] * np.array(colors[gen.integers(len(colors))]) * power * gen.uniform(0.4, 1.2) * math.exp(-r / 0.7)
    spots(260, 0.22, 0.88, ((1.0, 0.20, 0.36), (1.0, 0.30, 0.42), (0.95, 0.22, 0.52)), 1.6, 0.85)
    spots(44, 0.25, 0.78, ((1.0, 0.26, 0.42),), 3.2, 0.6)
    spots(520, 0.22, 0.94, ((0.50, 0.74, 1.35), (0.72, 0.88, 1.25)), 1.05, 1.0)

    # like a long exposure: faint parts lifted, the middle not burnt out
    lum = total.mean(-1, keepdims=True)
    shown = total / np.maximum(lum, 1e-6) * np.arcsinh(lum * 6.0) / math.asinh(6.0 * 2.3) * 270
    shown = shown + np.maximum(shown - 235, 0).sum(-1, keepdims=True) * 0.30  # very bright turns white
    grey = shown.mean(-1, keepdims=True)
    shown = np.clip(grey + (shown - grey) * 1.28, 0, 255)

    # sky behind: far haze and small galaxies
    back = "#010106 #03040d #070817"
    a, b = s.field(260, 170, 4), s.field(120, 80, 4)
    haze(s, back, (((34, 30, 74), np.clip(a - 0.42, 0, 1) * 0.9), ((14, 40, 64), np.clip(b - 0.5, 0, 1) * 0.8)))
    for x, y, w, h, lean, c in ((118, 92, 11, 3.6, 0.5, (190, 170, 220)), (842, 66, 8, 4.5, -0.7, (230, 200, 160)), (716, 34, 5, 1.8, 0.2, (150, 180, 230)), (300, 40, 4, 2.4, 1.1, (220, 190, 170)), (905, 230, 5, 1.8, -0.3, (170, 190, 235))):
        u, v = (XX - x) * math.cos(lean) + (YY - y) * math.sin(lean), (YY - y) * math.cos(lean) - (XX - x) * math.sin(lean)
        g = np.exp(-np.hypot(u / w, v / h))
        s.paint(g > 0.13, np.array(c) * np.clip(g * 1.5, 0, 1)[..., None])
    s.sky()

    cx, cy = 160, 53.5  # the middle on the screen, in characters
    place = dict(cx=cx, cy=cy, squash=squash, tilt=-17)
    r, _ = disc(XX + 0.5 - W / 2, YY + 0.5 - H / 2)
    # save() lifts dark colours a little; take that off again, and let the rim dissolve in grains
    grains = gen.normal(0, 3.0, (H, W, 1))
    keep = (r < 1) & (shown.mean(-1) > 9 + gen.uniform(-7, 9, (H, W)))
    x, y = (np.nonzero((r < 1).any(k))[0] for k in (0, 1))
    for px, py in ((x[0], H // 2), (x[-1], H // 2), (W // 2, y[0]), (W // 2, y[-1])):  # so that the art keeps its middle
        keep[py:py + 2, px:px + 2] = True
    s.paint(keep, np.clip((shown + grains - 10) / 0.94, 0, 255))
    s.flush("spin", place | dict(period=420, glow=0.30))

    # bright stars in front, the inner ones faster, as in the real one
    for low, high, n, period in ((0.10, 0.26, 40, 250), (0.26, 0.45, 80, 330), (0.45, 0.68, 110, 420), (0.68, 1.0, 110, 540)):
        q, t = gen.uniform(low, high, n), gen.uniform(0, 2 * math.pi, n)
        dots = np.zeros((H, W, 4), "uint8")
        for px, py in zip(*seen(q, t)):
            c = ((255, 255, 255), (200, 220, 255), (165, 198, 255), (255, 226, 190))[gen.integers(4)]
            px, py = int(px + W / 2) // 2 * 2, int(py + H / 2) // 2 * 2
            dots[py:py + 2, px:px + 2] = (*(int(v * gen.uniform(0.6, 1)) for v in c), 255)
        for px, py in ((x[0], H // 2), (x[-1], H // 2), (W // 2, y[0]), (W // 2, y[-1])):
            dots[py:py + 2, px:px + 2] = (10, 10, 10, 255)
        s.img = Image.fromarray(dots, "RGBA")
        s.flush("spin", place | dict(period=period, fill=0, glow=0.5))

    # the edge of a world, with someone looking up
    top = 516 - bump_at(395, 95, 30) - bump_at(560, 120, 9) - bump_at(90, 190, 26) - bump_at(930, 170, 38) + s.line(0, 8, 0.66, 11)
    s.land(top, (30, 32, 54), (3, 3, 8), 0.7, (10, 5), 22)
    x = 384
    y = top[x]
    dark, rim = (6, 6, 12), (120, 134, 196)
    s.poly([(x - 5, y - 9), (x - 4, y - 22), (x + 4, y - 22), (x + 5, y - 9)], dark)
    s.poly([(x - 8, y - 11), (x - 8, y - 21), (x - 4, y - 22), (x - 4, y - 10)], dark)  # backpack
    s.stroke([(x - 2, y - 10), (x - 4, y + 2)], dark, 4)
    s.stroke([(x + 3, y - 10), (x + 4, y + 2)], dark, 4)
    s.oval(x + 1, y - 26, 4, 4, dark)
    s.stroke([(x + 4, y - 20), (x + 10, y - 12), (x + 11, y + 3)], dark, 2)  # walking stick
    s.stroke([(x + 5, y - 28), (x + 5, y - 20), (x + 5, y - 10)], rim, 1)
    s.poly([(x + 30, y + 9), (x + 48, y - 12), (x + 66, y + 9)], (22, 20, 34))
    with s.move("flicker", glow=0.7):
        s.poly([(x + 38, y + 7), (x + 48, y - 5), (x + 58, y + 7)], (255, 184, 96))
    s.save("milkyway", title="The Milky Way turning", sky="off", tint="off", season="off", stars=900, accent="#a9c2ff", back=back)


def bump_at(center, width, height):
    return height * np.exp(-((X - center) / width) ** 2)
