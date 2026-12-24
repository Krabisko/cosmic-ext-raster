"""Painting toolkit for make_scenes.py: shapes and textures on a canvas that is turned into characters.

The canvas is 960x528 pixels. Each scene is saved twice: with 480 characters per line, and with 640 for
the pixel style. Every character has two colours, for its upper and lower half.
Things that move are painted inside `with s.move(kind, ...)`; the kinds are explained in docs/SCENES.md:
sway, bob, orbit, fly, drop, scroll, flow, fall, swirl, shimmer, pulse, flicker, blink.
"""
import math
import os
import random
from contextlib import contextmanager
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

W, H = 960, 528
ASCII, PIXELS = 480, 640  # characters per line
YY, XX = np.mgrid[0:H, 0:W]
RAMP = " .',:;~+=icvzxunXaeoZOQ0#%&8@"
KEYS = "".join(chr(i) for i in [*range(33, 127), *range(0xC0, 0x180), *range(0x180, 0x250), *range(0x400, 0x530)] if chr(i) not in "-=" and (i < 0x180 or chr(i).isalnum()))
OUT = Path(os.environ.get("SCENE_FOLDER") or Path(__file__).parent.parent / "scenes")
LAMP = (255, 222, 112)


def mix(a, b, f):
    return tuple(x * (1 - f) + y * f for x, y in zip(a, b))


def dim(color, f):
    return tuple(min(x * f, 255) for x in color)


def ints(color):
    return tuple(int(min(max(x, 0), 255)) for x in color)


def curve(points, n=40):
    """Smooth line through the given points (Catmull-Rom)."""
    p = np.array([points[0], *points, points[-1]], float)
    out = []
    for i in range(1, len(p) - 2):
        t = np.linspace(0, 1, n // (len(p) - 3) + 2)[:-1, None]
        a, b, c, d = p[i - 1:i + 3]
        out.append(0.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t**2 + (3 * b - a - 3 * c + d) * t**3))
    return np.vstack(out + [p[-1:]])


