"""Paints the Milky Way, from noise alone: run `python art/milkyway.py` (needs numpy and pillow)."""
import math

import numpy as np
from PIL import Image

from paint import H, W, XX, YY, Scene

X = np.arange(W)

def haze(s, back, clouds):
    """Sky with coloured gas in it. Half see-through paint would get hard edges as text, so the whole sky is painted.

    back: the three colours of the `back` header. clouds: pairs of a colour and an amount per pixel."""
    stops = np.array([[int(c[i:i + 2], 16) for i in (1, 3, 5)] for c in back.split()], float)
    sky = np.stack([np.interp(YY[:, 0] / H, (0, 0.38, 0.74), stops[:, k]) for k in range(3)], -1)[:, None, :] * 1.35
    for color, amount in clouds:
        sky = sky + np.array(color, float) * np.clip(amount, 0, 1)[..., None]
    s.paint(np.ones((H, W)), sky)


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


if __name__ == "__main__":
    milkyway()
