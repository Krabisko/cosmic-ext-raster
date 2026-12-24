"""The moving picture: scene layers, sky, weather and seasons on a grid of characters.

Everything is a function of the time `t` in seconds, so frames need no history and the
animation can pause and resume anywhere. Speeds are in characters per second.
"""
import ctypes
import math
import os
import random
import re
import subprocess
from pathlib import Path

os.environ.setdefault("OPENBLAS_NUM_THREADS", "2")  # small matrices: more threads only burn power
os.environ.setdefault("OMP_WAIT_POLICY", "passive")

import cairo
import numpy as np

import sources

HERE = Path(__file__).resolve().parent
SCENES = HERE / "scenes"
COLS, SCENE_ROWS = 320, 88
BODY = 0.62  # brightness of the colour behind a solid character

# sky from top to horizon, text, accent (clock), scene tint, clouds, how much lamps shine
PHASES = {
    "night": (((3, 5, 17), (9, 15, 42), (28, 38, 78)), (200, 212, 255), (110, 160, 255), (0.55, 0.62, 0.92), (74, 84, 124), 1.0),
    "dawn": (((30, 30, 78), (118, 72, 118), (236, 150, 118)), (255, 232, 220), (255, 165, 170), (1.0, 0.84, 0.82), (246, 176, 176), 0.6),
    "day": (((13, 42, 92), (32, 84, 140), (96, 148, 176)), (240, 247, 255), (130, 205, 255), (1.0, 1.0, 1.0), (226, 236, 248), 0.25),
    "dusk": (((26, 20, 62), (128, 54, 92), (244, 128, 72)), (255, 224, 200), (255, 150, 90), (1.0, 0.76, 0.68), (242, 134, 112), 0.7),
}
# ground cover: characters, colours, share of surface cells
COVER = {
    "winter": ("*#%", ((240, 246, 255), (205, 222, 245)), 0.75),
    "spring": ("*,'", ((255, 170, 205), (170, 235, 130)), 0.20),
    "summer": ("'\",", ((235, 225, 110), (150, 220, 90)), 0.12),
    "autumn": ("*,~", ((240, 140, 50), (205, 80, 40)), 0.40),
}
# small swaying plants per season: shape from top to bottom, head colours, stem colour
PLANTS = {
    "spring": ((("@", "|"), ("*", "|", "|"), ("\\|/",)), ((255, 130, 170), (255, 225, 110), (245, 245, 255), (200, 140, 255)), (110, 210, 100)),
    "summer": ((("(@)", " | ", "\\|/"), ("*", "|", "|"), ("\\|/",)), ((255, 205, 60), (255, 120, 90), (250, 250, 250)), (105, 195, 80)),
    "autumn": ((("\\|/",), (",;,", " | "), ("_n_",)), ((225, 150, 60), (200, 90, 50), (190, 160, 90)), (165, 125, 70)),
    "winter": ((("\\ /", " Y "), ("*", "|"), ("'|,",)), ((225, 235, 250), (170, 190, 220)), (140, 125, 120)),
}
# weather icon -> number of clouds, tint, cloud brightness
WEATHER = {"clear": (4, 1.0, 1.0), "partly": (7, 0.97, 1.0), "cloud": (17, 0.82, 0.8), "fog": (8, 0.78, 0.75),
           "rain": (18, 0.76, 0.65), "snow": (16, 0.88, 0.85), "storm": (20, 0.66, 0.5)}
HEAVY = {51: 0.4, 53: 0.6, 55: 0.8, 56: 0.4, 57: 0.8, 61: 0.6, 63: 1.0, 65: 1.7, 66: 0.6, 67: 1.5, 71: 0.6, 73: 1.0,
         75: 1.7, 77: 0.5, 80: 0.7, 81: 1.1, 82: 1.8, 85: 0.8, 86: 1.6, 95: 1.4, 96: 1.6, 99: 1.9}