class Scene:
    def __init__(self, seed):
        self.img = Image.new("RGBA", (W, H), (0, 0, 0, 0))
        self.rng = random.Random(seed)
        self.np = np.random.default_rng(seed)
        self.layers, self.moving, self.groups = [], False, 0

    # -- layers --

    def flush(self, kind="static", attrs=None):
        """Close the current canvas as one layer and start an empty one on top."""
        if self.img.getbbox():
            self.layers.append((kind, attrs or {}, self.img))
        self.img = Image.new("RGBA", (W, H), (0, 0, 0, 0))

    @contextmanager
    def move(self, kind, **attrs):
        if self.moving:  # part of something that already moves as a whole
            yield
            return
        self.flush()
        self.moving = True
        yield
        self.moving = False
        attrs.setdefault("phase", round(self.rng.random() * 6.28, 2))
        self.flush(kind, attrs)

    def frames(self, fps, draws, kind="static", **attrs):
        """Animation from several drawings shown in turn; the whole figure may also fly or bob."""
        self.groups += 1
        attrs.setdefault("phase", round(self.rng.random() * 6.28, 2))
        for i, draw in enumerate(draws):
            with self.move(kind, n=len(draws), i=i, fps=fps, group=self.groups, **attrs):
                draw()

    def sky(self):
        """Sun, moon and clouds go here: in front of what is painted already."""
        self.flush()
        self.layers.append(("sky", {}, None))

    def text(self, x, y, lines, color, kind="static", **attrs):
        """Writing that can be read, with its top left corner at pixel x, y: real characters, or tiny painted letters
        (6 x 9 pixels each) in the pixel style."""
        self.flush()
        self.layers.append((kind, attrs, (x, y, [lines] if isinstance(lines, str) else lines, ints(color))))

    # -- masks and textures --

    def field(self, sx, sy=None, octaves=2):
        """Smooth noise 0..1 with blobs of about sx by sy pixels."""
        sy = sy or sx
        total, weight, gain = 0, 0, 1.0
        for _ in range(octaves):
            small = self.np.random((max(int(H / sy) + 2, 2), max(int(W / sx) + 2, 2))) * 255
            total = total + gain * np.asarray(Image.fromarray(small.astype("uint8")).resize((W, H), Image.BICUBIC), float) / 255
            weight, gain, sx, sy = weight + gain, gain / 2, max(sx / 2, 3), max(sy / 2, 3)
        return np.clip(total / weight, 0, 1)

    def poly_mask(self, pts):
        m = Image.new("L", (W, H))
        ImageDraw.Draw(m).polygon([tuple(p) for p in pts], fill=255)
        return np.asarray(m, float) / 255

    def paint(self, mask, rgb):
        """Put rgb (one colour or H x W x 3) on the canvas where mask (0..1) is set."""
        rgb = np.broadcast_to(np.asarray(rgb, float), (H, W, 3))
        layer = np.dstack([np.clip(rgb, 0, 255), np.clip(mask, 0, 1) * 255]).astype("uint8")
        self.img.alpha_composite(Image.fromarray(layer, "RGBA"))

    def fade(self, color, amount):
        """Haze: pull what is already painted towards a colour."""
        a = np.asarray(self.img, float).copy()
        amount = np.broadcast_to(amount, (H, W))[..., None]
        a[..., :3] = a[..., :3] * (1 - amount) + np.array(color, float) * amount
        self.img = Image.fromarray(a.astype("uint8"), "RGBA")

    def shadow(self, mask, amount):
        self.fade((8, 8, 24), np.clip(mask, 0, 1) * amount)

    # -- simple shapes --

    @property
    def d(self):
        return ImageDraw.Draw(self.img)

    def poly(self, pts, color, bottom=None):
        if bottom is None:
            self.d.polygon([tuple(p) for p in pts], fill=ints(color) + (255,))
            return
        y0, y1 = min(p[1] for p in pts), max(p[1] for p in pts)
        f = np.clip((YY - y0) / max(y1 - y0, 1), 0, 1)[..., None]
        self.paint(self.poly_mask(pts), np.array(color) * (1 - f) + np.array(bottom) * f)

    def rect(self, x, y, w, h, color, bottom=None):
        if bottom is None:
            self.d.rectangle([x, y, x + w - 1, y + h - 1], fill=ints(color) + (255,))
        else:
            self.poly([(x, y), (x + w, y), (x + w, y + h), (x, y + h)], color, bottom)

    def oval(self, x, y, rx, ry, color):
        self.d.ellipse([x - rx, y - ry, x + rx, y + ry], fill=ints(color) + (255,))

    def erase(self, pts):
        self.d.polygon([tuple(p) for p in pts], fill=(0, 0, 0, 0))

    def stroke(self, pts, color, width=4):
        self.d.line([tuple(p) for p in pts], fill=ints(color) + (255,), width=int(width), joint="curve")

    def glow(self, cx, cy, r, color, strength=0.7):
        d = np.hypot(XX - cx, YY - cy) / r
        self.paint(strength * np.clip(1 - d, 0, 1) ** 1.5, color)

    # -- shaded shapes --

    def ball(self, cx, cy, r, color, light=(-0.6, -0.6), bands=0.0, ry=None, tex=0.0, cut=None):
        nx, ny = (XX - cx) / r, (YY - cy) / (ry or r)
        d = nx**2 + ny**2
        nz = np.sqrt(np.clip(1 - d, 0, 1))
        shade = np.clip(0.18 + 0.92 * (nx * light[0] + ny * light[1] + nz * 0.6), 0.14, 1.3)
        shade = shade * (1 + bands * np.sin(ny * 13 + nx * 1.5))
        if tex:
            shade = shade * (1 + tex * (self.field(r * 0.45, r * 0.3, 3) - 0.5) * 2)
        mask = d <= 1
        if cut is not None:
            mask = mask & (YY <= cut)
        self.paint(mask, np.array(color) * shade[..., None])

    def tube(self, pts, width, color):
        """Rounded pipe, branch or limb along a path."""
        pts = np.asarray(pts, float)
        self.stroke(pts, dim(color, 0.5), width)
        self.stroke(pts - width * 0.12, color, max(width * 0.68, 2))
        self.stroke(pts - width * 0.24, dim(color, 1.35), max(width * 0.24, 1))

    def taper(self, pts, start, end, color, tip=None):
        """Tentacle, rib or horn: a path that gets thinner."""
        pts = curve(pts, 60) if len(pts) < 12 else np.asarray(pts, float)
        n = len(pts)
        for shift, tone, size in ((0, 0.5, 1.0), (0.14, 1.0, 0.72), (0.3, 1.35, 0.3)):
            for i, (x, y) in enumerate(pts):
                f = i / (n - 1)
                r = (start * (1 - f) + end * f) / 2
                c = mix(color, tip, f) if tip else color
                rr = max(r * size, 0.8)
                self.oval(x - r * shift, y - r * shift, rr, rr, dim(c, tone))

    def cylinder(self, x, y, w, h, color, dark=0.35, blocks=None):
        """Upright round body standing with its top left corner at x, y."""
        u = (XX - x) / w
        shade = np.clip(1.12 - (1 - dark) * np.abs(u - 0.32) ** 1.4 * 1.9, dark, 1.2)
        if blocks:
            shade = shade * self.blocks(*blocks)
        self.paint((u >= 0) & (u < 1) & (YY >= y) & (YY < y + h), np.array(color) * shade[..., None])

    def cone(self, x, y, w, h, color):
        """Pointed roof with its base corners at x and x+w on line y."""
        m = self.poly_mask([(x, y), (x + w / 2, y - h), (x + w, y)])
        half = np.clip((YY - (y - h)) / h, 0.02, 1) * w / 2
        u = np.clip((XX - x - w / 2) / half, -1, 1)
        tiles = self.blocks(9, 6, 0.16)
        self.paint(m, np.array(color) * (np.clip(0.92 - 0.55 * (u + 0.35), 0.3, 1.2) * tiles)[..., None])

    def blocks(self, bw, bh, spread=0.2):
        """Masonry, planks or tiles: brightness that varies per block, with dark joints."""
        row = (YY // bh).astype(int)
        shift = (row % 2) * bw // 2
        col = ((XX + shift) // bw).astype(int)
        tone = self.np.random((H // bh + 2, W // bw + 3))[row, col]
        joint = (YY % bh == 0) | ((XX + shift) % bw == 0)
        return (1 - spread + 2 * spread * tone) * np.where(joint, 0.78, 1.0)

    def wall(self, x, y, w, h, color, bw=15, bh=8, spread=0.18, light=(1.08, 0.8)):
        """Flat masonry, a little darker towards the right."""
        shade = self.blocks(bw, bh, spread) * np.interp(XX, (x, x + w), light)
        self.paint((XX >= x) & (XX < x + w) & (YY >= y) & (YY < y + h), np.array(color) * shade[..., None])

    def tiles(self, pts, color, bw=9, bh=6, spread=0.2):
        """Roof area covered with shingles."""
        self.paint(self.poly_mask(pts), np.array(color) * self.blocks(bw, bh, spread)[..., None])

    def window(self, x, y, w, h, color=LAMP, frame=(90, 62, 44), bars=True):
        self.rect(x - 3, y - 3, w + 6, h + 6, frame)
        self.rect(x, y, w, h, color)
        if bars:
            self.rect(x + w / 2 - 1, y, 2, h, frame)
            self.rect(x, y + h / 2 - 1, w, 2, frame)

    # -- nature --

    def line(self, base, amp, rough=0.55, first=3):
        """A wavy horizon: one y value per column."""
        x = np.linspace(0, 1, W)
        y = np.zeros(W)
        freq, a = first, 1.0
        for _ in range(6):
            knots = self.np.uniform(-1, 1, int(freq) + 2)
            y += a * np.interp(x * freq, np.arange(len(knots)), knots)
            freq, a = freq * 2, a * rough
        return base - amp * y / 1.6

    def land(self, top, near, far, tex=0.22, grain=(22, 9), depth=170):
        """Ground below a horizon, fading from `near` at the edge to `far` lower down."""
        f = np.clip((YY - top[None, :]) / depth, 0, 1)[..., None]
        rgb = np.array(near) * (1 - f) + np.array(far) * f
        shade = 1 + tex * 2 * (self.field(*grain, 3) - 0.5)
        self.paint(YY >= top[None, :], rgb * shade[..., None])

    def mountain(self, top, color, snow=None, snow_line=90, size=46, light=1.0):
        """Rocky range: ridges catch light on their left side, snow lies near the top."""
        depth = YY - top[None, :]
        rock = self.field(size, size * 1.7, 3)
        warp = np.roll(rock, 7, 1) - np.roll(rock, -7, 1) + 0.5 * (np.roll(rock, 5, 0) - np.roll(rock, -5, 0))
        slope = np.convolve(np.gradient(top), np.ones(30) / 30, "same")[None, :]
        shade = np.clip(0.78 - light * (3.4 * warp + 0.45 * slope), 0.32, 1.35) * (1 - np.clip(depth / 420, 0, 0.45))
        rgb = np.array(color) * shade[..., None]
        if snow is not None:
            cover = depth < snow_line * (0.35 + 1.3 * rock) * (1.0 - 0.9 * np.clip(warp * 5, -0.5, 0.7))
            rgb = np.where(cover[..., None], np.array(snow) * np.clip(shade + 0.22, 0.5, 1.12)[..., None], rgb)
        self.paint(depth >= 0, rgb)

    def mesa(self, x0, x1, top, base, color, lean=14):
        """Flat-topped cliff with layers of rock."""
        n = 9
        ys = np.linspace(top, base, n)
        jag = lambda: self.rng.uniform(-6, 6)
        left = [(x0 - lean * i / n + jag(), y) for i, y in enumerate(ys)]
        right = [(x1 + lean * i / n + jag(), y) for i, y in enumerate(ys)]
        strata = 0.72 + 0.5 * self.field(500, 9, 2)
        cracks = 0.8 + 0.4 * self.field(16, 90, 2)
        side = np.interp(XX, (x0 - lean, x0 + (x1 - x0) * 0.35, x1 + lean), (1.18, 1.0, 0.5))
        self.paint(self.poly_mask(left + right[::-1]), np.array(color) * (strata * cracks * side)[..., None])
        self.rect(x0 + 3, top - 2, x1 - x0 - 6, 5, dim(color, 1.35))

    def lump(self, cx, cy, rx, ry, color, rough=0.2, tex=0.5, grain=12, light=(-0.55, -0.7)):
        """Irregular rounded thing: boulder, coral head, bush."""
        a = np.arctan2(YY - cy, XX - cx)
        edge = 1 + sum(rough / k * math.sin(self.rng.random() * 6.28) * np.sin(k * a + self.rng.random() * 6.28) for k in (2, 3, 5, 8))
        nx, ny = (XX - cx) / (rx * edge), (YY - cy) / (ry * edge)
        d = nx**2 + ny**2
        nz = np.sqrt(np.clip(1 - d, 0, 1))
        bump = self.field(grain, grain, 2)
        relief = (np.roll(bump, 2, 1) - np.roll(bump, -2, 1)) + (np.roll(bump, 2, 0) - np.roll(bump, -2, 0))
        shade = np.clip(0.34 + 0.8 * (nx * light[0] + ny * light[1] + nz * 0.6) - tex * relief * 2.4, 0.27, 1.4)
        self.paint(d <= 1, np.array(color) * shade[..., None])

    def tree(self, x, y, h, color, trunk=(118, 78, 48), spread=1.0, amp=1.6, foliage="leaf"):
        """Broadleaf tree made of clumps, darker below."""
        with self.move("sway", foliage=foliage, amp=amp):
            self.taper([(x, y), (x + h * 0.02, y - h * 0.3), (x - h * 0.02, y - h * 0.6)], h * 0.12, h * 0.06, trunk)
            for side in (-1, 1):
                self.taper([(x, y - h * 0.38), (x + side * h * 0.16, y - h * 0.58)], h * 0.05, h * 0.03, trunk)
            spots = [(-0.24, 0.52, 0.17, 0.7), (0.25, 0.54, 0.17, 0.62), (0.0, 0.55, 0.2, 0.78), (-0.17, 0.7, 0.18, 0.95),
                     (0.17, 0.72, 0.17, 0.88), (0.0, 0.84, 0.17, 1.12)]
            for dx, dy, r, tone in spots:
                self.lump(x + dx * h * spread, y - dy * h, r * h * (0.6 + 0.4 * spread) * 1.1, r * h, dim(color, tone), 0.16, 0.75, 9)

    def pine(self, x, y, h, color, snow=None, amp=1.6):
        with self.move("sway", foliage="pine", amp=amp):
            self.rect(x - h * 0.03, y - h * 0.14, h * 0.06, h * 0.16, (105, 72, 48))
            tiers = 6
            for i in range(tiers):
                top, w = y - h + i * h * 0.145, h * (0.07 + 0.042 * i)
                low = top + h * 0.24
                n = 4
                left = [(x - w * (k + 1) / n, low - (h * 0.035 if k % 2 == 0 else 0) - (n - 1 - k) * h * 0.012) for k in range(n)]
                right = [(2 * x - px, py) for px, py in left]
                tone = 1.05 - 0.07 * i
                self.poly([(x, top)] + left[::-1] + [(x, low)], dim(color, tone))
                self.poly([(x, top)] + right[::-1] + [(x, low)], dim(color, tone * 0.45))
                if snow:
                    self.poly([(x, top), (x - w * 0.75, low - h * 0.07), (x - w * 0.3, low - h * 0.1), (x + w * 0.15, top + h * 0.1)], snow)

    def palm(self, x, y, h, color, trunk=(150, 112, 76), lean=0.12):
        with self.move("sway", amp=1.8):
            head = (x + lean * h, y - h)
            self.taper([(x, y), (x + lean * h * 0.35, y - h * 0.5), head], h * 0.09, h * 0.055, trunk)
            for k, a in enumerate((-175, -150, -118, -88, -60, -30, -5, 18, 162)):
                t = math.radians(a)
                r = h * 0.46
                tip = (head[0] + r * math.cos(t), head[1] + r * 0.62 * math.sin(t) + r * 0.36)
                mid = (head[0] + r * 0.55 * math.cos(t), head[1] + r * 0.62 * math.sin(t) - r * 0.08)
                self.taper([head, mid, tip], h * 0.075, h * 0.015, dim(color, 0.7 + 0.07 * k))

    def grass(self, y, colors, h=12, step=5, amp=1.1, x0=0, x1=W, jitter=4):
        """A band of blades that bends in the wind."""
        with self.move("sway", amp=amp, wave=0.06):
            for x in range(x0, x1, step):
                px = x + self.rng.randrange(-2, 3)
                base = (y[min(max(px, 0), W - 1)] if hasattr(y, "__len__") else y) + self.rng.uniform(-jitter, jitter)
                tall = h * self.rng.uniform(0.6, 1.25)
                self.poly([(px - 2, base + 3), (px + self.rng.uniform(-4, 4), base - tall), (px + 3, base + 3)], self.rng.choice(colors))

    def crystal(self, x, y, h, color, n=4, lean=0.35, glow=0.45):
        with self.move("shimmer", speed=1.2, amp=0, fill=1, glow=glow):
            for i in range(n):
                f = (i - (n - 1) / 2) / max(n / 2, 1)
                tall, w = h * (1 - 0.5 * abs(f)), h * 0.12
                bx, tx = x + f * h * 0.3, x + f * h * (0.3 + lean)
                self.poly([(bx - w, y), (tx - w * 0.8, y - tall * 0.8), (tx, y - tall), (bx, y)], dim(color, 1.15))
                self.poly([(bx, y), (tx, y - tall), (tx + w * 0.8, y - tall * 0.75), (bx + w, y)], dim(color, 0.5))

    def fire(self, x, y, size, colors=((255, 110, 30), (255, 185, 50), (255, 240, 150))):
        def flame(k):
            for i, c in enumerate(colors):
                s = size * (1 - 0.3 * i)
                tip = x + size * 0.16 * math.sin(k * 2.1 + i)
                self.poly([(x - s * 0.42, y - s * 0.25), (x - s * 0.2, y), (x + s * 0.2, y), (x + s * 0.42, y - s * 0.25),
                           (x + s * 0.18, y - s * 0.55), (tip, y - s * (1.15 + 0.2 * math.sin(k * 1.7))), (x - s * 0.2, y - s * 0.6)], c)
        self.frames(7, [lambda k=k: flame(k) for k in range(4)], glow=1.0)

    # -- text conversion --

    def save(self, name, **header):
        self.flush()
        self.convert(name, header, ASCII, OUT)
        self.convert(name, header, PIXELS, OUT / "pixels")

    def convert(self, name, header, cols, folder):
        rows, cell, pixels = cols * 88 // 320, W / cols, cols == PIXELS

        def words(kind, attrs):
            """Distances are painted in units of 4 pixels, or meant for 320 columns; the file counts characters."""
            out = dict(attrs)
            for k in out:
                if (kind, k) in PACES:
                    out[k] = round(out[k] * PACES[kind, k], 2)
                elif k in ("amp", "speed", "gap", "bob", "wiggle"):
                    out[k] = round(out[k] * 4 / cell, 2)
                elif k == "wave":
                    out[k] = round(out[k] * cell / 4, 4)
                elif k in ("rx", "ry", "cx", "cy"):
                    out[k] = round(out[k] * cols / 320, 1)
            return " ".join([kind] + [f"{k}={v}" for k, v in out.items() if k != "group"])

        cells = []
        for kind, attrs, img in self.layers:
            if isinstance(img, tuple) and pixels:
                kind, attrs, img = painted_text(kind, attrs, *img)
            if img is None or isinstance(img, tuple):
                cells.append((kind, attrs, None, img, None, None))
                continue
            a = np.asarray(img, float) / 255
            a[..., :3] *= a[..., 3:]
            a = np.dstack([np.asarray(Image.fromarray(a[..., k].astype("float32")).resize((cols, rows * 2), Image.BOX)) for k in range(4)])
            on = a[..., 3] > 0.4
            rgb = a[..., :3] / np.maximum(a[..., 3:], 1e-6) * 255
            on, rgb = on.reshape(rows, 2, cols).transpose(0, 2, 1), rgb.reshape(rows, 2, cols, 3).transpose(0, 2, 1, 3)
            solid = on.any(-1)
            mean = (rgb * on[..., None]).sum(2) / np.maximum(on.sum(2), 1)[..., None]
            cells.append((kind, attrs, solid, on, rgb, mean @ [0.3, 0.55, 0.15] / 255))

        # Contrast is shared by all layers, and the palette by all that can be seen together.
        lit = np.concatenate([lum[solid] for _, _, solid, _, _, lum in cells if solid is not None])
        lo, hi = np.percentile(lit, [2, 98.5])
        time = lambda attrs: attrs.get("when") if attrs.get("when") != "dark" else None
        table, which = [], {}
        for when in sorted({time(c[1]) for c in cells if c[2] is not None}, key=str):
            flat = np.concatenate([rgb[on] for _, attrs, solid, on, rgb, _ in cells if solid is not None and time(attrs) == when])
            lamps = (flat[:, 0] > 240) & (flat[:, 1] > 200) & (flat[:, 2] < 140)
            vivid = np.where(lamps[:, None], flat, flat * 0.94 + 10).clip(0, 255)
            pal = Image.fromarray(vivid.astype("uint8")[None], "RGB").quantize(
                230, method=Image.Quantize.MEDIANCUT, kmeans=2, dither=Image.Dither.NONE)
            which[when] = np.asarray(pal)[0].astype(int) + len(table) // 3
            table += (pal.getpalette() + [0] * 690)[:690]
        colors = len(table) // 3

        boxes = {}  # all frames of a figure share one box, so it does not jitter while flying
        for _, attrs, solid, *_ in cells:
            if "group" in attrs and solid is not None and solid.any():
                c = np.nonzero(solid.any(0))[0]
                old = boxes.get(attrs["group"], (cols, 0))
                boxes[attrs["group"]] = min(old[0], c[0]), max(old[1], c[-1] + 1)

        ramp, names = np.array(list(RAMP)), np.array(list(KEYS))
        blocks, used, at, extra = [], set(), dict.fromkeys(which, 0), {}
        for kind, attrs, solid, on, rgb, lum in cells:
            if on is None:
                blocks.append("--- sky")
                continue
            if solid is None:  # real characters
                x, y, lines, color = on
                # spread out, because single characters are very small
                lines = [" ".join(line) for pair in zip(lines, [""] * len(lines)) for line in pair][:-1]
                key = KEYS[colors + extra.setdefault(color, len(extra))]
                keys = ["".join(" " if ch == " " else key for ch in line) for line in lines]
                head = f"--- layer {words(kind, {'fill': 0} | attrs)} r={int(y / cell / 2)} c={int(x / cell)}"
                blocks.append("\n".join([head, *lines, "--- keys", *keys]))
                continue
            key = np.zeros(on.shape, int)
            when, count = time(attrs), on.sum()
            key[on] = which[when][at[when]:at[when] + count]
            at[when] += count
            rr, cc = np.nonzero(solid)
            if not len(rr):
                continue
            if pixels:
                art = np.where(solid, "#", " ")
            else:
                lum = np.where(solid, 0.03 + 0.94 * np.clip((lum - lo) / (hi - lo), 0, 1), 0)
                gy, gx = np.gradient(lum)
                gy = gy / 2  # cells are twice as tall as wide
                strong = (np.hypot(gx, gy) > 0.12) & on.all(-1)
                strong &= kind != "flicker"  # lights look better solid
                angle = np.degrees(np.arctan2(gy, gx)) % 180
                odd = np.add.outer(np.arange(rows), np.arange(cols))
                art = ramp[np.clip(1 + np.clip(lum, 0, 1) ** 0.75 * (len(RAMP) - 2), 1, len(RAMP) - 1).astype(int)]
                art = np.where(strong, np.select([(angle < 22) | (angle > 158), angle < 67, angle > 113], ["|", "/", "\\"], "="), art)
                art = np.where(~on[..., 1], np.where(odd % 2, "\"", "'"), art)
                art = np.where(~on[..., 0], np.where(odd % 3, "_", "."), art)
                art = np.where(solid, art, " ")
            box = slice(rr.min(), rr.max() + 1), slice(cc.min(), cc.max() + 1)
            keys = np.where(on, names[key], " ")[box].transpose(0, 2, 1).reshape(-1, box[1].stop - box[1].start)
            used |= set(np.unique(keys)) - {" "}
            head = "--- layer " + words(kind, attrs)
            if "group" in attrs:
                left, right = boxes[attrs["group"]]
                head += f" x={left} span={right - left}"
            blocks.append("\n".join([f"{head} r={rr.min()} c={cc.min()}", *map("".join, art[box]), "--- keys", *map("".join, keys)]))
        head = [f"cols: {cols}"] + [f"{k}: {v}" for k, v in header.items()]
        head.append("colors: " + " ".join(
            "{}=#{:02x}{:02x}{:02x}".format(k, *table[KEYS.index(k) * 3:KEYS.index(k) * 3 + 3])
            for k in sorted(used, key=KEYS.index))
            + "".join(" {}=#{:02x}{:02x}{:02x}".format(KEYS[colors + i], *c) for c, i in extra.items()))
        folder.mkdir(parents=True, exist_ok=True)
        (folder / f"{name}.txt").write_text("\n".join(head + blocks) + "\n")


# These are not distances but how fast or strong light changes, or writing goes. 4/3: the scenes were painted with it.
PACES = {("swirl", "speed"): 4 / 3, ("shimmer", "speed"): 4 / 3, ("pulse", "amp"): 4 / 3, ("type", "speed"): 1}


def painted_text(kind, attrs, x, y, lines, color):
    """The layer of a text for the pixel style. Letters come from the wallpaper program, 3 x 5 dots each."""
    source = (Path(__file__).parent.parent / "wallpaper/src/overlay.rs").read_text()
    font = source.split('TINY: &str = "')[1].split('"')[0].split()
    img = np.zeros((PIXELS * 88 // 160, PIXELS, 4), "uint8")
    left, top = round(x * PIXELS / W), int(y * PIXELS / W / 2) * 2
    for n, line in enumerate(lines):
        for i, ch in enumerate(line):
            for r, bits in enumerate(font[ord(ch) - 33] if ch != " " else ""):
                for c in range(3):
                    if int(bits) >> (2 - c) & 1:
                        img[top + n * 6 + r, left + i * 4 + c] = (*color, 255)
    if kind == "type":  # as fast as with real characters
        cells = img[..., 3].reshape(-1, 2, PIXELS).any(1).sum()
        letters = sum(ch != " " for line in lines for ch in line)
        attrs = attrs | {"speed": round(attrs["speed"] * cells / letters, 1), "line": 3}
    return kind, attrs, Image.fromarray(img, "RGBA")