def load_scene(appid):
    """Return (header, layers). See README.md for the file format; plain ASCII art works too."""
    path = SCENES / f"{appid}.txt"
    if not path.exists():
        path = SCENES / "default.txt"
    blocks, current = [], ("head", {}, [])
    for line in path.read_text().rstrip("\n").split("\n"):
        m = re.fullmatch(r"---(?: (layer|keys|sky)\b(.*))?", line)
        if not m:
            current[2].append(line)
            continue
        blocks.append(current)
        # A bare `---` starts the art, the next one its colour keys.
        kind = m[1] or ("keys" if blocks[-1][0] == "layer" else "layer")
        words = (m[2] or "").split()
        attrs = dict(w.split("=", 1) for w in words if "=" in w)
        attrs["kind"] = words[0] if words and "=" not in words[0] else "static"
        current = (kind, attrs, [])
    blocks.append(current)
    if len(blocks) == 1:  # only art, no header
        blocks = [("head", {}, []), ("layer", {"kind": "static"}, blocks[0][2])]

    head = dict(line.split(": ", 1) for line in blocks[0][2] if ": " in line)
    colors = {" ": (170, 200, 190)}
    for item in head.get("colors", "").split():
        colors[item[0]] = tuple(int(item[i:i + 2], 16) for i in (3, 5, 7))
    layers = []
    for n, (kind, attrs, lines) in enumerate(blocks[1:], 1):
        if kind == "sky":
            layers.append({"kind": "sky"})
        if kind != "layer" or not any(line.strip() for line in lines):
            continue
        keys = blocks[n + 1][2] if n + 1 < len(blocks) and blocks[n + 1][0] == "keys" else []
        width = max(map(len, lines))
        row = int(attrs.get("r", SCENE_ROWS - len(lines)))
        col = int(attrs.get("c", (COLS - width) // 2))
        # Two key lines per art line colour the upper and lower half of each character.
        double = len(keys) >= 2 * len(lines)
        pick = lambda r, c: keys[r][c] if r < len(keys) and c < len(keys[r]) else " "
        cells, halves = [], []
        for r, line in enumerate(lines):
            for c, ch in enumerate(line):
                if ch != " ":
                    cells.append((r, c, ord(ch)))
                    halves.append((pick(2 * r, c), pick(2 * r + 1, c)) if double else (pick(r, c),) * 2)
        cells = np.array(cells)
        layers.append(attrs | {"r": cells[:, 0] + row, "c": cells[:, 1] + col, "ch": cells[:, 2],
                               "rgb": np.array([[colors.get(k, colors[" "]) for k in pair] for pair in halves], float),
                               "on": np.array([[k != " " or not double for k in pair] for pair in halves]),
                               "h": len(lines), "w": width, "r0": row, "c0": col})
    if not any(layer["kind"] == "sky" for layer in layers):
        layers.insert(0, {"kind": "sky"})
    return head, layers


class Canvas:
    """Per cell: character, its colour, the colour behind it, light given off, and whether it is water."""

    def __init__(self, rows):
        self.ch = np.zeros((rows, COLS), np.int32)
        self.fg, self.light = (np.zeros((rows, COLS, 3), np.float32) for _ in range(2))
        self.bg = np.zeros((rows, COLS, 2, 3), np.float32)  # upper and lower half
        self.water = np.zeros((rows, COLS), np.int32)  # row of the waterline, 0 = dry

    def copy_from(self, other):
        for name in ("ch", "fg", "bg", "light", "water"):
            getattr(self, name)[:] = getattr(other, name)

    def put(self, r, c, ch, rgb, fill=0.0, glow=0.0, water=0, body=BODY, on=None):
        """rgb: one colour, one per cell, or an upper and lower one per cell (N x 2 x 3); `on` says which halves exist.
        fill: 0 = only the character, 1 = solid, between = see-through. glow: light given off."""
        r, c = np.asarray(r).astype(int), np.asarray(c).astype(int)
        ok = (r >= 0) & (r < self.ch.shape[0]) & (c >= 0) & (c < COLS)
        rgb = np.asarray(rgb)
        pair = rgb if rgb.ndim == 3 else np.broadcast_to(rgb, r.shape + (3,))[:, None]
        pair = pair[ok]
        if rgb.ndim < 3:
            rgb = pair[:, 0]
        elif on is None:
            rgb = pair.mean(1)
        else:
            on = on[ok][..., None]
            rgb = (pair * on).sum(1) / np.maximum(on.sum(1), 1)
        r, ch, c = r[ok], np.broadcast_to(ch, r.shape)[ok], c[ok]
        self.ch[r, c], self.fg[r, c] = ch, rgb * 1.08 + 8
        if np.ndim(fill):
            fill = fill[ok]
        if np.any(fill):
            part = np.reshape(fill, (-1, 1, 1)) if np.ndim(fill) < 2 or fill.shape[1] == 1 else fill[..., None]
            if on is not None:
                part = part * on
            self.bg[r, c] = self.bg[r, c] * (1 - part) + pair * (body * part)
            self.light[r, c] *= 1 - part.max(1)
            self.water[r, c] = water
        if glow:
            self.light[r, c] += rgb * glow

    def text(self, r, c, s, rgb):
        self.put(np.full(len(s), int(r)), int(c) + np.arange(len(s)), np.array([ord(x) for x in s]), np.array(rgb))

    def mist(self, amount, rgb):
        """Fade cells towards a colour; amount is 0..1 per cell."""
        amount = amount[..., None].astype(np.float32)
        self.fg += (np.array(rgb, np.float32) - self.fg) * amount
        self.bg += (np.array(rgb, np.float32) - self.bg) * amount[..., None]


class World:
    """One scene under given conditions. `frame(canvas, t)` draws it at time t."""

    def __init__(self, rows, appid, phase, season, weather, day, hour, sunrise, sunset):
        self.rows, self.phase, self.season, self.day = rows, phase, season, day
        self.head, layers = load_scene(appid)
        self.sky = self.head.get("sky") != "off"
        code = weather["code"] if weather else 1
        self.icon = sources.describe_weather(code)[0]
        self.amount = HEAVY.get(code, 0)
        kmh = weather["wind"] if weather else 10
        self.wind = min(max(0.5 + kmh / 28, 0.5), 2.4)
        temp = weather["temp"] if weather else 0
        count, shade, self.cloud_light = WEATHER[self.icon]
        if phase == "night":  # already dark enough
            shade, self.cloud_light = (1 + shade) / 2, (1 + self.cloud_light) / 2
        # Under water and indoors only a hint of the outside light gets through.
        self.tint = np.array(PHASES[phase][3]) * (shade if self.sky else (1 + shade) / 2)
        if not self.sky:
            self.tint = 0.55 + 0.45 * self.tint
        self.lamps = PHASES[phase][5]
        rng = random.Random(day.toordinal())
        self.nprng = np.random.default_rng(7)

        self.cover = "winter" if self.icon == "snow" else season
        self.share = COVER[self.cover][2]
        if self.cover == "winter" and self.icon != "snow" and temp > 3:
            self.share = 0.22  # mild winter: patches of snow
        self.seasonal = self.head.get("season") != "off"
        self.layers = []
        self.foliage = False
        layers = [x for x in layers if x.get("when") != "dark" or phase != "day"]
        shift = rows - SCENE_ROWS
        for i, layer in enumerate(layers):
            if layer["kind"] != "sky":
                layer["r"] = layer["r"] + shift
                layer["r0"] += shift
                self.foliage |= layer.get("foliage") == "leaf"
                self.dress(layer, random.Random(i))
                for k in ("amp", "speed", "period", "fill", "glow", "mirror", "phase", "gap", "wiggle", "x", "span", "bob", "off", "wave", "n", "i", "fps"):
                    if k in layer:
                        layer[k] = float(layer[k])
            self.layers.append(layer)
        if self.seasonal and "plants" in self.head:
            self.layers.append(self.plant_layer(float(self.head["plants"]), random.Random(3)))
        # Drawing all still layers before the first moving one only once saves most of the work.
        self.still = Canvas(rows)
        self.still.bg[:] = self.backdrop(shade)
        while self.layers and self.layers[0]["kind"] == "static":
            layer = self.layers.pop(0)
            self.scene_layer(self.still, layer, 0)

        self.cloud_color = np.array(PHASES[phase][4], float)
        if "back" in self.head:  # clouds pick up an alien sky
            self.cloud_color = self.cloud_color * 0.6 + self.still.bg[int(rows * 0.6), 0, 0] * 0.4
            self.cloud_color = np.minimum(self.cloud_color, 235)
        self.stars = self.make_stars(rng) if self.sky and self.icon in ("clear", "partly") else None
        self.disc = self.make_disc(day, hour, sunrise, sunset) if self.sky and self.head.get("moons") != "own" else None
        self.clouds = [self.make_cloud(rng, i, count) for i in range(count)] if self.sky else []

    # -- preparation --

    def backdrop(self, shade):
        """Smooth sky, or the scene's own colours from its `back` header."""
        stops = np.array(PHASES[self.phase][0], float)
        if "back" in self.head:
            stops = np.array([[int(x[i:i + 2], 16) for i in (1, 3, 5)] for x in self.head["back"].split()], float)
            if self.sky:
                stops *= self.tint * (0.4 if self.phase == "night" else 1)
        elif self.icon not in ("clear", "partly"):  # grey sky
            grey = stops.mean(1, keepdims=True) * np.array([0.92, 1.0, 1.1])
            stops = (stops * 0.35 + grey * 0.65) * shade
        y = np.linspace(0, 1, self.rows * 2)
        sky = np.stack([np.interp(y, (0, 0.38, 0.74), stops[:, k]) for k in range(3)], -1)
        out = np.repeat(sky[:, None], COLS, 1)
        if self.sky and self.phase == "night" and self.icon in ("clear", "partly"):  # Milky Way
            yy, xx = np.mgrid[0:self.rows * 2, 0:COLS]
            yy = yy / 2
            band = np.exp(-(((yy * 2.1 + (xx - 90) * 0.55 - 70) / 34) ** 2))
            wisps = 0.6 + 0.4 * np.sin(xx * 0.09 + 2 * np.sin(yy * 0.21)) * np.sin(yy * 0.33 - xx * 0.04)
            out += (band * wisps)[..., None] * np.array([24, 24, 44])
        return out.reshape(self.rows, 2, COLS, 3).transpose(0, 2, 1, 3)

    def tinted(self, rgb):
        rgb = np.asarray(rgb, float)
        return np.where(self.is_lamp(rgb)[..., None], rgb, rgb * self.tint)

    @staticmethod
    def is_lamp(rgb):
        """Lit windows: they ignore the tint and shine at night."""
        return (rgb[..., 0] > 240) & (rgb[..., 1] > 200) & (rgb[..., 2] < 140)

    def dress(self, layer, rng):
        """Seasonal colours: ground cover on still layers, leaves and snow on trees."""
        r, c, rgb, ch, on = layer["r"], layer["c"], layer["rgb"], layer["ch"], layer["on"]
        gen = np.random.default_rng(rng.randrange(1 << 30))
        cells = set(zip(r.tolist(), c.tolist()))
        top = np.array([(a - 1, b) not in cells for a, b in zip(r.tolist(), c.tolist())])
        roll = gen.random(len(r))
        chars, colors, _ = COVER[self.cover]
        kind = layer.get("foliage")
        paint = lambda where, new: np.where(where[:, None, None], new, rgb)
        if self.seasonal and kind:
            # The trunk is the brown part; everything else is crown.
            crown = ~((rgb[..., 0] > rgb[..., 1] * 1.12) & (rgb[..., 1] > rgb[..., 2])).all(1) | (r - layer["r0"] < layer["h"] * 0.45)
            light = rgb.max(2, keepdims=True) / 255
            if kind == "leaf" and self.season == "autumn":
                rgb = paint(crown, np.array(rng.choice(((255, 150, 50), (235, 95, 45), (250, 195, 70)))) * (0.3 + 0.8 * light))
            elif kind == "leaf" and self.season == "spring":
                bloom = crown & (roll < 0.4)
                rgb = paint(bloom, np.array(rng.choice(((255, 165, 205), (250, 235, 245)))) * (0.4 + 0.65 * light))
                ch = np.where(bloom & (roll < 0.2), ord("*"), ch)
            elif kind == "leaf" and self.season == "winter":  # bare, frosted branches
                keep = ~crown | (roll < 0.55)
                rgb = paint(crown, np.array((190, 205, 225)) * (0.35 + 0.6 * light))
                ch = np.where(crown, np.array([ord(x) for x in "\\/|Y,'"])[gen.integers(0, 6, len(r))], ch)
                r, c, rgb, ch, on, top, roll = (a[keep] for a in (r, c, rgb, ch, on, top, roll))
            if self.cover == "winter" and self.share > 0.3:
                rgb = paint(top & (roll < self.share), np.array((238.0, 244, 255)))
        elif self.seasonal and layer["kind"] == "static" and layer.get("cover") != "off":
            touched = (top & (r > self.rows * 0.45) & (roll < self.share)) | ((r > self.rows * 0.88) & (roll < self.share * 0.3))
            pick = gen.integers(0, 6, len(r))
            ch = np.where(touched, np.array([ord(x) for x in chars])[pick % 3], ch)
            rgb = paint(touched, np.array(colors, float)[pick % 2][:, None])
        lamp = self.is_lamp(rgb).any(1) & (not kind)
        layer.update(r=r, c=c, ch=ch, on=on, rgb=rgb * self.tint if kind else self.tinted(rgb))
        if lamp.any() and "glow" not in layer:
            layer["shine"] = lamp

    def plant_layer(self, start, rng):
        shapes, heads, stem = PLANTS[self.cover]
        r, c, ch, rgb, up = [], [], [], [], []
        lo = int(self.rows * start)
        for col in range(2, COLS - 3, 3):
            if rng.random() > 0.62:
                continue
            col += rng.randrange(-1, 2)
            shape, head, foot = rng.choice(shapes), rng.choice(heads), rng.randrange(lo, self.rows - 1)
            for i, line in enumerate(shape):
                for k, x in enumerate(line):
                    if x != " ":
                        r.append(foot - len(shape) + 1 + i)
                        c.append(col + k)
                        ch.append(ord(x))
                        rgb.append(head if i == 0 else stem)
                        up.append((len(shape) - i) / 3)
        order = np.argsort(r, kind="stable")
        return {"kind": "sway", "r": np.array(r)[order], "c": np.array(c)[order], "ch": np.array(ch)[order],
                "rgb": self.tinted(np.array(rgb))[order], "up": np.array(up)[order], "on": None, "dry": 1, "amp": 1.3, "wave": 0.07, "fill": 0.0}

    def make_stars(self, rng):
        n = {"night": 420, "day": 0}.get(self.phase, 90)
        if not n:
            return None
        return (np.array([rng.randrange(2, int(self.rows * 0.7)) for _ in range(n)]),
                np.array([rng.randrange(COLS) for _ in range(n)]),
                np.array([ord(rng.choice("......''+*")) for _ in range(n)]), np.array([rng.random() * 40 for _ in range(n)]),
                np.array([rng.choice(((205, 220, 255), (255, 255, 255), (255, 225, 190), (170, 200, 255))) for _ in range(n)]))

    def make_disc(self, day, hour, sunrise, sunset):
        up = sunrise <= hour <= sunset
        done = (hour - sunrise) / (sunset - sunrise) if up else ((hour - sunset) % 24) / (24 - sunset + sunrise)
        cx, cy = 18 + done * (COLS - 36), self.rows * (0.42 - 0.30 * math.sin(math.pi * done))
        lit = sources.moon_phase(day)
        yy, xx = np.mgrid[int(cy) * 2 - 14:int(cy) * 2 + 16, int(cx) - 14:int(cx) + 16]
        x, y = (xx - cx) / 11.5, (yy / 2 + 0.25 - cy) / 5.75
        d = np.hypot(x, y)
        if up:
            rgb = np.array((255.0, 232, 140)) * (1.08 - 0.25 * d[..., None] ** 2)
        else:
            edge = math.cos(2 * math.pi * lit) * np.sqrt(np.clip(1 - y * y, 0, 1))
            bright = x > edge if lit < 0.5 else x < -edge
            crater = sum(np.exp(-((x - a) ** 2 + (y - b) ** 2) / s) for a, b, s in ((-0.3, -0.2, 0.05), (0.35, 0.35, 0.03), (0.1, -0.55, 0.02), (-0.45, 0.4, 0.02)))
            rgb = np.where(bright[..., None], np.array((238.0, 238, 220)) * (1 - 0.3 * np.clip(crater, 0, 1))[..., None], (52, 58, 84))
        shade = 1 if self.icon in ("clear", "partly") else 0.45
        self.sun = (cy, cx) if up else None
        r, c, on, rgb = halves(d <= 1, rgb * shade)
        return dict(r=r + int(cy) - 7, c=c + int(cx) - 14, ch=np.where((r + c) % 3 == 0, ord("%"), ord("@")), rgb=rgb, on=on,
                    fill=1.0, glow=(0.9 if up else 0.45) * shade, body=0.9)

    def make_cloud(self, rng, i, count):
        thick = count > 12
        w, h = rng.randrange(40, 92 if thick else 72), rng.randrange(9, 15 if thick else 13)
        yy, xx = np.mgrid[0:h * 2, 0:w]
        yy = yy / 2
        body = np.zeros((h * 2, w))
        lit = np.zeros((h * 2, w))
        for _ in range(16):  # a heap of round puffs with a flat base, lit from above
            cx, rx = rng.uniform(0.14, 0.86) * w, min(rng.uniform(0.07, 0.17) * w, h * 0.72)
            ry = rx * 0.5 * rng.uniform(0.8, 1.2)
            cy = max(h * 0.86 - ry * 0.4 - rng.random() * h * 0.6 * (1 - abs(cx / w - 0.5) * 2), ry + 0.3)
            puff = 1 - ((xx - cx) / rx) ** 2 - ((yy - cy) / ry) ** 2
            front = puff > body
            body = np.where(front, puff, body)
            lit = np.where(front & (puff > 0), 0.72 - 0.34 * (yy - cy) / ry, lit)
        body *= np.clip((h * 0.95 - yy) / 1.2, 0, 1)
        r, c, on, light = halves(body > 0.03, np.clip(lit, 0.32, 1.1)[..., None] * self.cloud_light)
        edge = np.clip(np.where(on, 1, 0).sum(1) / 2, 0.5, 1)
        soft = np.clip(body.reshape(h, 2, w).max(1)[r, c] * 3.5, 0.25, 0.94)
        ch = np.array([ord(x) for x in ".,:;~+=xoO"])[np.clip(light.mean((1, 2)) / self.cloud_light * 9, 0, 9).astype(int)]
        return {"r": r + rng.randrange(0, 16 if thick else 22), "c": c, "ch": ch, "on": on,
                "rgb": self.cloud_color * light, "fill": (soft * edge)[:, None],
                "x": (i + rng.random() * 0.8) / count * (COLS + 110), "speed": rng.uniform(0.6, 1.5)}

    # -- one frame --

    def frame(self, canvas, t):
        canvas.copy_from(self.still)
        for layer in self.layers:
            self.sky_layer(canvas, t) if layer["kind"] == "sky" else self.scene_layer(canvas, layer, t)
        for spec in self.head.get("particles", "").split():
            name, _, where = spec.partition("@")
            self.particles(canvas, t, name, [float(x) for x in where.split(",")] if where else [])
        if self.sky:
            self.life(canvas, t)
        self.reflect(canvas, t)
        if self.sky:
            self.falling(canvas, t)

    def scene_layer(self, canvas, a, t):
        r, c, ch, rgb = a["r"], a["c"], a["ch"], a["rgb"]
        kind, phase = a["kind"], a.get("phase", 0)
        if "n" in a and int(t * a.get("fps", 4)) % int(a["n"]) != int(a["i"]):
            return
        if kind == "sway":
            up = a["up"] if "up" in a else ((a["r0"] + a["h"] - 1 - r) / max(a["h"] - 1, 1)) ** 1.4
            swing = np.sin(t * (0.9 + 0.35 * self.wind) + phase + c * a.get("wave", 0.02))
            gust = 0.45 * math.sin(t * 0.23 + phase * 0.3) * self.wind
            c = c + np.rint(a.get("amp", 1.6) * min(self.wind, 1.7) * up * (swing + gust))
        elif kind == "bob":
            r = r + round(a.get("amp", 1) * math.sin(2 * math.pi * t / a.get("period", 6) + phase))
        elif kind == "fly":
            c0, w = a.get("x", a["c0"]), a.get("span", a["w"])  # shared by all frames of one figure
            span = COLS + w + a.get("gap", 40)
            speed = a.get("speed", 8)
            start = c0 + w if speed > 0 else COLS - c0
            moved = (start + abs(speed) * t) % span
            along = c - c0
            c = along + int(moved - w if speed > 0 else COLS - moved)
            r = r + round(a.get("bob", 0) * math.sin(t * 0.8 + phase))
            if "wiggle" in a:  # a long body swimming in waves
                r = r + np.rint(a["wiggle"] * np.sin(along * a.get("wave", 0.15) + t * 3 * (1 if speed < 0 else -1) + phase)).astype(int)
        elif kind == "scroll":
            c = (c - int(t * a.get("speed", 4))) % COLS
        elif kind in ("flow", "fall"):
            if "grid" not in a:
                a["grid"] = np.full((a["h"], a["w"]), -1)
                a["grid"][r - a["r0"], c - a["c0"]] = np.arange(len(r))
            row, col = r - a["r0"], c - a["c0"]
            if kind == "flow":
                drift = (t * a.get("speed", 3) * (0.75 + 0.5 * np.abs(np.sin(row * 2.4))) + 1.5 * np.sin(t * 0.7 + row)).astype(int)
                source = a["grid"][row, (col - drift) % a["w"]]
            else:  # falling water or lava
                drift = (t * a.get("speed", 14) * (0.8 + 0.4 * np.abs(np.sin(col * 2.4)))).astype(int)
                source = a["grid"][(row - drift) % a["h"], col]
            source = np.where(source < 0, np.arange(len(r)), source)
            ch, rgb = ch[source], rgb[source] * (0.88 + 0.16 * np.sin(col * 0.35 - t * 1.6 + row))[:, None, None]
        elif kind == "shimmer":
            wave = np.sin(c * 0.13 + r * 0.1 - t * a.get("speed", 1)) * np.sin(c * 0.05 + t * 0.37 * a.get("speed", 1))
            rgb = rgb * (0.72 + 0.38 * wave)[(slice(None),) + (None,) * (rgb.ndim - 1)]
            r = r + np.rint(a.get("amp", 0) * np.sin(c * 0.06 + t * 0.5))
        elif kind == "flicker":
            storm = 0.35 if self.icon == "storm" else 0
            rgb = rgb * (0.88 + 0.1 * math.sin(t * 5.3 + phase) + 0.08 * math.sin(t * 13.7 + phase * 2)
                         - storm * (math.sin(t * 1.9 + phase) > 0.93))
        elif kind == "blink":
            if (t + phase) % a.get("period", 6) < a.get("off", 0.3):
                return
        if "dry" in a:  # no flowers on water
            ok = canvas.water[r.astype(int).clip(0, self.rows - 1), c.astype(int).clip(0, COLS - 1)] == 0
            r, c, ch, rgb = r[ok], c[ok], ch[ok], rgb[ok]
        glow, fill = a.get("glow", 0), a.get("fill", 0.4 if kind == "shimmer" else 1.0)
        canvas.put(r, c, ch, rgb, fill, glow, a["r0"] if "mirror" in a else 0, on=a["on"])
        if "shine" in a:
            s = a["shine"]
            canvas.put(r[s], c[s], ch[s], rgb[s], 0, 0.9 * self.lamps, on=a["on"][s])

    def reflect(self, canvas, t):
        """Water mirrors what stands above its waterline, broken up by ripples."""
        r, c = np.nonzero(canvas.water)
        if not len(r):
            return
        depth = r - canvas.water[r, c]
        up = np.clip(canvas.water[r, c] - 1 - (depth * 2.2 + np.sin(depth * 1.7 + t * 2.1)).astype(int), 0, None)
        side = np.clip(c + np.rint((1 + depth * 0.12) * np.sin(depth * 1.3 - t * 1.8 + c * 0.05)).astype(int), 0, COLS - 1)
        seen = canvas.bg[up, side][:, ::-1]
        glint = (0.62 - 0.012 * np.clip(depth, 0, 25))[:, None]
        canvas.bg[r, c] = canvas.bg[r, c] * (1 - glint[..., None]) + seen * glint[..., None] * 0.9
        canvas.fg[r, c] = canvas.fg[r, c] * (1 - glint) + (seen.mean(1) * 1.35 + 14) * glint
        canvas.light[r, c] += canvas.light[up, side] * 0.45

    def sky_layer(self, canvas, t):
        if self.stars:
            r, c, ch, n, tone = self.stars
            glow = 0.45 + 0.4 * np.sin(t * 0.8 + n * 7) * np.sin(t * 0.31 + n)
            canvas.put(r, c, ch, tone * np.clip(glow + 0.2, 0.15, 1)[:, None], 0, 0.25)
            slot, into = divmod(t, 23)  # now and then a shooting star
            rng = random.Random(int(slot))
            if self.phase == "night" and into < 0.9:
                i = np.arange(14)
                x, y = rng.randrange(60, 290) - into * 70, rng.randrange(3, 18) + into * 14
                canvas.put(y - i * 0.2, x + i, ord("-"), np.array([255, 255, 255]) * (1 - i[:, None] / 15), 0, 0.7)
        if self.disc:
            if self.sun and self.icon in ("clear", "partly"):  # slowly turning rays
                yy, xx = np.mgrid[-15:16, -30:31]
                far, turn = np.hypot(xx / 11.5, yy / 5.75), np.arctan2(yy * 2, xx)
                on = (far > 1.25) & (far < 2.1 + 0.35 * np.sin(t * 0.7)) & (np.sin(turn * 9 + t * 0.25) > 0.72)
                canvas.put(self.sun[0] + yy[on], self.sun[1] + xx[on], np.where(far[on] < 1.6, ord("+"), ord(".")),
                           np.array([255, 220, 130]) * (1.3 - 0.4 * far[on])[:, None])
            canvas.put(**self.disc)
        slot, into = divmod(t, 19)
        bolt = self.icon == "storm" and into < 0.5
        for cloud in self.clouds:
            x = (cloud["x"] + t * cloud["speed"] * self.wind) % (COLS + 110) - 96
            canvas.put(cloud["r"], cloud["c"] + int(x), cloud["ch"], cloud["rgb"] * (1.35 if bolt else 1), cloud["fill"], body=0.9, on=cloud["on"])
        if bolt:
            rng = random.Random(int(slot))
            c = rng.randrange(30, COLS - 30)
            for r in range(10, 42):
                step = rng.choice((-1, 0, 1))
                c += step
                canvas.put([r], [c], ord("\\|/"[1 - step]) if step else ord("|"), (235, 235, 255), 0, 2.6 * (1 - into))

    def drops(self, n, seed):
        rng = np.random.default_rng(seed)
        return rng.random(n), rng.random(n), rng.random(n)

    def falling(self, canvas, t):
        rows = self.rows
        yy, xx = np.mgrid[0:rows, 0:COLS]
        low = np.clip((yy / rows - 0.35) * 1.8, 0, 1)
        if self.icon == "fog" or self.phase == "dawn":
            waves = (np.sin(xx * 0.022 - t * 0.09 * self.wind + yy * 0.05) + np.sin(xx * 0.051 + yy * 0.17 - t * 0.14)
                     + np.sin(yy * 0.31 + xx * 0.013 + t * 0.06))
            thick = 0.62 if self.icon == "fog" else 0.26
            canvas.mist(np.clip(thick * low * (0.75 + 0.22 * waves), 0, 0.85), np.array([188, 198, 210]) * self.tint)
        if self.icon in ("rain", "storm"):
            canvas.mist(low * 0.2, np.array([120, 140, 165]) * self.tint)
            slant = 0.3 * (self.wind - 0.5)
            for near, count, speed, length in ((0, 330, 34, 2), (1, 170, 62, 4)):
                a, b, v = self.drops(int(count * self.amount), 1 + near)
                y = (b * (rows + 8) + t * speed * (1 + 0.35 * v)) % (rows + 8)
                for tail in range(length):
                    canvas.put(y - tail, (a * COLS - (y - tail) * slant) % COLS, ord("/") if self.wind > 1.1 else ord("|"),
                               np.array([165, 205, 250]) * ((0.5 + 0.4 * near + 0.1 * v) * (1 - tail / length * 0.7))[:, None])
            a, b, v = self.drops(int(110 * self.amount), int(t * 6))  # splashes
            canvas.put(rows * (0.84 + 0.15 * b), a * COLS, np.array([ord(k) for k in ".o'\""])[(v * 4).astype(int)], (190, 220, 250))
        elif self.icon == "snow":
            canvas.mist(low * 0.14, np.array([205, 215, 232]) * self.tint)
            for depth, (count, speed, chars) in enumerate(((420, 4, ".."), (240, 7, "+*"), (90, 11, "*@"))):
                a, b, v = self.drops(int(count * self.amount), 2 + depth)
                y = (b * rows + t * speed * (1 + 0.4 * v)) % rows
                x = (a * COLS - t * (self.wind - 0.4) * speed * 0.7 + (1.5 + depth) * np.sin(t * 0.9 + a * 40)) % COLS
                canvas.put(y, x, np.array([ord(k) for k in chars])[(v * 2).astype(int)], np.array([248, 251, 255]) * (0.62 + 0.19 * depth))

    def life(self, canvas, t):
        """Leaves, petals, fireflies and birds."""
        if not self.seasonal:
            return
        rows, calm = self.rows, self.icon in ("clear", "partly", "cloud")
        if self.foliage and self.season in ("autumn", "spring"):
            autumn = self.season == "autumn"
            a, b, v = self.drops(95 if autumn else 60, 5)
            y = (b * 54 + t * (2.2 + 2.2 * v)) % 54
            x = (a * COLS + t * self.wind * (2 + 2.6 * v) + 4 * np.sin(t * 1.1 + a * 30)) % COLS
            colors = np.array(((245, 150, 50), (215, 85, 45), (245, 200, 80)) if autumn else
                              ((255, 175, 210), (255, 225, 240), (250, 160, 195)))
            canvas.put(rows - 55 + y, x, np.where(np.sin(t * 3 + v * 20) > 0, ord("*"), ord("~" if autumn else "'")),
                       colors[(v * 3).astype(int)] * self.tint)
        if self.season == "summer" and self.phase in ("night", "dusk") and calm:
            a, b, v = self.drops(70, 6)
            glow = np.clip(np.sin(t * 1.3 + v * 50), 0, 1)
            on = glow > 0.15
            canvas.put((rows * (0.62 + 0.3 * b) + 3 * np.sin(t * 0.5 + v * 9))[on], (a * COLS + 8 * np.sin(t * 0.3 + b * 20))[on],
                       ord("*"), np.array([215, 255, 110]) * glow[on][:, None], 0, 1.3)
        if self.phase != "night" and calm and self.head.get("birds") != "off" and self.season != "winter":
            for flock in range(2):
                x = (t * 7.5 + flock * 230) % (COLS + 200) - 20
                y = 17 + flock * 9 + 2 * math.sin(t * 0.2 + flock)
                for i, (dx, dy) in enumerate(((0, 0), (-4, 1), (-4, -1), (-8, 2), (-8, -2))[:5 - 2 * flock]):
                    wings = "\\v/" if int(t * 3 + i) % 2 else "-v-"
                    canvas.text(y + dy, x + dx, wings, (170, 185, 205) if self.phase == "day" else (150, 125, 140))

    def particles(self, canvas, t, name, at):
        rows = self.rows
        if name == "smoke":
            n = 26
            age = (t * 0.16 + np.arange(n) / n) % 1
            r = rows - SCENE_ROWS + at[1] - age * 19
            c = at[0] + age**1.3 * 18 * self.wind + 1.6 * np.minimum(age * 4, 1) * np.sin(age * 9 + t * 0.6)  # steady at the chimney
            for dx in (-1, 0, 1):
                canvas.put(r + 0.4 * dx, c + dx * (1 + age), np.array([ord(x) for x in "O0oo*~.."])[(age * 8).astype(int)],
                           (np.array([205, 205, 215]) * self.tint) * (1 - 0.6 * age)[:, None], 0.5 * (1 - age)[:, None])
        elif name == "bubbles":
            a, b, v = self.drops(110, 8)
            y = (b * rows - t * (3 + 5 * v)) % rows
            canvas.put(y, (a * COLS + 1.6 * np.sin(t * 1.4 + a * 40)) % COLS, np.array([ord(x) for x in ".oO"])[(v * 3).astype(int)],
                       np.array([165, 225, 245]) * (0.5 + 0.5 * v)[:, None], 0, 0.15)
        elif name == "plankton":
            a, b, v = self.drops(120, 12)
            blink = np.clip(np.sin(t * 0.9 + v * 40), 0, 1)
            canvas.put(rows * b + 2 * np.sin(t * 0.3 + a * 20), (a * COLS + t * (0.6 + v)) % COLS, ord("."),
                       np.array([150, 255, 230]) * (0.25 + 0.75 * blink)[:, None], 0, 0.8)
        elif name == "embers":
            a, b, v = self.drops(190, 9)
            y = (b * rows - t * (3.5 + 6 * v)) % rows
            canvas.put(y, (a * COLS + 3 * np.sin(t * 0.9 + b * 30)) % COLS, np.array([ord(x) for x in ".*'"])[(v * 3).astype(int)],
                       np.array([255, 150, 50]) * np.clip(0.45 + y / rows * 0.7, 0, 1)[:, None], 0, 0.9)
        elif name == "spores":
            a, b, v = self.drops(95, 10)
            canvas.put(rows * (0.5 + 0.42 * b) + 2 * np.sin(t * 0.4 + a * 20), (a * COLS + t * self.wind * (0.8 + v)) % COLS,
                       ord("."), np.array([255, 225, 140]) * (0.55 + 0.45 * np.sin(t + v * 30))[:, None], 0, 0.7)
        elif name == "dust":
            a, b, v = self.drops(150, 11)
            canvas.put(rows * (0.62 + 0.36 * b), (a * COLS + t * self.wind * (8 + 12 * v)) % COLS,
                       np.where(v < 0.5, ord("."), ord("-")), np.array([225, 150, 100]) * self.tint * (0.5 + 0.5 * v)[:, None])
        elif name == "meteor":
            slot, into = divmod(t, 31)
            if into < 1.6:
                rng = random.Random(int(slot))
                i = np.arange(24)
                x, y = rng.randrange(160, 300) - into * 70, rng.randrange(3, 10) + into * 17
                canvas.put(y - i * 0.24, x + i, np.where(i < 2, ord("@"), ord("=")), np.array([255, 190, 110]) * (1 - i[:, None] / 26), 0, 1.4)


def halves(mask, rgb):
    """Pixels in half-character rows -> cells: row, column, which halves exist, colours."""
    h, w = mask.shape
    on = mask.reshape(h // 2, 2, w).transpose(0, 2, 1)
    pair = np.broadcast_to(rgb, (h, w, rgb.shape[-1])).reshape(h // 2, 2, w, -1).transpose(0, 2, 1, 3)
    r, c = np.nonzero(on.any(2))
    return r, c, on[r, c], pair[r, c]


def renderer():
    """Load render.c, compiling it first if needed."""
    source, library = HERE / "render.c", HERE / "render.so"
    if not library.exists() or library.stat().st_mtime < source.stat().st_mtime:
        tmp = HERE / f"render.{os.getpid()}.tmp"
        subprocess.run(["cc", "-O3", "-march=native", "-ffast-math", "-fopenmp", "-shared", "-fPIC", "-o", tmp, source], check=True)
        tmp.replace(library)
    return ctypes.CDLL(str(library))


def blur_matrix(n, sigma):
    d = np.arange(n)[:, None] - np.arange(n)[None]
    m = np.exp(-0.5 * (d / sigma) ** 2) / (sigma * math.sqrt(2 * math.pi))
    return np.where(m > 1e-6, m, 0).astype(np.float32)  # tiny numbers would be very slow


class Screen:
    """Turns a Canvas into pixels: characters, then glow, then the overlay picture on top."""

    def __init__(self, width, height, font):
        self.lib = renderer()
        self.cw = max(round(width / COLS), 2)
        self.chh = self.cw * 2
        self.width = self.cw * COLS
        self.height = round(self.width * height / width)
        self.rows = math.ceil(self.height / self.chh)
        self.font = font
        self.atlas = np.zeros((128, self.chh, self.cw), np.uint8)
        for code in range(33, 127):
            self.atlas[code] = self.glyph(chr(code))
        self.out = np.zeros((self.height, self.width, 4), np.uint8)
        self.blurs = [(blur_matrix(self.rows, s), blur_matrix(COLS, s * 2), gain) for s, gain in ((1.2, 0.5), (5, 1.5))]

    def glyph(self, char):
        surface = cairo.ImageSurface(cairo.FORMAT_A8, self.cw, self.chh)
        cr = cairo.Context(surface)
        set_font(cr, self.font, self.cw)
        cr.move_to(0, round(self.chh * 0.76))
        cr.show_text(char)
        surface.flush()
        return np.frombuffer(surface.get_data(), np.uint8).reshape(self.chh, surface.get_stride())[:, :self.cw]

    def paint(self, canvas, overlay=None):
        """overlay: object with `pixels`, `areas` (x, y, w, h) and `light` (rows x COLS x 3)."""
        source = np.minimum(canvas.light + overlay.light if overlay else canvas.light, 400)
        light = np.empty_like(canvas.light)
        for k in range(3):
            one = np.ascontiguousarray(source[..., k], np.float32)
            light[..., k] = np.minimum(sum(np.minimum(down @ one @ across, 255) * gain for down, across, gain in self.blurs), 230)
        glyphs = np.ascontiguousarray(np.where(canvas.ch < 128, canvas.ch, 0), np.uint16)
        p = lambda a: a.ctypes.data_as(ctypes.c_void_p)
        self.lib.render(self.rows, COLS, self.cw, self.chh, p(self.atlas), p(glyphs), p(canvas.fg), p(canvas.bg), p(light),
                        self.rows * self.chh - self.height, self.height, p(self.out))
        for x, y, w, h in overlay.areas if overlay else ():
            self.lib.blend(p(self.out), p(overlay.pixels), self.width, x, y, w, h)
        return self.out


def set_font(cr, name, advance):
    """Select a monospace font so that every character is exactly `advance` pixels wide."""
    cr.select_font_face(name, cairo.FONT_SLANT_NORMAL, cairo.FONT_WEIGHT_BOLD)
    options = cairo.FontOptions()
    options.set_hint_metrics(cairo.HINT_METRICS_OFF)
    options.set_antialias(cairo.ANTIALIAS_GRAY)
    cr.set_font_options(options)
    cr.set_font_size(100)
    cr.set_font_size(1000 * advance / cr.text_extents("M" * 10).x_advance)
