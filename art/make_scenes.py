"""Draws the original scenes and writes them to scenes/ as coloured text.

Only needed when changing the art: python art/make_scenes.py [name ...]
The clock covers x 256-704, y 148-300; the panels cover the lower corners (x < 290 and x > 670, y 408-488).
"""
import math
import sys
from concurrent.futures import ProcessPoolExecutor

import numpy as np
from PIL import Image

import themes
from paint import H, LAMP, W, XX, YY, Scene, curve, dim, mix

X = np.arange(W)


def bump(center, width, height):
    """Smooth hill for a horizon line."""
    return height * np.exp(-((X - center) / width) ** 2)


# --------------------------------------------------------------------------------------------

def alien_planet():
    """275850: giant hazy planet, floating islands, a landed ship among strange plants."""
    s = Scene(11)
    # the neighbour planet fills the right half of the sky
    s.ball(735, 330, 285, (128, 208, 200), bands=0.05, tex=0.35, light=(-0.45, -0.62))
    d = np.hypot(XX - 735, YY - 330)
    s.paint(np.clip(1 - np.abs(d - 289) / 9, 0, 1) * 0.8 * (XX < 760), (190, 245, 235))
    s.ball(92, 78, 40, (236, 138, 110), tex=0.6)
    for x, y, r in ((80, 66, 8), (102, 88, 6), (74, 92, 5)):
        s.oval(x, y, r, r * 0.8, (170, 84, 74))
    s.ball(205, 40, 13, (226, 214, 170), tex=0.4)
    s.sky()

    def island(x, y, w, seed):
        s.rng.seed(seed)
        under = [(x - w / 2, y)] + [(x - w / 2 + w * i / 9, y + w * (0.62 - abs(i / 9 - 0.45) * 1.15) * s.rng.uniform(0.75, 1.15)) for i in range(1, 9)] + [(x + w / 2, y)]
        s.poly(under, (128, 98, 128), (58, 42, 84))
        s.paint(s.poly_mask(under) * (s.field(9, 34, 2) > 0.55) * 0.45, (30, 20, 50))
        s.lump(x, y, w * 0.52, w * 0.085, (96, 205, 130), 0.1, 0.5)
        for k in range(3):
            tx = x + w * (-0.3 + 0.27 * k)
            s.taper([(tx, y - 2), (tx + 3, y - w * 0.13), (tx, y - w * 0.22)], w * 0.035, w * 0.02, (120, 82, 90))
            s.lump(tx, y - w * 0.24, w * 0.09, w * 0.07, (240, 120, 150), 0.2, 0.6, 7)
    for x, y, w, seed in ((150, 205, 150, 3), (868, 132, 104, 5), (340, 96, 66, 8)):
        with s.move("bob", amp=1.6, period=9 + w / 30):
            island(x, y, w, seed)
    with s.move("fall", speed=16, fill=0.75):
        s.rect(188, 206, 9, 128, (190, 240, 250))
        s.rect(194, 210, 4, 116, (240, 255, 255))

    s.mountain(s.line(352, 74, 0.55, 5), (150, 150, 186), size=40)
    s.fade((150, 196, 200), 0.42)
    s.mountain(s.line(392, 46, 0.5, 4) - bump(250, 90, 40), (104, 72, 142), size=30)
    s.fade((160, 190, 200), np.clip((YY - 330) / 130, 0, 1) * 0.35)
    for x, h, lean in ((52, 185, 24), (806, 130, -18), (905, 200, -26)):  # stone horns
        s.taper([(x, 440), (x + lean * 0.4, 440 - h * 0.55), (x + lean * 1.7, 440 - h)], 34, 5, (176, 132, 150))
        s.taper([(x + 26, 440), (x + 30 + lean * 0.2, 440 - h * 0.35), (x + 24 + lean, 440 - h * 0.6)], 22, 4, (150, 108, 132))

    def walker(k):  # long-necked grazer, far away
        c = (106, 78, 132)
        x, y = 640, 398
        s.lump(x, y - 34, 24, 13, c, 0.05, 0.2)
        s.taper([(x + 18, y - 38), (x + 32, y - 58), (x + 34, y - 80)], 9, 5, c)
        s.oval(x + 38, y - 81, 8, 4, c)
        s.taper([(x - 20, y - 36), (x - 38, y - 30), (x - 48, y - 40)], 6, 2, c)
        for i, lx in enumerate((-16, -8, 8, 16)):
            swing = 7 * math.sin(k * math.pi / 2 + i * 2.2)
            s.stroke([(x + lx, y - 28), (x + lx + swing * 0.4, y - 14), (x + lx + swing, y)], dim(c, 0.75), 4)
    s.frames(3, [lambda k=k: walker(k) for k in range(4)], kind="fly", speed=2.2, gap=40)

    ground = s.line(436, 14, 0.5, 4) - bump(130, 140, 22) - bump(860, 150, 26)
    s.land(ground, (88, 188, 160), (24, 82, 98), 0.4, depth=70)

    def fern(x, h, c, tip):  # tiers of drooping, leathery leaves
        y = ground[int(x)] + 8
        with s.move("sway", amp=2.0):
            s.taper([(x, y), (x + h * 0.03, y - h * 0.5), (x, y - h)], h * 0.07, h * 0.03, (96, 66, 88))
            for i in range(6):
                f = i / 5
                ty, r = y - h * (0.34 + 0.66 * f), h * (0.36 - 0.24 * f)
                for side in (-1, 1):
                    s.taper([(x, ty), (x + side * r * 0.6, ty - r * 0.34), (x + side * r * 1.05, ty + r * 0.3)], h * 0.085 * (1 - 0.5 * f), 3,
                            dim(c, 0.8 + 0.3 * f if side < 0 else 0.55 + 0.25 * f), tip)
    for x, h, c in ((24, 200, (232, 96, 120)), (112, 150, (240, 130, 96)), (232, 118, (232, 96, 120)), (734, 128, (240, 130, 96)),
                    (838, 178, (232, 96, 120)), (940, 150, (240, 130, 96))):
        fern(x, h, c, (255, 206, 140))
    s.crystal(302, 458, 58, (90, 215, 255))
    s.crystal(694, 460, 46, (190, 130, 255))
    for x, h in ((345, 44), (322, 30), (668, 52), (650, 34)):  # glowing bulbs on stalks
        with s.move("sway", amp=1.4, glow=0.35):
            s.taper([(x, 470), (x + 6, 470 - h * 0.6), (x - 2, 470 - h)], 6, 3, (70, 150, 140))
            s.ball(x - 2, 470 - h, 10, (255, 214, 120), ry=8)

    # landed ship: white and orange dart with folded wings
    s.shadow(np.clip(1 - np.hypot((XX - 490) / 165, (YY - 484) / 13), 0, 1), 1.0)
    hull, trim = (255, 255, 255), (250, 108, 48)
    at = lambda *pts: [(490 + (x - 490) * 1.38, 478 + (y - 474) * 1.38) for x, y in pts]
    for x in (430, 545):
        s.stroke(at((x, 452), (x - 8, 474)), (130, 134, 148), 6)
    s.poly(at((548, 440), (632, 392), (650, 400), (606, 456), (560, 460)), trim, (150, 52, 34))
    s.poly(at((362, 452), (430, 428), (520, 414), (590, 422), (606, 446), (560, 462), (440, 464)), hull, (150, 156, 182))
    s.poly(at((362, 452), (440, 464), (560, 462), (606, 446), (560, 453), (440, 455)), (66, 70, 92))
    s.poly(at((436, 430), (476, 406), (522, 402), (542, 416), (500, 432)), (40, 190, 250), (12, 50, 120))
    s.poly(at((450, 427), (480, 410), (496, 409), (468, 427)), (210, 250, 255))
    s.poly(at((520, 418), (588, 366), (608, 368), (592, 426)), trim, (180, 62, 36))
    s.stroke(at((396, 445), (566, 434)), trim, 5)
    with s.move("flicker", glow=1.0):
        s.oval(*at((606, 440))[0], 9, 11, (120, 230, 255))
    s.land(np.full(W, 482.0) + s.line(0, 7, 0.5, 6), (222, 84, 112), (96, 26, 66), 0.45, (12, 7), 60)
    s.grass(484, [(240, 104, 124), (214, 70, 104), (250, 150, 130), (180, 52, 96)], 17, 5)
    s.grass(508, [(222, 84, 112), (170, 46, 88), (246, 170, 150)], 20, 6)

    def squadron():
        for x, y, k in ((620, 92, 1.0), (690, 62, 0.75), (706, 112, 0.7)):
            for i in range(30):
                s.rect(x + 34 * k + i * 6, y + 2 * k, 7, max(4 - i // 9, 2), mix((150, 235, 255), (60, 120, 190), i / 30))
            s.poly([(x - 34 * k, y + 4), (x + 10 * k, y - 7 * k), (x + 36 * k, y - 3), (x + 36 * k, y + 8 * k)], hull)
            s.poly([(x + 4 * k, y - 5 * k), (x + 34 * k, y - 26 * k), (x + 38 * k, y - 2)], trim)
            s.poly([(x + 2 * k, y + 6 * k), (x + 34 * k, y + 22 * k), (x + 36 * k, y + 5)], dim(trim, 0.7))
    with s.move("fly", speed=-24, gap=170, bob=1.2):
        squadron()
    s.save("275850", title="Alien planet", game="No Man's Sky", moons="own", birds="off", particles="spores meteor", back="#12406a #2f93a4 #f4c99a")


def snowy_peaks():
    """489830: northern pass with old ruins, a hall and a city on a rock arch."""
    s = Scene(21)
    for n, (base, color, phase) in enumerate(((66, (70, 235, 165), 0.0), (104, (90, 150, 245), 1.9))):
        with s.move("shimmer", speed=0.8 + n * 0.5, amp=1.6, glow=0.4, fill=0.42, when="dark"):
            wave = base + 26 * np.sin(XX / 105 + phase) + 12 * np.sin(XX / 41 + phase * 2)
            up = (wave - YY) / 80
            folds = 0.6 + 0.4 * np.sin(XX / 8 + 3 * np.sin(XX / 60))
            s.paint((up > 0) * np.clip(1.15 - up, 0, 1) * 0.95, np.array(color) * (folds * np.clip(1.1 - up * 0.5, 0, 1))[..., None])
    s.sky()

    def dragon(k):  # far away, gliding with slow wing beats
        x, y, c = 200, 92, (58, 60, 78)
        lift = (-30, -12, 14, -8)[k]
        s.taper([(x + 34, y), (x + 74, y + 5), (x + 112, y - 4)], 9, 2, c)
        s.taper([(x + 36, y), (x, y - 3), (x - 32, y - 8), (x - 48, y - 5)], 13, 6, c)
        s.poly([(x - 46, y - 10), (x - 66, y - 3), (x - 46, y - 1)], c)
        s.stroke([(x - 46, y - 9), (x - 38, y - 18)], c, 3)
        for far, off in ((0.75, 6), (1.0, 0)):
            wing = [(x - 12 + off, y - 4), (x + 4 + off, y + lift * far), (x + 40 + off, y + lift * 1.5 * far), (x + 34 + off, y + lift * 0.7 * far),
                    (x + 50 + off, y + lift * 0.55 * far), (x + 30 + off, y + 2)]
            s.poly(wing, dim(c, 0.8 if far < 1 else 1.25))
    s.frames(3, [lambda k=k: dragon(k) for k in range(4)], kind="fly", speed=-8, gap=230, bob=2.5)

    s.mountain(s.line(262, 105, 0.6, 5), (120, 132, 162), (232, 240, 252), 130, 44)
    s.fade((150, 170, 205), 0.34)
    s.mountain(s.line(345, 62, 0.55, 5) - bump(180, 120, 60), (104, 108, 128), (236, 243, 255), 74, 34)
    s.fade((150, 168, 200), np.clip((YY - 300) / 160, 0, 1) * 0.38)

    # the city on its arch
    s.mountain(np.where(X > 640, 262 + np.abs(X - 850) * 0.05 + s.line(0, 9, 0.6, 9), 900.0), (128, 118, 112), (226, 234, 246), 16, 26)
    s.erase([(696, 452), (702, 380), (722, 336), (756, 312), (794, 306), (832, 318), (858, 350), (868, 452)])
    s.mountain(np.where((X > 690) & (X < 874), 385 + s.line(0, 8, 0.5, 8), 900.0), (92, 104, 132), (190, 208, 232), 22, 30)
    stone = (158, 146, 134)
    for x, w, h in ((676, 40, 44), (742, 30, 82), (782, 44, 56), (838, 34, 104), (884, 52, 62)):
        s.cylinder(x, 264 - h, w, h, stone, 0.42, (11, 7, 0.16))
        s.cone(x - 4, 266 - h, w + 8, w * 0.95, (84, 104, 122))
        s.rect(x + w * 0.4, 280 - h, 6, 9, LAMP)
    s.wall(660, 246, 292, 20, dim(stone, 0.85), 14, 6)
    for x in range(660, 952, 16):
        s.rect(x, 238, 9, 9, dim(stone, 0.95))
    with s.move("fall", speed=18, fill=0.9):
        s.poly([(726, 330), (742, 322), (746, 440), (722, 440)], (196, 224, 244), (150, 190, 226))
    s.land(s.line(436, 12, 0.5, 5) - bump(120, 150, 26), (222, 232, 246), (128, 150, 190), 0.3, (26, 8), 90)

    # leaning stone ribs of an old temple
    old = (142, 142, 148)
    s.wall(24, 398, 208, 48, dim(old, 0.8), 22, 11)
    for i in range(5):
        s.rect(66 + i * 9, 440 + i * 8, 134 - i * 2, 9, dim(old, 1.15 - i * 0.08), dim(old, 0.7))
    for x, reach, h in ((38, 66, 250), (96, 60, 222), (232, -66, 236), (184, -54, 204)):
        s.taper([(x, 446), (x + reach * 0.1, 446 - h * 0.5), (x + reach * 0.55, 446 - h * 0.88), (x + reach, 446 - h)], 32, 15, old)
        s.taper([(x + reach * 0.42, 446 - h * 0.84), (x + reach * 0.8, 446 - h * 0.98), (x + reach, 443 - h)], 9, 6, (240, 246, 255))
        s.rect(x - 22, 430, 44, 18, dim(old, 0.95), dim(old, 0.6))
        s.rect(x - 22, 427, 44, 5, (238, 244, 255))
    for x in (74, 196):
        s.poly([(x - 14, 404), (x + 14, 404), (x + 8, 416), (x - 8, 416)], (72, 66, 70))
        s.fire(x, 406, 24)

    # timber hall with a thatched roof
    for x, h in ((330, 120), (366, 150), (610, 146), (648, 120)):
        s.pine(x, 452, h, (62, 118, 102), (238, 245, 255))
    s.wall(406, 408, 168, 48, (124, 88, 60), 26, 7, 0.22)
    s.tiles([(384, 412), (440, 344), (540, 344), (596, 412)], (188, 152, 92), 5, 9, 0.24)
    s.poly([(398, 396), (440, 344), (540, 344), (556, 362), (470, 366), (424, 398)], (236, 243, 255))
    for foot, top, tip in ((388, 446, 474), (592, 534, 506)):  # carved gable beams, crossing above the ridge
        s.taper([(foot, 414), (top, 338), (tip, 306)], 10, 5, (120, 78, 50))
    s.rect(470, 416, 40, 40, (66, 44, 34))
    with s.move("flicker", glow=0.9):
        s.rect(476, 422, 28, 34, LAMP)
        s.rect(424, 420, 18, 14, LAMP)
        s.rect(538, 420, 18, 14, LAMP)
    snow = s.line(470, 9, 0.5, 5)
    s.land(snow, (226, 236, 250), (112, 136, 182), 0.3, (30, 8), 90)
    s.poly([(476, 456), (506, 456), (590, 528), (400, 528)], (170, 176, 192), (118, 124, 146))
    for x, y, r in ((318, 486, 20), (348, 494, 12), (640, 484, 22), (668, 496, 13), (300, 512, 15)):
        s.lump(x, y, r, r * 0.65, (128, 130, 142), 0.2, 0.6)
        s.lump(x - 2, y - r * 0.4, r * 0.8, r * 0.25, (240, 246, 255), 0.1, 0.2)
    for x, y, r in ((372, 500, 9), (386, 506, 7), (360, 508, 6), (612, 508, 8), (626, 514, 6)):  # red mushrooms
        s.rect(x - 2, y, 5, 8, (232, 220, 200))
        s.lump(x, y, r, r * 0.55, (220, 62, 44), 0.05, 0.3)
    for x, h in ((262, 175), (296, 130), (706, 168), (752, 132), (905, 190), (948, 160), (6, 170)):
        s.pine(x, snow[x] + 16, h, (56, 108, 96), (238, 245, 255))
    s.save("489830", title="Northern pass", game="Skyrim", plants=0.93, particles="smoke@177,57")


def farm():
    """413150: busy little farm in front of a forest."""
    s = Scene(31)
    s.mountain(s.line(300, 40, 0.45, 3), (112, 150, 168), size=60, light=0.6)
    s.fade((150, 196, 206), 0.35)
    s.land(s.line(344, 20, 0.4, 3), (104, 176, 110), (62, 124, 80), 0.3, (30, 14))
    for row, (y, tone) in enumerate(((372, 0.62), (396, 0.8))):  # forest edge
        for x in range(-10 + row * 18, W + 20, 38):
            s.lump(x + s.rng.randrange(-8, 8), y - s.rng.randrange(0, 16), 28, 32, dim((72, 158, 78), tone * s.rng.uniform(0.85, 1.15)), 0.15, 0.8, 8)
    s.land(np.full(W, 402.0), (134, 204, 74), (74, 146, 58), 0.32, (12, 7), 130)

    # barn and silo
    x, y = 62, 426
    s.cylinder(x + 150, y - 128, 42, 128, (196, 196, 204), 0.4, (14, 10, 0.12))
    s.ball(x + 171, y - 128, 21, (208, 92, 74), cut=y - 126)
    s.wall(x, y - 84, 140, 84, (206, 66, 50), 9, 90, 0.14)
    s.tiles([(x - 12, y - 80), (x + 18, y - 122), (x + 70, y - 146), (x + 122, y - 122), (x + 152, y - 80)], (132, 104, 92), 10, 7)
    s.poly([(x + 6, y - 82), (x + 26, y - 112), (x + 70, y - 132), (x + 114, y - 112), (x + 134, y - 82)], (214, 74, 56), (182, 50, 42))
    s.rect(x + 34, y - 58, 72, 58, (246, 232, 206))
    for dx in (38, 72):
        s.rect(x + dx, y - 54, 30, 54, (176, 48, 40))
        s.stroke([(x + dx, y - 54), (x + dx + 30, y)], (246, 232, 206), 4)
        s.stroke([(x + dx + 30, y - 54), (x + dx, y)], (246, 232, 206), 4)
    s.window(x + 58, y - 112, 24, 17)

    # farmhouse with porch, woodpile and stone chimney
    x, y = 720, 424
    s.wall(x + 118, y - 158, 24, 70, (156, 152, 158), 10, 8)
    s.rect(x + 114, y - 162, 32, 7, (120, 116, 124))
    s.wall(x, y - 74, 160, 74, (222, 158, 92), 40, 8, 0.14)
    s.tiles([(x - 16, y - 70), (x + 28, y - 132), (x + 132, y - 132), (x + 176, y - 70)], (206, 70, 52), 11, 8, 0.2)
    s.poly([(x + 52, y - 72), (x + 86, y - 124), (x + 120, y - 72)], (232, 172, 106), (214, 148, 86))
    s.stroke([(x + 46, y - 68), (x + 86, y - 128), (x + 126, y - 68)], (150, 46, 40), 7)
    s.window(x + 76, y - 98, 20, 18)
    for wx in (14, 122):
        s.window(x + wx, y - 56, 24, 24)
    s.rect(x + 72, y - 50, 28, 50, (116, 66, 42))
    s.rect(x + 94, y - 28, 4, 5, (250, 214, 100))
    s.rect(x + 50, y - 6, 72, 12, (170, 116, 70), (120, 78, 50))
    for i in range(12):
        s.oval(x - 38 + (i % 4) * 11, y - 6 - (i // 4) * 10, 6, 5, (206, 150, 96) if i % 3 else (178, 122, 76))

    # tilled field with crops, scarecrow, well
    s.poly([(306, 432), (612, 432), (668, 500), (250, 500)], (206, 142, 74), (156, 98, 52))
    s.paint(s.poly_mask([(306, 432), (612, 432), (668, 500), (250, 500)]) * (YY % 14 < 5) * 0.4, (110, 62, 36))
    kinds = [((255, 150, 46), 7), ((206, 80, 220), 6), ((246, 72, 66), 6), ((250, 222, 80), 7), ((110, 200, 240), 5)]
    for r in range(5):
        cy, spread, step = 441 + r * 14, 292 + r * 25, 23 + r * 2
        n = int(spread / step)
        with s.move("sway", amp=0.9, wave=0.1):
            for i in range(n):
                cx = 459 - spread / 2 + (i + 0.5) * step
                c, size = kinds[(i // 3 + r) % 5]
                for side in (-1, 0, 1):
                    s.poly([(cx - 2, cy), (cx + side * 8, cy - 11), (cx + 3, cy)], (92, 190, 70) if side else (130, 224, 92))
                if (i + r) % 4:
                    s.oval(cx + 1, cy - 9, size * 0.6, size * 0.7, c)
    s.rect(626, 392, 5, 50, (150, 102, 62))
    s.rect(608, 406, 42, 5, (150, 102, 62))
    s.poly([(616, 404), (642, 404), (646, 430), (612, 430)], (82, 116, 196), (60, 84, 152))
    s.oval(629, 394, 9, 9, (244, 210, 140))
    s.poly([(612, 390), (646, 390), (636, 384), (629, 372), (622, 384)], (200, 150, 70))
    s.cylinder(262, 404, 42, 28, (160, 160, 170), 0.45, (10, 8, 0.2))
    s.oval(283, 405, 21, 6, (60, 110, 160))
    for dx in (264, 298):
        s.rect(dx, 372, 5, 34, (140, 92, 58))
    s.tiles([(254, 376), (283, 354), (312, 376)], (176, 110, 66), 8, 6)

    # pink tree, fruit trees
    s.tree(26, 436, 160, (92, 190, 82))
    with s.move("sway", amp=1.7):
        s.taper([(686, 436), (690, 400), (684, 368)], 15, 9, (130, 80, 66))
        for dx, dy, r, c in ((-26, -78, 26, 0.8), (24, -80, 26, 0.75), (0, -76, 26, 0.85), (-12, -100, 25, 1.0), (14, -104, 23, 1.1)):
            s.lump(686 + dx, 436 + dy, r * 1.1, r, dim((250, 158, 210), c), 0.15, 0.7, 8)
    s.tree(926, 440, 172, (84, 180, 80))

    for x in range(0, 250, 22):  # fence
        s.rect(x, 446, 6, 26, (214, 160, 102), (150, 100, 62))
    for y in (452, 462):
        s.rect(0, y, 244, 4, (196, 142, 90))
    s.land(np.full(W, 500.0) + s.line(0, 6, 0.5, 7), (130, 206, 70), (60, 132, 50), 0.35, (10, 6), 60)

    # pond with jetty
    with s.move("flow", speed=2, mirror=1):
        s.lump(590, 512, 92, 17, (74, 158, 224), 0.12, 0.1, light=(0, -0.2))
        for px, py in ((560, 512), (610, 508), (640, 522), (590, 522)):
            s.stroke([(px, py), (px + 26, py)], (196, 236, 252), 3)
    s.poly([(668, 496), (704, 496), (640, 512), (606, 512)], (188, 132, 82), (140, 92, 58))

    def hen(k, x, y, c):
        peck = 9 if k in (1, 2) else 0
        s.lump(x, y - 9, 11, 8, c, 0.04, 0.2)
        s.poly([(x + 7, y - 12), (x + 17, y - 20), (x + 11, y - 6)], dim(c, 0.85))
        s.oval(x - 9, y - 17 + peck, 5, 5, c)
        s.rect(x - 16, y - 17 + peck, 4, 3, (250, 170, 60))
        s.rect(x - 11, y - 24 + peck, 5, 3, (230, 60, 50))
        s.rect(x - 2, y - 2, 3, 6, (240, 160, 60))
    for x, y, c, f in ((330, 518, (250, 246, 236), 2), (394, 524, (214, 140, 80), 1.6), (456, 518, (250, 246, 236), 2.4)):
        s.frames(f, [lambda k=k, x=x, y=y, c=c: hen(k, x, y, c) for k in (0, 0, 1, 2, 0)])
    s.save("413150", title="Little farm", game="Stardew Valley", plants=0.94, particles="smoke@283,43")


def deep_sea():
    """1962700: an alien ocean: colossal tree, coral arch, glowing creatures and a small base."""
    s = Scene(41)
    for n, (x0, w) in enumerate(((120, 54), (420, 70), (640, 46))):
        with s.move("shimmer", speed=0.5 + n * 0.12, amp=0, glow=0.18, fill=0.22):
            lean = XX - x0 - YY * 0.3
            s.paint((np.abs(lean) < w + YY * 0.12) & (YY < 270), np.array((86, 190, 226)) * np.clip(1.1 - YY / 300, 0.2, 1)[..., None])

    # the world tree, dim with distance
    far = (42, 104, 150)
    for pts, a, b in (([(770, 470), (764, 330), (782, 190), (776, 96)], 86, 40), ([(770, 250), (700, 160), (610, 104), (520, 92)], 30, 7),
                      ([(778, 230), (850, 150), (930, 112), (990, 110)], 32, 9), ([(776, 150), (730, 84), (660, 42)], 24, 6),
                      ([(778, 140), (826, 76), (900, 34)], 24, 7), ([(776, 110), (780, 50), (770, 4)], 28, 9),
                      ([(752, 440), (700, 456), (640, 474)], 34, 8), ([(800, 440), (860, 452), (930, 474)], 36, 9)):
        s.taper(pts, a, b, far)
    for x, y, rx in ((548, 82, 60), (640, 52, 74), (735, 26, 70), (840, 40, 78), (930, 88, 66), (690, 104, 50), (868, 118, 46)):
        s.lump(x, y, rx, 21, (50, 128, 150), 0.16, 0.5, 14)
        for k in range(5):  # hanging roots
            hx = x - rx * 0.7 + k * rx * 0.35
            s.stroke([(hx, y + 10), (hx + 3, y + 26 + 12 * ((k * 7) % 3))], (40, 104, 136), 3)
    with s.move("shimmer", speed=2, amp=0, fill=1, glow=0.7):  # light running through its veins
        for pts in ([(760, 440), (756, 330), (774, 200), (770, 100), (772, 40)], [(780, 300), (792, 220), (840, 160), (900, 126)],
                    [(764, 260), (706, 170), (620, 112)], [(776, 160), (738, 92), (680, 56)]):
            s.stroke(curve(pts, 50), (120, 255, 226), 4)

    def leviathan():  # a huge shape passing behind everything
        c = (30, 66, 128)
        s.taper([(120, 246), (200, 238), (320, 244), (430, 240), (520, 246), (600, 244)], 46, 5, c)
        s.poly([(84, 244), (116, 222), (170, 218), (176, 268), (112, 270)], c)
        for x in (210, 300, 390):
            s.poly([(x, 226), (x + 34, 200), (x + 46, 230)], dim(c, 1.25))
        for i in range(13):
            s.rect(150 + i * 33, 240, 7, 6, (110, 236, 255))
        s.oval(110, 240, 6, 5, (255, 120, 190))
    with s.move("fly", speed=-5, gap=260, bob=2, wiggle=2.2, wave=0.055, glow=0.12):
        leviathan()

    s.mountain(s.line(392, 60, 0.6, 7), (56, 96, 150), size=26)  # basalt spires
    for x, h in ((330, 130), (366, 88), (660, 110), (694, 150), (900, 120)):
        s.taper([(x, 450), (x + 4, 450 - h * 0.6), (x - 3, 450 - h)], 36, 5, (62, 92, 146))
    s.fade((26, 78, 138), 0.34)

    # coral arch, crusted in orange and red
    rust = (226, 92, 50)
    for x, y, r in ((22, 440, 56), (34, 372, 46), (18, 310, 48), (48, 252, 42), (98, 214, 40), (152, 212, 38), (200, 246, 36), (226, 300, 32), (236, 356, 34), (240, 410, 40)):
        s.lump(x, y, r * 1.1, r, dim(rust, s.rng.uniform(0.72, 1.1)), 0.24, 1.1, 8)
        for _ in range(4):
            a, k = s.rng.random() * 6.28, s.rng.uniform(0.3, 0.8)
            s.lump(x + r * k * math.cos(a), y + r * k * math.sin(a), r * 0.26, r * 0.22, s.rng.choice(((255, 176, 84), (200, 58, 88), (250, 128, 70))), 0.2, 0.7, 6)
    for x, y, c in ((86, 180, (255, 190, 90)), (150, 180, (230, 80, 130)), (36, 218, (255, 150, 90)), (212, 214, (255, 190, 90))):  # tube clusters
        with s.move("sway", amp=1.2, glow=0.12):
            for k in range(5):
                s.taper([(x + k * 7, y + 12), (x + k * 7 + (k - 2) * 3, y - 14 - 7 * (k % 3))], 8, 7, c, (255, 240, 200))
    for x, y, n in ((108, 252, 5), (170, 248, 4), (66, 288, 4)):  # glowing strands below the arch
        with s.move("sway", amp=1.6, wave=0.03, glow=0.6):
            for k in range(n):
                s.stroke([(x + k * 11, y), (x + k * 11, y + 26 + 13 * (k % 3))], (90, 230, 220), 3)
                s.oval(x + k * 11, y + 30 + 13 * (k % 3), 4, 5, (190, 255, 236))

    # lantern squid
    def bell(k):
        x, y, c = 150, 322, (170, 90, 226)
        for i in range(7):
            f = i - 3
            pts = [(x + f * 9, y + 14), (x + f * 13 + 8 * math.sin(k * 1.57 + i), y + 48), (x + f * 11 + 12 * math.sin(k * 1.57 + i + 1), y + 84 + 6 * (i % 3))]
            s.taper(pts, 7, 2, (120, 74, 200), (240, 150, 255))
        s.lump(x, y, 44, 31, c, 0.05, 0.2)
        for a in range(5):
            s.oval(x - 28 + a * 14, y - 4 + abs(a - 2) * 5, 5, 5, (255, 170, 250))
        s.stroke([(x - 36, y + 13), (x, y + 21), (x + 36, y + 13)], (250, 190, 255), 4)
    s.frames(2.5, [lambda k=k: bell(k) for k in range(4)], kind="bob", amp=4, period=11, glow=0.42, phase=0)

    bed = s.line(462, 13, 0.5, 4) - bump(880, 120, 34)
    s.land(bed, (188, 160, 124), (58, 58, 98), 0.45, (16, 7), 70)

    # base: white drum, side module and porthole
    white = (228, 234, 240)
    for x in (398, 440, 486, 560, 602):
        s.stroke([(x, 440), (x - 5, 474)], (112, 122, 140), 6)
    s.cylinder(384, 352, 124, 92, white, 0.36)
    s.ball(446, 354, 62, white, ry=22, cut=354)
    s.rect(384, 384, 124, 24, (24, 40, 66))
    s.rect(384, 378, 124, 5, (250, 150, 60))
    s.rect(384, 412, 124, 4, (140, 152, 170))
    s.stroke([(446, 334), (446, 304)], (190, 198, 208), 4)
    s.cylinder(544, 382, 78, 62, white, 0.36)
    s.ball(583, 384, 39, white, ry=15, cut=384)
    s.rect(506, 402, 42, 24, (178, 188, 202), (110, 120, 140))
    s.rect(506, 409, 42, 7, (60, 74, 100))
    with s.move("flicker", glow=0.7):
        for x in (394, 418, 442, 466, 490):
            s.rect(x, 388, 13, 16, LAMP)
        s.oval(583, 414, 19, 18, (120, 250, 236))
    s.oval(583, 414, 13, 12, (36, 150, 170))
    s.poly([(574, 412), (590, 404), (594, 410), (580, 420)], (190, 255, 246))
    with s.move("blink", period=2.4, off=0.9, glow=1.4):
        s.oval(446, 302, 5, 5, (255, 90, 80))

    # plate corals and brain corals
    for x, y, w, c in ((700, 470, 92, (236, 150, 70)), (690, 446, 70, (250, 176, 90)), (708, 424, 50, (255, 200, 120)), (330, 474, 66, (214, 84, 140)), (322, 454, 46, (236, 116, 160))):
        s.rect(x - 7, y, 14, 26, dim(c, 0.45))
        s.lump(x, y, w * 0.55, 10, c, 0.06, 0.5, 8)
    for x, y, r, c in ((646, 482, 24, (120, 96, 214)), (366, 488, 16, (96, 200, 190)), (742, 488, 26, (90, 120, 220))):
        s.lump(x, y, r, r * 0.8, c, 0.05, 1.3, 7)
    s.crystal(284, 482, 60, (196, 110, 255), 5, glow=0.7)
    s.crystal(664, 500, 44, (110, 220, 255), 4, glow=0.6)
    for x, h in ((816, 150), (846, 190), (884, 220), (920, 180), (948, 230)):  # alien kelp with lights
        with s.move("sway", amp=4.5, wave=0, glow=0.16):
            pts = [(x + 8 * math.sin(i / 2.2 + x), 470 - i * h / 14) for i in range(15)]
            s.taper(pts, 10, 3, (54, 130, 150))
            for i, (px, py) in enumerate(pts[2:]):
                side = 16 if i % 2 else -16
                s.poly([(px, py), (px + side, py - 12), (px + side * 0.5, py + 5)], (70, 190, 170))
                if i % 3 == 0:
                    s.oval(px + side, py - 12, 4, 5, (150, 255, 210))
    for i in range(16):  # anemones
        x = 300 + i * 25 + s.rng.randrange(-8, 8)
        c = s.rng.choice(((255, 120, 150), (255, 180, 90), (130, 240, 220)))
        with s.move("sway", amp=1.0, glow=0.1):
            for k in range(-2, 3):
                s.taper([(x, 522), (x + k * 5, 508), (x + k * 7, 498 + abs(k) * 3)], 5, 3, dim(c, 0.7), c)

    def manta(k, x, y, z, c, light):
        flap = (-1, -0.3, 0.8, -0.3)[k] * 20 * z
        s.poly([(x - 34 * z, y), (x - 4 * z, y - 9 * z), (x + 30 * z, y - 3 * z), (x + 30 * z, y + 4 * z), (x - 4 * z, y + 9 * z)], c)
        s.poly([(x - 18 * z, y - 2 * z), (x + 14 * z, y + flap), (x + 34 * z, y + flap * 1.35), (x + 22 * z, y + 2 * z)], dim(c, 1.35))
        s.stroke([(x + 28 * z, y), (x + 80 * z, y + 3 * z)], c, 3)
        s.stroke([(x - 8 * z, y), (x + 16 * z, y + flap * 0.8)], light, 4)
        s.rect(x - 28 * z, y - 3 * z, 5, 5, light)
    s.frames(3, [lambda k=k: manta(k, 560, 330, 1.25, (70, 74, 190), (110, 250, 255)) for k in range(4)], kind="fly", speed=-7, gap=70, bob=2.5, glow=0.25)
    s.frames(4, [lambda k=k: manta(k, 420, 120, 0.8, (150, 60, 170), (255, 160, 230)) for k in range(4)], kind="fly", speed=-9.5, gap=150, bob=2, glow=0.25)
    for x, y, speed, c, tip in ((300, 130, 6, (240, 120, 70), (255, 230, 120)), (640, 372, 4.5, (70, 200, 170), (200, 255, 160))):  # ribbon eels
        with s.move("fly", speed=speed, gap=60, bob=1.5, wiggle=2.4, wave=0.16, glow=0.18):
            s.taper([(x + 74, y), (x + 30, y), (x - 30, y), (x - 84, y)], 15, 4, c, tip)
            s.rect(x + 68, y - 5, 5, 5, (255, 255, 230))
    for x, y, speed, c in ((700, 200, -11, (255, 196, 96)), (240, 60, 12, (150, 240, 250))):  # shoals
        with s.move("fly", speed=speed, gap=90, bob=2):
            for _ in range(15):
                fx, fy = x + s.rng.randrange(-60, 60), y + s.rng.randrange(-24, 24)
                s.rect(fx, fy, 9, 4, c)
                s.rect(fx + (9 if speed < 0 else -4), fy - 2, 4, 8, dim(c, 0.7))
    with s.move("fly", speed=3.2, gap=120, bob=1.5, glow=0.05):  # little round submersible
        for i in range(24):
            s.rect(322 + i * 4, 304 - i * 0.7, 5, 8 + i * 1.4, mix((250, 246, 190), (40, 100, 150), i / 24))
        s.ball(296, 306, 22, (240, 236, 226))
        s.oval(303, 304, 13, 12, (40, 110, 160))
        s.oval(299, 300, 5, 4, (190, 240, 255))
        s.rect(268, 300, 12, 13, (246, 140, 50))
        s.rect(284, 326, 26, 5, (120, 130, 146))
        s.rect(318, 306, 6, 7, (255, 250, 190))
    s.save("1962700", title="Alien ocean", game="Subnautica 2", sky="off", season="off", particles="bubbles plankton", back="#1277b4 #0b3f86 #181550")


def red_colony():
    """1284190: first base on a dry planet, with a green patch where terraforming has begun."""
    s = Scene(51)
    s.ball(742, 262, 176, (244, 206, 160), bands=0.05, tex=0.35, light=(-0.4, -0.65))
    for x, y, r in ((690, 170, 20), (760, 214, 30), (660, 240, 14), (830, 180, 16)):
        s.paint(np.clip(1 - np.hypot((XX - x) / r, (YY - y) / (r * 0.7)), 0, 1) * 0.55, (190, 136, 104))
    s.ball(96, 66, 26, (214, 224, 232), tex=0.5)
    s.sky()
    for x0, x1, top, tone in ((-20, 150, 262, 0.95), (196, 262, 318, 0.85), (300, 420, 340, 0.8), (560, 640, 326, 0.85), (690, 800, 300, 0.92), (860, 990, 236, 1.0)):
        s.mesa(x0, x1, top, 452, dim((206, 104, 62), tone))
    s.fade((236, 150, 92), 0.4)
    for x0, x1, top in ((-30, 78, 214), (902, 1000, 178)):
        s.mesa(x0, x1, top, 470, (184, 80, 48), 24)
    s.mesa(240, 330, 384, 470, (190, 88, 52), 10)

    # wreck of an old freighter, half buried
    hulk = (150, 112, 100)
    s.poly([(604, 430), (640, 356), (700, 340), (742, 372), (720, 440)], hulk, (84, 54, 52))
    s.paint(s.poly_mask([(604, 430), (640, 356), (700, 340), (742, 372), (720, 440)]), np.array(hulk) * (s.blocks(18, 12, 0.3) * np.interp(XX, (600, 742), (1.1, 0.55)))[..., None])
    for x in (650, 676, 702):
        s.stroke([(x, 352), (x - 18, 432)], (70, 46, 46), 4)
    s.taper([(700, 344), (744, 312), (768, 318)], 14, 5, hulk)
    s.oval(646, 396, 15, 17, (46, 30, 34))

    ground = s.line(438, 12, 0.5, 4)
    s.land(ground, (236, 146, 78), (150, 72, 44), 0.42, (20, 7), 90)
    # rocket on its pad
    x = 168
    for dy in range(0, 214, 22):  # gantry
        s.stroke([(x - 64, 426 - dy), (x - 38, 404 - dy)], (168, 74, 54), 3)
        s.stroke([(x - 38, 426 - dy), (x - 64, 404 - dy)], (168, 74, 54), 3)
    for dx in (-64, -38):
        s.rect(x + dx - 2, 196, 5, 236, (206, 96, 68))
    for dy in (214, 268, 322):
        s.rect(x - 40, dy, 26, 5, (206, 96, 68))
    s.cylinder(x - 24, 228, 50, 190, (242, 242, 246), 0.38)
    s.poly([(x - 24, 229), (x - 14, 192), (x + 1, 166), (x + 1, 229)], (244, 118, 58))
    s.poly([(x + 1, 229), (x + 1, 166), (x + 16, 192), (x + 26, 229)], (150, 58, 40))
    s.rect(x - 24, 286, 50, 9, (244, 118, 58))
    s.rect(x - 24, 366, 50, 5, (60, 64, 80))
    for side in (-1, 1):
        s.poly([(x + 1 + side * 24, 362), (x + 1 + side * 56, 432), (x + 1 + side * 24, 416)], dim((244, 118, 58), 1 if side < 0 else 0.6))
    s.poly([(x - 16, 418), (x + 18, 418), (x + 26, 434), (x - 24, 434)], (70, 72, 86))
    with s.move("blink", period=3, off=0.6, glow=1.0):
        s.oval(x + 1, 256, 8, 9, (110, 220, 255))
    s.rect(x - 84, 432, 170, 9, (176, 178, 188), (100, 102, 116))

    # drill machine
    x = 340
    for side in (-1, 1):
        s.stroke([(x + side * 38, 476), (x + side * 14, 372)], (232, 232, 238) if side < 0 else (150, 152, 166), 7)
        s.stroke([(x + side * 34, 452), (x - side * 18, 410)], (150, 152, 166), 3)
    s.cylinder(x - 22, 350, 44, 36, (238, 238, 244), 0.4)
    s.rect(x - 22, 362, 44, 7, (244, 128, 52))
    with s.move("bob", amp=1.8, period=2.2):
        s.cylinder(x - 6, 330, 12, 140, (196, 202, 214), 0.4)
        s.poly([(x - 12, 462), (x + 12, 462), (x, 486)], (120, 126, 142))
        s.rect(x - 14, 326, 28, 10, (250, 190, 70))
    # living module and greenhouse dome
    s.shadow(np.clip(1 - np.hypot((XX - 490) / 150, (YY - 480) / 14), 0, 1), 0.8)
    x, y, r = 462, 470, 76
    s.ball(x, y - 8, r, (92, 186, 214), cut=y - 8, light=(-0.5, -0.6))
    for i in range(7):  # plants inside
        s.lump(x - 56 + i * 19, y - 20 - 9 * (3 - abs(i - 3)), 17, 15 + 5 * (3 - abs(i - 3)), dim((96, 210, 76), 0.8 + 0.06 * i), 0.2, 0.9, 6)
    white = (236, 246, 250)
    for a in (-0.72, -0.38, 0.0, 0.38, 0.72):
        s.stroke(curve([(x + a * r * 1.32, y - 8), (x + a * r * 0.95, y - 8 - r * 0.62), (x, y - 8 - r)], 20), white, 3)
    for h in (0.34, 0.68):
        w = r * math.sqrt(1 - h * h)
        s.stroke([(x - w, y - 8 - r * h), (x + w, y - 8 - r * h)], white, 3)
    s.rect(x - r - 8, y - 12, 2 * r + 16, 18, (222, 226, 234), (140, 144, 160))
    s.rect(x - r - 8, y - 6, 2 * r + 16, 4, (244, 128, 52))
    s.wall(552, 412, 92, 64, (240, 242, 246), 31, 64, 0.05, (1.05, 0.7))
    s.poly([(546, 414), (562, 398), (634, 398), (650, 414)], (204, 208, 220))
    s.rect(552, 454, 92, 7, (244, 128, 52))
    with s.move("flicker", glow=0.8):
        for wx in (562, 592):
            s.rect(wx, 424, 20, 18, LAMP)
        s.rect(454, 468, 18, 8, LAMP)
    s.rect(622, 422, 16, 54, (70, 76, 96))
    s.stroke([(576, 398), (576, 366)], (200, 204, 216), 4)
    s.poly([(560, 352), (598, 360), (580, 376)], (232, 236, 244), (140, 146, 164))
    with s.move("blink", period=2, off=0.8, glow=1.3):
        s.oval(576, 362, 4, 5, (255, 80, 70))
    # solar field
    for i in range(4):
        px = 700 + i * 60
        s.rect(px + 24, 412, 5, 24, (180, 184, 196))
        s.poly([(px, 412), (px + 40, 390), (px + 54, 408), (px + 14, 430)], (60, 118, 232), (22, 48, 130))
        s.stroke([(px + 7, 421), (px + 47, 399)], (170, 206, 255), 2)
        s.stroke([(px + 20, 401), (px + 34, 419)], (170, 206, 255), 2)
    # the green patch: pond, grass, first trees
    with s.move("flow", speed=1.6, mirror=1):
        s.lump(566, 506, 74, 16, (70, 170, 206), 0.1, 0.1, light=(0, -0.2))
        s.stroke([(530, 506), (560, 506)], (190, 240, 250), 3)
        s.stroke([(576, 512), (602, 512)], (190, 240, 250), 3)
    s.palm(652, 502, 84, (84, 196, 84))
    s.palm(500, 508, 58, (110, 214, 96), lean=-0.16)
    s.land(np.full(W, 516.0) + s.line(0, 5, 0.5, 7), (190, 104, 60), (120, 58, 38), 0.4, (12, 6), 40)
    s.grass(514, [(110, 206, 84), (74, 168, 72), (170, 226, 98)], 15, 4, x0=430, x1=700)
    for x, y, r in ((312, 508, 18), (376, 516, 12), (404, 502, 9), (292, 494, 12)):
        s.lump(x, y, r, r * 0.65, (170, 84, 56), 0.22, 0.8)
    s.crystal(420, 520, 26, (130, 235, 255), 3, glow=0.5)
    s.save("1284190", title="First colony", game="The Planet Crafter", moons="own", birds="off", particles="dust meteor", back="#6e2a30 #d8632e #f8b860")


def pastel_ranch():
    """1657630: ruins and a glass conservatory among candy-coloured trees."""
    s = Scene(61)
    with s.move("shimmer", speed=0.7, amp=1.2, glow=0.2, fill=0.4):  # colour swirl in the sky
        for i, c in enumerate(((255, 150, 200), (255, 210, 150), (170, 240, 200), (150, 200, 255))):
            wave = 84 + i * 14 + 40 * np.sin(XX / 170 + 0.6) + 10 * np.sin(XX / 50)
            s.paint(np.abs(YY - wave) < 8, c)
    s.sky()
    s.mountain(s.line(330, 40, 0.4, 3), (150, 146, 222), size=60, light=0.6)
    s.fade((210, 186, 246), 0.4)
    with s.move("flow", speed=2, mirror=1):  # the sea
        s.land(np.full(W, 366.0), (120, 170, 240), (150, 140, 230), 0.12, (60, 5))
        for _ in range(50):
            x, y = s.rng.randrange(W), s.rng.randrange(370, 420)
            s.stroke([(x, y), (x + s.rng.randrange(12, 46), y)], (240, 214, 255), 3)
    for x, w, y in ((236, 60, 372), (694, 54, 376)):  # sea stacks
        s.lump(x, y - 16, w * 0.6, 34, (162, 138, 216), 0.2, 0.9)
        s.lump(x, y - 44, w * 0.42, 13, (120, 220, 190), 0.2, 0.7, 8)

    hill = s.line(424, 14, 0.4, 3) - bump(90, 150, 40) - bump(880, 150, 46)
    s.land(hill, (150, 130, 220), (84, 76, 164), 0.42, (12, 7), 100)
    # broken arcade
    stone = (226, 200, 222)
    for i, x in enumerate((26, 90, 154, 218)):
        h = (190, 176, 184, 112)[i]
        s.cylinder(x - 10, 412 - h, 20, h, stone, 0.5, (20, 13, 0.1))
        s.rect(x - 16, 408 - h, 32, 9, dim(stone, 1.08))
        s.rect(x - 16, 408, 32, 9, dim(stone, 0.85))
    for a, b, y in ((26, 90, 222), (90, 154, 230)):
        mid, r = (a + b) / 2, (b - a) / 2
        arch = np.hypot(XX - mid, YY - y)
        s.paint((arch < r + 14) & (arch > r - 6) & (YY <= y), np.array(stone) * (s.blocks(13, 9, 0.12) * np.interp(XX, (a, b), (1.05, 0.8)))[..., None])
    s.rect(4, 176, 150, 12, dim(stone, 1.05))
    for x in (44, 100, 140):  # ivy
        s.lump(x, 186, 20, 10, (90, 200, 160), 0.25, 0.9, 6)
        s.stroke([(x, 190), (x + 4, 214)], (70, 176, 146), 4)

    # glass conservatory
    x, y, r = 480, 442, 112
    s.ball(x, y, r, (150, 214, 250), cut=y, light=(-0.45, -0.6))
    s.paint((np.hypot(XX - x, YY - y) < r - 6) & (YY < y) & (s.field(26, 20, 2) > 0.52) & (YY > y - 70), (106, 206, 160))
    s.lump(x - 34, y - 36, 32, 28, (255, 140, 180), 0.2, 0.8, 8)
    s.lump(x + 40, y - 30, 30, 26, (255, 186, 120), 0.2, 0.8, 8)
    s.rect(x - 38, y - 18, 7, 18, (150, 100, 130))
    s.rect(x + 38, y - 14, 7, 14, (150, 100, 130))
    rib = (250, 250, 255)
    for a in (-0.95, -0.6, -0.22, 0.22, 0.6, 0.95):
        s.stroke(curve([(x + a * r, y), (x + a * r * 0.82, y - r * 0.62 * math.sqrt(1.12 - a * a * 0.8)), (x + a * r * 0.2, y - r * 0.97)], 24), rib, 3)
    for h in (0.4, 0.74):
        w = r * math.sqrt(1 - h * h)
        s.stroke([(x - w, y - r * h), (x + w, y - r * h)], rib, 3)
    s.d.arc([x - r, y - r, x + r, y + r], 180, 360, fill=rib + (255,), width=5)
    s.oval(x, y - r - 6, 8, 9, (255, 214, 130))
    s.rect(x - r - 8, y - 4, 2 * r + 16, 14, (240, 222, 236), (176, 150, 196))
    s.d.pieslice([x - 24, y - 44, x + 24, y + 28], 180, 360, fill=(250, 240, 250, 255))
    with s.move("flicker", glow=0.6):
        s.d.pieslice([x - 17, y - 36, x + 17, y + 24], 180, 360, fill=(255, 226, 130, 255))

    # umbrella trees, cypresses
    for x, h, c in ((92, 190, (255, 130, 176)), (246, 128, (255, 158, 150)), (884, 220, (255, 124, 180)), (762, 150, (250, 160, 214))):
        base = hill[x] + 10
        with s.move("sway", foliage="leaf", amp=1.7):
            s.taper([(x, base), (x - h * 0.06, base - h * 0.36), (x + h * 0.03, base - h * 0.7)], h * 0.12, h * 0.06, (150, 92, 120))
            s.taper([(x - h * 0.03, base - h * 0.42), (x + h * 0.2, base - h * 0.68)], h * 0.05, h * 0.03, (150, 92, 120))
            for dx, dy, rx, tone in ((-0.24, 0.7, 0.24, 0.72), (0.24, 0.7, 0.24, 0.66), (0.0, 0.76, 0.32, 0.9), (-0.1, 0.86, 0.24, 1.08), (0.14, 0.85, 0.2, 1.0)):
                s.lump(x + dx * h, base - dy * h, rx * h, 0.1 * h, dim(c, tone), 0.12, 0.8, 9)
    for x, h in ((330, 120), (352, 88), (628, 112), (652, 140)):
        with s.move("sway", amp=1.4):
            s.lump(x, 446 - h * 0.45, h * 0.15, h * 0.5, (70, 178, 176), 0.08, 1.0, 9)
    s.crystal(304, 462, 54, (120, 230, 255), 5)
    s.crystal(690, 464, 60, (240, 150, 255), 5)
    front = np.full(W, 470.0) + s.line(0, 8, 0.4, 4)
    s.land(front, (126, 206, 196), (70, 110, 176), 0.42, (10, 7), 70)
    s.poly([(456, 452), (504, 452), (560, 528), (410, 528)], (246, 220, 226), (206, 170, 204))
    for x in (402, 560):  # lanterns along the path
        s.rect(x - 4, 452, 8, 40, stone, dim(stone, 0.6))
        with s.move("flicker", glow=1.0):
            s.ball(x, 446, 10, (255, 236, 150), light=(-0.2, -0.3))

    def jelly(x, y, r, c):  # round jelly with a leaf sprout, dozing
        s.ball(x, y, r * 1.12, c, ry=r * 0.92, light=(-0.4, -0.6))
        s.paint(np.clip(1 - np.hypot((XX - x) / (r * 0.8), (YY - y - r * 0.4) / (r * 0.4)), 0, 1) * 0.5, mix(c, (255, 255, 255), 0.6))
        s.oval(x - r * 0.4, y - r * 0.5, r * 0.22, r * 0.16, (255, 255, 255))
        for side in (-1, 1):
            s.stroke([(x + side * r * 0.42 - 4, y), (x + side * r * 0.42 + 4, y)], (60, 40, 80), 3)
            s.taper([(x, y - r * 0.85), (x + side * r * 0.3, y - r * 1.3), (x + side * r * 0.7, y - r * 1.25)], 6, 3, (110, 214, 120))
    for x, y, r, c, p in ((330, 112, 17, (255, 170, 210), 7), (640, 116, 14, (170, 235, 255), 6), (900, 96, 20, (255, 220, 140), 8)):  # floaters
        with s.move("bob", amp=3, period=p):
            jelly(x, y, r, c)
            s.stroke([(x, y + r), (x + 3, y + r + 14)], (250, 240, 255), 2)
    s.grass(518, [(150, 130, 230), (190, 160, 250), (120, 210, 200), (240, 170, 220)], 15, 5)
    for x, c in ((284, (130, 180, 255)), (384, (255, 160, 200)), (536, (130, 180, 255)), (680, (255, 200, 130))):  # big flowers
        with s.move("sway", amp=1.3):
            s.stroke([(x, 526), (x, 496)], (84, 176, 130), 4)
            for a in range(0, 360, 60):
                t = math.radians(a)
                s.oval(x + 9 * math.cos(t), 490 + 9 * math.sin(t), 6, 6, c)
            s.oval(x, 490, 5, 5, (255, 236, 140))
    for x, y, r, c, p in ((344, 492, 21, (255, 120, 170), 1.7), (606, 494, 24, (120, 205, 255), 2.1), (644, 512, 16, (255, 206, 96), 1.4),
                          (306, 512, 15, (160, 232, 140), 1.5), (430, 516, 13, (206, 150, 255), 1.3)):
        with s.move("bob", amp=1.5, period=p):
            jelly(x, y, r, c)
    s.save("1657630", title="Pastel ranch", game="Slime Rancher 2", plants=0.95, back="#4a62c8 #a08fe8 #ffc6dc", particles="spores")


def inferno():
    """379720: a horned citadel in a wasteland of giant bones, lava and chains."""
    s = Scene(71)
    s.mountain(s.line(300, 90, 0.6, 7), (104, 72, 34), size=34)
    s.fade((176, 104, 30), 0.42)
    # citadel
    rock = (112, 84, 66)
    for x, w, h in ((372, 40, 118), (548, 40, 118), (404, 44, 178), (512, 44, 178)):
        s.cylinder(x, 440 - h, w, h, rock, 0.4, (13, 10, 0.24))
        s.poly([(x - 6, 442 - h), (x + w * 0.3, 424 - h), (x + w / 2, 372 - h), (x + w * 0.7, 424 - h), (x + w + 6, 442 - h)], (84, 60, 50), (50, 34, 32))
        s.rect(x + w * 0.4, 462 - h, 8, 20, (255, 210, 90))
    s.wall(434, 292, 92, 160, dim(rock, 0.92), 15, 11, 0.26)
    for side in (-1, 1):  # the horns
        s.taper([(480 + side * 34, 300), (480 + side * 96, 268), (480 + side * 124, 206), (480 + side * 96, 158)], 32, 4, (156, 128, 92), (230, 200, 140))
        s.taper([(480 + side * 40, 340), (480 + side * 84, 330), (480 + side * 104, 300)], 16, 3, (140, 112, 82))
    s.wall(348, 402, 264, 52, dim(rock, 0.85), 18, 10, 0.26)
    for x in range(348, 612, 22):
        s.poly([(x, 402), (x + 7, 384), (x + 14, 402)], dim(rock, 0.8))
    # glowing maw as the gate
    s.d.pieslice([428, 352, 532, 520], 180, 360, fill=(36, 18, 18, 255))
    with s.move("flicker", glow=0.95):
        s.d.pieslice([438, 364, 522, 520], 180, 360, fill=(255, 110, 24, 255))
        s.d.pieslice([452, 384, 508, 520], 180, 360, fill=(255, 220, 110, 255))
    for i in range(6):
        x = 442 + i * 15
        s.poly([(x - 6, 362 + abs(i - 2.5) * 9), (x + 6, 362 + abs(i - 2.5) * 9), (x, 388 + abs(i - 2.5) * 6)], (226, 206, 160))
    with s.move("flicker", glow=1.2):
        for side in (-1, 1):
            s.poly([(480 + side * 12, 328), (480 + side * 36, 314), (480 + side * 34, 334)], (255, 70, 34))
    with s.move("shimmer", speed=6, amp=0, glow=0.9, fill=0.85):  # energy column
        s.rect(474, 0, 12, 292, (255, 60, 40))
        s.rect(478, 0, 4, 292, (255, 210, 180))

    # floating rocks
    for x, y, w, p in ((246, 150, 50, 9), (704, 128, 60, 11), (300, 74, 34, 7), (650, 60, 40, 8)):
        with s.move("bob", amp=2, period=p):
            s.lump(x, y, w * 0.6, w * 0.3, (134, 96, 66), 0.25, 0.9)
            s.poly([(x - w * 0.5, y + 3), (x + w * 0.5, y + 3), (x + w * 0.1, y + w * 0.62), (x - w * 0.1, y + w * 0.5)], (96, 64, 48), (44, 26, 26))

    ridge = s.line(432, 24, 0.6, 7) - bump(60, 120, 60) - bump(900, 120, 66) + bump(480, 170, 20)
    s.mountain(ridge, (112, 66, 44), size=24)
    # ribs of something enormous
    bone = (206, 184, 140)
    for x, reach, h, w in ((16, 60, 330, 34), (84, 74, 290, 31), (152, 80, 236, 27), (216, 74, 176, 22),
                           (944, -60, 340, 34), (876, -76, 300, 31), (808, -82, 246, 27), (744, -76, 184, 22)):
        s.taper([(x, 462), (x - reach * 0.32, 462 - h * 0.45), (x - reach * 0.05, 462 - h * 0.82), (x + reach, 462 - h)], w, 5, bone)
        s.lump(x, 456, w * 0.8, 13, (120, 84, 60), 0.2, 0.8)
    # chains
    for x, n in ((330, 9), (392, 6), (586, 7), (644, 10)):
        with s.move("sway", amp=0.8, wave=0):
            for k in range(n):
                s.d.ellipse([x - 4, k * 12, x + 4, k * 12 + 14], outline=(150, 134, 120, 255), width=3)
    # lava falls feeding the river
    for x, w, top in ((300, 20, 416), (652, 24, 410)):
        s.lump(x + w / 2, top + 4, w * 1.6, 20, (100, 60, 44), 0.2, 0.9)
        with s.move("fall", speed=9, glow=0.6):
            s.rect(x, top, w, 72, (255, 150, 40), (255, 96, 24))
            s.rect(x + w * 0.35, top, w * 0.3, 72, (255, 226, 120))
    with s.move("flow", speed=-4, glow=0.55):
        wind = 488 + 9 * np.sin(XX / 70) + 4 * np.sin(XX / 23)
        deep = np.abs(YY - wind) / 24
        crust = s.field(20, 6, 2) > 0.62
        s.paint(deep < 1, np.where(crust[..., None], np.array((112, 34, 20)), np.array([255, 212, 90]) * (1 - deep[..., None] * 0.55) * [1, 0.86, 0.6]))
    s.mountain(np.full(W, 512.0) + s.line(0, 8, 0.6, 9), (92, 54, 40), size=18)

    def skull(x, y, k):
        s.lump(x, y, 15 * k, 13 * k, bone, 0.05, 0.4, 8)
        s.rect(x - 8 * k, y + 7 * k, 16 * k, 8 * k, dim(bone, 0.85))
        for side in (-1, 1):
            s.oval(x + side * 6 * k, y + 1 * k, 4 * k, 4 * k, (34, 18, 18))
            s.taper([(x + side * 11 * k, y - 6 * k), (x + side * 22 * k, y - 11 * k), (x + side * 24 * k, y - 22 * k)], 7 * k, 2, (160, 136, 100))
        for i in range(-2, 3):
            s.rect(x + i * 3.4 * k - 1, y + 9 * k, 2, 6 * k, (60, 36, 30))
    skull(392, 508, 1.1)
    skull(580, 512, 0.9)
    for x, y in ((420, 440), (540, 440), (244, 404), (716, 404)):
        s.poly([(x - 14, y - 10), (x + 14, y - 10), (x + 6, y + 4), (x - 6, y + 4)], (84, 64, 60))
        s.rect(x - 3, y + 2, 6, 22, (70, 52, 50))
        s.fire(x, y - 8, 26)
    s.save("379720", title="Inferno", game="DOOM", sky="off", season="off", particles="embers", back="#1a1206 #6e4a10 #d8781c")


def future_city():
    """2357570: sunny harbour where an old town meets bright future towers."""
    s = Scene(81)
    s.sky()
    for x in range(-10, W, 34):  # hazy skyline across the bay
        h = s.rng.randrange(40, 150) * (1.2 if 240 < x < 720 else 0.8)
        s.rect(x, 372 - h, s.rng.randrange(18, 32), h, (136, 178, 220), (176, 206, 232))
        if s.rng.random() < 0.4:
            s.rect(x + 9, 352 - h, 3, 22, (150, 188, 226))
    s.mountain(s.line(356, 22, 0.4, 4), (150, 190, 206), size=50, light=0.5)
    with s.move("flow", speed=2.2, mirror=1):
        s.land(np.full(W, 372.0), (60, 150, 214), (40, 112, 186), 0.12, (60, 5))
        for _ in range(60):
            x, y = s.rng.randrange(W), s.rng.randrange(376, 430)
            s.stroke([(x, y), (x + s.rng.randrange(10, 44), y)], (190, 232, 252), 3)
    with s.move("fly", speed=1.4, gap=30, bob=0.6):  # catamaran
        s.poly([(560, 398), (616, 398), (606, 408), (568, 408)], (250, 250, 252))
        s.poly([(588, 352), (588, 394), (562, 394)], (255, 150, 60))
        s.poly([(592, 360), (592, 394), (612, 394)], (240, 244, 250))

    white, glass, orange = (244, 247, 252), (70, 160, 226), (255, 146, 40)

    def spire(x, w, top, base, twist):  # curved tower of glass bands
        n = 26
        for i in range(n):
            f = i / (n - 1)
            y0, y1 = top + (base - top) * i / n, top + (base - top) * (i + 1) / n
            ww = w * (0.42 + 0.58 * f**0.7)
            cx = x + twist * math.sin(f * 2.6)
            c = glass if i % 3 else white
            s.cylinder(cx - ww / 2, int(y0), ww, y1 - y0 + 1, c, 0.42)
        s.taper([(x, top + 4), (x + 1, top - 20), (x, top - 44)], 8, 2, white)
    spire(214, 74, 128, 420, 16)
    spire(130, 56, 206, 420, -12)
    spire(748, 66, 160, 420, -14)
    with s.move("blink", period=2, off=0.7, glow=1.2):
        for x, y in ((214, 82), (130, 160), (748, 114)):
            s.oval(x, y, 5, 5, (255, 120, 50))
    with s.move("shimmer", speed=3, amp=0, fill=0.6, glow=0.55):  # holographic rings
        for x, y, r in ((222, 216, 66), (744, 236, 58)):
            ring = np.hypot((XX - x) / r, (YY - y) / (r * 0.24))
            s.paint((np.abs(ring - 1) < 0.13), (110, 226, 255))

    # observatory on the cliff
    s.mountain(np.where(X > 800, 318 - bump(900, 60, 14) + s.line(0, 8, 0.6, 9) + np.clip(840 - X, 0, 40) * 2.4, 900.0), (206, 168, 124), size=22)
    s.lump(884, 318, 74, 11, (110, 184, 88), 0.1, 0.9, 7)
    s.cylinder(834, 272, 100, 44, white, 0.45)
    s.rect(834, 288, 100, 7, orange)
    s.ball(884, 274, 50, white, cut=274, light=(-0.5, -0.55))
    s.poly([(872, 278), (882, 224), (900, 226), (894, 278)], (40, 66, 104))
    s.taper([(888, 254), (908, 222), (930, 190)], 20, 15, (214, 222, 234))
    s.oval(931, 188, 10, 9, (110, 214, 255))

    # monorail over the bay
    s.rect(0, 336, W, 7, white, (170, 180, 200))
    for x in range(60, W, 150):
        s.poly([(x - 6, 343), (x + 6, 343), (x + 10, 424), (x - 10, 424)], (216, 224, 236), (150, 160, 184))

    def train():
        s.poly([(430, 322), (456, 308), (690, 308), (716, 322), (716, 336), (430, 336)], white, (186, 196, 214))
        s.rect(452, 314, 244, 10, (34, 74, 124))
        s.rect(436, 328, 276, 4, orange)
        for x in (512, 574, 636):
            s.rect(x, 308, 3, 28, (150, 160, 182))
    with s.move("fly", speed=-26, gap=300, bob=0):
        train()

    # old town, left and right
    def house(x, w, h, color, roof, awning, base=462):
        y = base - h
        s.wall(x, y, w, h, color, 60, 9, 0.05, (1.06, 0.84))
        s.tiles([(x - 7, y + 2), (x + 8, y - 22), (x + w - 8, y - 22), (x + w + 7, y + 2)], roof, 7, 6, 0.24)
        for r in range(int((h - 40) // 40)):
            for k in range(int(w // 34)):
                wx, wy = x + 12 + k * 34, y + 13 + r * 40
                s.window(wx, wy, 13, 18, LAMP if (r * 3 + k + x) % 4 == 0 else (96, 150, 186), (250, 240, 222), False)
                s.rect(wx - 6, wy - 1, 4, 20, awning)
                s.rect(wx + 15, wy - 1, 4, 20, awning)
                s.lump(wx + 6, wy + 22, 9, 4, (214, 80, 110), 0.2, 0.8, 5)
        for k in range(int(w // 8)):
            s.poly([(x + k * 8, base - 32), (x + k * 8 + 8, base - 32), (x + k * 8 + 8, base - 20), (x + k * 8 + 4, base - 17), (x + k * 8, base - 20)], awning if k % 2 else (252, 248, 240))
        s.rect(x + 6, base - 18, w - 12, 18, (92, 66, 56))
        s.rect(x + 12, base - 15, w * 0.35, 13, (190, 220, 232))
    terra = (214, 106, 66)
    house(-14, 84, 190, (250, 214, 160), terra, (60, 140, 150))
    house(66, 78, 150, (244, 178, 142), dim(terra, 0.9), (210, 90, 70))
    house(866, 104, 128, (250, 222, 176), terra, (60, 120, 170))
    house(790, 80, 100, (238, 190, 170), dim(terra, 0.9), (90, 150, 110))
    # clock tower
    s.wall(152, 292, 46, 170, (240, 208, 160), 12, 9, 0.12)
    s.cone(146, 294, 58, 46, terra)
    s.oval(175, 318, 14, 14, (252, 250, 244))
    s.stroke([(175, 318), (175, 309)], (50, 46, 60), 3)
    s.stroke([(175, 318), (182, 321)], (50, 46, 60), 3)

    # plaza
    s.poly([(0, 436), (W, 436), (W, H), (0, H)], (236, 214, 180), (176, 146, 124))
    s.paint((YY > 436) * (((YY - 436) % 17 < 3) | (np.abs(((XX - 480) / (YY - 380) * 60) % 34) < 2.6)) * 0.3, (120, 92, 88))
    s.rect(0, 430, W, 8, white, (190, 190, 200))
    for x in range(8, W, 32):
        s.rect(x, 414, 5, 18, white)
    s.rect(0, 411, W, 4, white)
    s.palm(318, 470, 128, (92, 186, 84))
    s.palm(664, 474, 142, (92, 186, 84), lean=-0.1)
    for x in (290, 700):
        s.rect(x - 3, 372, 6, 92, (70, 80, 104))
        with s.move("flicker", glow=0.8):
            s.oval(x, 368, 9, 9, LAMP)

    # escort vehicle hovering over the plaza
    with s.move("shimmer", speed=5, amp=0, glow=0.7, fill=0.7):
        s.oval(486, 503, 120, 7, (90, 214, 255))
    with s.move("bob", amp=0.8, period=3.4):
        s.poly([(362, 486), (376, 456), (432, 440), (560, 440), (604, 458), (614, 486), (590, 496), (384, 496)], white, (156, 168, 192))
        s.poly([(362, 486), (614, 486), (590, 498), (384, 498)], (60, 72, 100))
        s.poly([(388, 458), (430, 443), (452, 443), (444, 464), (384, 468)], (40, 110, 180), (20, 50, 100))
        s.poly([(396, 456), (428, 446), (438, 446), (414, 462)], (180, 236, 255))
        s.rect(376, 472, 232, 6, orange)
        s.poly([(470, 442), (482, 416), (554, 416), (566, 442)], (210, 218, 232), (130, 142, 170))
        for x in (400, 470, 552):
            s.oval(x + 12, 494, 17, 7, (40, 50, 76))
    with s.move("flicker", glow=1.0):
        s.poly([(488, 440), (496, 420), (540, 420), (548, 440)], (90, 224, 255))
        s.rect(500, 424, 36, 10, (220, 252, 255))
    for x, y, c in ((336, 400, (110, 226, 255)), (628, 396, (255, 170, 90))):  # floating signs
        with s.move("bob", amp=1.2, period=5, glow=0.35, fill=0.75):
            s.rect(x - 24, y - 17, 48, 32, c)
            s.rect(x - 19, y - 11, 26, 4, (255, 255, 255))
            s.rect(x - 19, y - 3, 38, 4, (255, 255, 255))
            s.rect(x - 19, y + 5, 18, 4, (255, 255, 255))

    def drone(k, x, y):
        s.lump(x, y, 13, 8, white, 0.03, 0.1)
        s.rect(x - 9, y - 1, 7, 4, (90, 214, 255))
        for side in (-1, 1):
            s.stroke([(x + side * 10, y - 3), (x + side * 21, y - 9)], (120, 132, 156), 3)
            w = 12 if k else 6
            s.rect(x + side * 21 - w, y - 12, 2 * w, 3, (220, 232, 244))
    for x, y, speed in ((420, 118, -7), (150, 96, 5.5), (800, 70, -9)):
        s.frames(10, [lambda k=k, x=x, y=y: drone(k, x, y) for k in (0, 1)], kind="fly", speed=speed, gap=50, bob=2.4)
    s.save("2357570", title="Harbour city", game="Overwatch")


def night_shift():
    """319510: the guard's desk between two dark doorways."""
    s = Scene(91)
    # back wall with panelling and a checkered strip
    s.wall(0, 0, W, 420, (104, 72, 78), 44, 200, 0.12, (0.9, 0.9))
    s.fade((6, 4, 10), np.clip(np.hypot((XX - 480) / 560, (YY - 190) / 330), 0, 1) ** 1.8 * 0.72)
    for row in range(2):
        for k in range(0, W, 14):
            if (k // 14 + row) % 2:
                s.rect(k, 300 + row * 9, 14, 9, dim((206, 196, 196), 1 - 0.8 * min(abs(k - 480) / 480, 1)))
            else:
                s.rect(k, 300 + row * 9, 14, 9, dim((170, 44, 50), 1 - 0.8 * min(abs(k - 480) / 480, 1)))
    # drawings and notices pinned to the wall
    paper = [(230, 220, 190), (200, 214, 222), (236, 200, 170), (214, 226, 196)]
    spots = [(268, 158, 34, 44), (310, 150, 42, 34), (308, 196, 36, 46), (262, 214, 38, 34), (650, 152, 40, 48), (696, 164, 30, 38), (652, 210, 46, 34),
             (704, 212, 28, 44), (606, 250, 34, 34), (352, 248, 34, 38), (560, 262, 30, 28), (394, 262, 30, 28)]
    for i, (x, y, w, h) in enumerate(spots):
        c = dim(paper[i % 4], 0.95)
        s.poly([(x, y + i % 3), (x + w, y + (i * 5) % 4), (x + w - 2, y + h), (x + 2, y + h - i % 3)], c, dim(c, 0.6))
        ink = ((190, 60, 60), (60, 90, 170), (70, 140, 80), (200, 140, 50))[i % 4]
        if i % 3 == 0:  # a crayon sun and house
            s.oval(x + w * 0.3, y + h * 0.3, 5, 5, ink)
            s.poly([(x + w * 0.45, y + h * 0.8), (x + w * 0.45, y + h * 0.55), (x + w * 0.65, y + h * 0.38), (x + w * 0.85, y + h * 0.55), (x + w * 0.85, y + h * 0.8)], ink)
        else:
            for k in range(4):
                s.rect(x + 5, y + 7 + k * 8, w * (0.7 - 0.12 * (k % 3)), 3, ink)
    # garland of stars and pennants
    line = curve([(236, 40), (360, 96), (480, 112), (600, 96), (724, 40)], 60)
    s.stroke(line, (140, 128, 120), 2)
    for i in range(4, 58, 7):
        x, y = line[i]
        c = ((214, 60, 70), (236, 176, 60), (70, 150, 220), (110, 190, 100))[i // 7 % 4]
        s.poly([(x - 11, y), (x + 11, y), (x, y + 24)], c, dim(c, 0.6))
    # doorways to left and right
    for side in (-1, 1):
        px = lambda d: 480 + side * d
        s.poly([(px(250), 128), (px(400), 60), (px(400), 470), (px(250), 424)], (132, 118, 118), (70, 60, 66))
        s.poly([(px(262), 146), (px(386), 90), (px(386), 460), (px(262), 416)], (10, 8, 16), (20, 16, 28))
        s.poly([(px(400), 40), (px(480), 0), (px(480), H), (px(400), 476)], (48, 34, 44), (22, 16, 24))
        s.poly([(px(262), 416), (px(386), 460), (px(386), 470), (px(262), 424)], (90, 80, 84))
        for k in range(5):  # floor tiles vanishing down the hall
            a, b = 262 + k * 25, 262 + (k + 1) * 25
            s.poly([(px(a), 398 + (a - 262) * 0.28), (px(b), 398 + (b - 262) * 0.28), (px(b), 416 + (b - 262) * 0.36), (px(a), 416 + (a - 262) * 0.36)],
                   (74, 62, 74) if k % 2 else (32, 26, 38))
        s.rect(px(424) - 13, 226, 27, 74, (96, 92, 98), (56, 54, 62))
        with s.move("flicker", glow=0.9):
            s.rect(px(424) - 8, 233, 17, 25, (255, 54, 44))
        with s.move("blink", period=9 + side * 2, off=2.2, glow=0.8):
            s.rect(px(424) - 8, 268, 17, 25, (226, 240, 255))
    # something waits in the halls
    for x, y, c, period, off in ((166, 232, (255, 240, 170), 13, 7.5), (790, 214, (255, 90, 76), 19, 12)):
        with s.move("blink", period=period, off=off, glow=1.3):
            for dx in (-15, 15):
                s.oval(x + dx, y, 8, 9, c)
    for x, y, r in ((166, 290, 1.0), (790, 276, 1.12)):  # shapes barely darker than the dark
        s.lump(x, y, 38 * r, 62 * r, (26, 22, 36), 0.05, 0.3)

    # swinging lamp
    def lamp(k):
        x = 480 + 9 * math.sin(k * math.pi / 4)
        s.stroke([(480, 0), (x, 44)], (110, 100, 96), 4)
        s.poly([(x - 40, 72), (x - 13, 42), (x + 13, 42), (x + 40, 72)], (196, 110, 52), (128, 62, 34))
        s.oval(x, 76, 19, 11, (255, 236, 134))
    s.frames(3, [lambda k=k: lamp(k) for k in range(8)], glow=0.75, phase=0)

    # desk
    s.poly([(196, 420), (764, 420), (830, 470), (130, 470)], (120, 96, 92), (70, 54, 58))
    s.poly([(130, 470), (830, 470), (820, H), (140, H)], (52, 40, 48), (22, 16, 24))
    for k in range(130, 830, 24):
        s.rect(k, 470, 12, 9, (206, 200, 200) if k // 24 % 2 else (40, 32, 38))
    for x in (212, 640):
        s.rect(x, 488, 104, 30, (78, 62, 68), (44, 34, 42))
        s.rect(x + 42, 500, 20, 4, (170, 160, 150))
    # stacked monitors
    def screen(x, y, w, h, tint):
        s.rect(x - 7, y - 7, w + 14, h + 16, (146, 138, 130), (84, 78, 80))
        s.rect(x, y, w, h, dim(tint, 0.35))
        with s.move("flow", speed=10, glow=0.35):
            for k in range(int(h // 6)):
                for j in range(4):
                    s.rect(x + s.rng.randrange(0, int(w - 14)), y + 1 + k * 6, s.rng.randrange(8, 14), 4, dim(tint, s.rng.uniform(0.5, 1.1)))
    screen(300, 352, 84, 58, (110, 236, 190))
    screen(398, 366, 62, 44, (130, 190, 240))
    screen(402, 312, 54, 36, (110, 236, 190))
    screen(592, 354, 82, 56, (130, 190, 240))
    s.rect(330, 418, 22, 8, (90, 84, 86))
    with s.move("blink", period=2, off=1, glow=1.0):
        s.rect(376, 414, 6, 5, (255, 60, 50))
    # fan
    s.oval(530, 372, 42, 42, (60, 56, 64))

    def blades(turn):
        for a in (0, 120, 240):
            t = math.radians(a + turn)
            u = math.radians(a + turn + 55)
            s.poly([(530, 372), (530 + 36 * math.cos(t), 372 + 36 * math.sin(t)), (530 + 33 * math.cos((t + u) / 2), 372 + 33 * math.sin((t + u) / 2)),
                    (530 + 24 * math.cos(u), 372 + 24 * math.sin(u))], (190, 204, 214), (120, 134, 150))
        s.oval(530, 372, 7, 7, (226, 230, 236))
    s.frames(12, [lambda k=k: blades(k * 30) for k in range(4)])
    for r in (42, 28):
        s.d.ellipse([530 - r, 372 - r, 530 + r, 372 + r], outline=(168, 172, 184, 255), width=3)
    s.poly([(524, 414), (536, 414), (552, 434), (508, 434)], (150, 154, 166), (90, 92, 104))
    # cup, crumpled paper, cables
    s.cylinder(486, 414, 24, 30, (236, 232, 226), 0.45)
    s.rect(486, 424, 24, 7, (214, 60, 60))
    s.stroke([(499, 414), (508, 396)], (230, 90, 90), 3)
    for x, y in ((566, 440), (456, 446), (580, 446)):
        s.lump(x, y, 10, 7, (214, 206, 190), 0.3, 1.0, 5)
    for pts in ([(384, 414), (430, 440), (470, 436), (520, 460)], [(674, 412), (700, 444), (690, 470)]):
        s.stroke(curve(pts), (34, 28, 36), 4)
    for x, y in ((250, 66), (712, 74)):  # cobwebs
        for a in range(5):
            s.stroke([(x, y), (x + 44 * math.cos(0.4 * a), y + 44 * math.sin(0.4 * a))], (88, 80, 92), 1)
    s.save("319510", title="Night shift", game="Five Nights at Freddy's", sky="off", season="off", back="#07050c #100b18 #0c0910")


def endless_run():
    """1353300: a tiny swordsman running past a village and a pink forest."""
    s = Scene(101)
    s.sky()
    for i, x in enumerate(range(20, W, 118)):  # distant pillars
        h = 90 + (i * 53) % 110
        s.rect(x, 400 - h, 34, h, (176, 196, 240), (206, 200, 240))
        s.rect(x - 4, 396 - h, 42, 9, (196, 212, 248))
    s.mountain(s.line(334, 30, 0.35, 3) - bump(700, 170, 50), (112, 190, 176), size=60, light=0.5)
    s.fade((186, 214, 246), 0.34)
    hill = s.line(384, 22, 0.35, 3) - bump(220, 160, 40)
    s.land(hill, (128, 212, 92), (66, 160, 88), 0.2, (30, 10))

    with s.move("scroll", speed=1.6):  # far trees
        for x in range(12, W, 80):
            h = s.rng.randrange(84, 140)
            c = s.rng.choice(((250, 150, 206), (236, 120, 190), (255, 176, 214)))
            s.taper([(x + 20, 440), (x + 18, 440 - h * 0.6)], 11, 7, (130, 80, 104))
            for dx, dy, r in ((-0.22, 0.62, 0.24), (0.22, 0.64, 0.22), (0, 0.84, 0.26)):
                s.lump(min(max(x + 20 + dx * h, 34), W - 34), 440 - dy * h, r * h, r * h * 0.86, c, 0.14, 0.7, 8)

    with s.move("scroll", speed=4):  # village street
        def cottage(x, w, h, wall, roof):
            y = 446
            s.wall(x, y - h, w, h, wall, 12, 8, 0.14)
            for dx in (0, w - 7, w * 0.5 - 3):
                s.rect(x + dx, y - h, 7, h, (128, 78, 58))
            s.rect(x, y - h * 0.52, w, 6, (128, 78, 58))
            s.tiles([(x - 12, y - h + 3), (x + 10, y - h - 42), (x + w - 10, y - h - 42), (x + w + 12, y - h + 3)], roof, 10, 7, 0.22)
            s.rect(x + w - 32, y - h - 58, 14, 28, (150, 146, 160))
            s.window(x + 14, y - h * 0.44, 18, 18)
            s.window(x + w - 34, y - h * 0.44, 18, 18)
            s.rect(x + w * 0.5 + 6, y - 30, 20, 30, (104, 60, 48))
        cottage(56, 104, 74, (236, 220, 200), (214, 66, 62))
        cottage(196, 84, 62, (212, 206, 216), (92, 110, 196))
        cottage(560, 118, 80, (236, 214, 184), (206, 60, 60))
        cottage(716, 82, 60, (226, 222, 230), (226, 130, 60))
        for x in range(320, 540, 26):  # fence
            s.rect(x, 420, 7, 28, (176, 112, 70))
        s.rect(316, 427, 226, 5, (196, 132, 84))
        for x in (300, 548, 830):
            s.rect(x - 2, 392, 5, 54, (80, 70, 90))
            s.oval(x, 388, 8, 9, LAMP)
        for x in (850, 890, 934):
            s.lump(x, 436, 24, 18, (96, 190, 90), 0.2, 0.9, 7)
        s.fade((170, 206, 240), 0.3)

    # ground: bright turf over dark earth with fossils
    s.rect(0, 444, W, 90, (94, 60, 92), (52, 32, 66))
    s.paint((YY > 470) * (s.field(16, 9, 2) > 0.62) * 0.8, (128, 84, 112))
    with s.move("scroll", speed=8):
        for x in range(0, W, 12):
            d = 8 + (x * 7) % 11
            s.rect(x, 444, 12, 10 + d, (92, 206, 92))
            s.rect(x, 444, 12, 6, (166, 246, 116))
        for x in range(20, W, 106):
            s.lump(x, 490 + (x % 5) * 4, 14, 8, (150, 104, 128), 0.2, 0.8)
            s.poly([(x + 44, 512), (x + 50, 496), (x + 56, 512)], (140, 220, 255), (80, 120, 200))

    def coin(k, x, y):
        w = (9, 6, 2, 6)[k]
        s.oval(x, y, w, 10, (255, 214, 66))
        if w > 4:
            s.oval(x - 1, y - 1, w * 0.55, 6, (255, 244, 150))
    # coin trails travel with the ground
    spots = [(60 + i * 26, 404 - 52 * math.sin(i / 7 * math.pi)) for i in range(8)] + [(420 + i * 24, 344) for i in range(6)] + \
            [(444 + i * 24, 322) for i in range(4)] + [(740 + i * 26, 404 - 58 * math.sin(i / 7 * math.pi)) for i in range(8)]
    for k in range(4):
        with s.move("scroll", speed=8, n=4, i=k, fps=6, phase=0):
            for x, y in spots:
                coin(k, x, y)
    with s.move("scroll", speed=8, phase=0):
        for x, y, w in ((408, 362, 160), (90, 336, 96)):  # floating platforms
            s.rect(x, y, w, 9, (166, 246, 116), (92, 206, 92))
            s.poly([(x, y + 9), (x + w, y + 9), (x + w - 22, y + 28), (x + 22, y + 28)], (140, 92, 120), (86, 54, 90))
        for x in (640, 316):  # treasure chests
            s.rect(x, 424, 38, 22, (190, 116, 62), (140, 78, 46))
            s.poly([(x - 2, 425), (x + 4, 412), (x + 34, 412), (x + 40, 425)], (222, 150, 80))
            s.rect(x + 15, 419, 9, 11, (255, 226, 110))
        for x, c in ((250, (232, 84, 96)), (560, (120, 110, 220)), (880, (232, 84, 96))):  # walking mushrooms
            s.rect(x - 8, 430, 16, 16, (246, 226, 206))
            s.lump(x, 426, 19, 12, c, 0.03, 0.2)
            for dx, dy in ((-9, 422), (2, 419), (10, 425)):
                s.oval(x + dx, dy, 3, 2, (255, 240, 236))
            s.rect(x - 5, 434, 3, 5, (40, 30, 50))
            s.rect(x + 3, 434, 3, 5, (40, 30, 50))

    def runner(k):  # hooded swordsman, scarf flying behind
        x, y = 470, 444
        a = k * math.pi / 3
        up = 3 * abs(math.sin(a))
        for off, tone in ((math.pi, 0.65), (0, 1.0)):
            sw = 13 * math.sin(a + off)
            s.stroke([(x, y - 24 - up), (x + sw * 0.7, y - 13 - up), (x + sw - (5 if math.cos(a + off) < 0 else 0), y - (7 if math.cos(a + off) < 0 else 0))], dim((86, 92, 140), tone), 7)
        s.poly([(x - 10, y - 24 - up), (x + 9, y - 24 - up), (x + 8, y - 48 - up), (x - 7, y - 48 - up)], (54, 140, 150), (34, 92, 112))
        s.poly([(x - 4, y - 48 - up), (x - 40, y - 52 - up + 5 * math.sin(a)), (x - 46, y - 44 - up + 7 * math.sin(a + 1)), (x - 4, y - 42 - up)], (240, 74, 74), (190, 44, 60))
        s.oval(x + 2, y - 57 - up, 11, 11, (40, 108, 124))
        s.oval(x + 6, y - 56 - up, 7, 8, (250, 208, 170))
        s.rect(x + 8, y - 59 - up, 3, 5, (40, 30, 50))
        s.poly([(x - 9, y - 60 - up), (x + 2, y - 72 - up), (x + 13, y - 62 - up), (x + 2, y - 65 - up)], (54, 140, 150))
        s.stroke([(x + 4, y - 40 - up), (x + 18, y - 34 - up)], (250, 208, 170), 5)
        s.poly([(x + 16, y - 36 - up), (x + 48, y - 60 - up), (x + 52, y - 56 - up), (x + 20, y - 30 - up)], (236, 244, 255), (150, 170, 210))
        s.stroke([(x + 14, y - 42 - up), (x + 24, y - 28 - up)], (230, 180, 70), 4)
    def big(k):  # drawn at 1.6 times its size
        img, s.img = s.img, Image.new("RGBA", s.img.size, (0, 0, 0, 0))
        runner(k)
        hero = s.img.crop((400, 350, 560, 450)).resize((256, 160))
        s.img = img
        s.img.alpha_composite(hero, (352, 291))
    s.frames(12, [lambda k=k: big(k) for k in range(6)], phase=0)

    def bat(k):
        x, y = 640, 380
        f = (-9, 0, 8, 0)[k]
        for side in (-1, 1):
            s.poly([(x, y - 2), (x + side * 12, y - 6 + f), (x + side * 27, y + f), (x + side * 18, y + 4 + f * 0.4), (x + side * 9, y + 3)], (120, 76, 170))
        s.oval(x, y, 7, 7, (84, 50, 130))
        s.rect(x - 5, y - 2, 3, 3, (255, 220, 90))
    s.frames(9, [lambda k=k: bat(k) for k in range(4)], kind="fly", speed=-11, gap=70, bob=3)
    s.save("1353300", title="Endless run", game="Idle Slayer")


def voxel_world():
    """304050: block islands with waterfalls, a keep and a portal at sunset."""
    s = Scene(111)
    b = 18

    def cube(x, y, c, size=b):
        """Block seen slightly from above: bright top, lit front, dark right edge."""
        c = dim(c, s.rng.uniform(0.92, 1.08))
        s.rect(x, y, size, size, c)
        s.rect(x, y, size, max(size * 0.34, 3), dim(c, 1.42))
        s.rect(x + size - max(size * 0.2, 3), y + size * 0.34, max(size * 0.2, 3), size * 0.66 + 1, dim(c, 0.58))

    grass, soil, rock = (92, 198, 82), (168, 108, 68), (116, 108, 142)
    s.sky()
    # far block pillars in the haze
    for i, x in enumerate(range(0, W, 54)):
        h = 3 + (i * 7) % 6
        for y in range(h):
            for k in range(2):
                cube(x + k * b, 380 - y * b, (150, 128, 190))
    s.fade((224, 152, 170), 0.45)
    line = s.line(20.2, 2.4, 0.4, 5) - bump(60, 120, 3.4) - bump(900, 130, 4)
    for x in range(0, W, b):
        top = int(line[x])
        for y in range(top, 26):
            cube(x, y * b, mix((70, 150, 140), (60, 90, 140), min((y - top) / 6, 1)))
    s.fade((190, 130, 180), 0.22)

    def block_tree(gx, gy, h, c, wide=1):
        with s.move("sway", foliage="leaf", amp=1.5):
            for i in range(h):
                cube(gx, gy - (i + 1) * b, (142, 88, 58))
            for dy in range(3 + wide):
                r = wide + 1 - (dy + 1) // 2 if dy else wide
                for dx in range(-r, r + 1):
                    cube(gx + dx * b, gy - (h + dy) * b, dim(c, 0.78 + 0.13 * dy))

    def isle(gx, gy, w, gem):
        for dy in range(6):
            inset = (0, 0, 1, 2, 3, 4)[dy] * w // 9
            for dx in range(inset, w - inset - dy // 3):
                cube(gx + dx * b, gy + dy * b, grass if dy == 0 else soil if dy < 3 else rock)
        cube(gx + (w // 2 + 1) * b, gy - b, gem)
        for i in range(3):
            cube(gx + b, gy - (i + 1) * b, (142, 88, 58), b)
        for dx in (-1, 0, 1):
            for dy in (0, 1):
                cube(gx + (1 + dx) * b, gy - (4 + dy) * b, (240, 130, 176) if gem[2] > 200 else (250, 176, 80))
        cube(gx + b, gy - 6 * b, (250, 160, 196) if gem[2] > 200 else (255, 206, 110))
    for gx, gy, w, gem, p in ((36, 162, 9, (110, 230, 255), 11), (742, 196, 11, (255, 214, 90), 13), (306, 88, 6, (110, 230, 255), 9)):
        with s.move("bob", amp=1.6, period=p, phase=0.4):
            isle(gx, gy, w, gem)
    for x, top, h in ((144, 184, 236), (868, 218, 200)):  # waterfalls off the islands
        with s.move("fall", speed=15, fill=0.85, glow=0.08):
            for k in range(0, h, 9):
                s.rect(x, top + k, 20, 9, (120, 206, 250) if (k // 9) % 3 else (226, 248, 255))
            s.rect(x + 13, top, 5, h, (236, 252, 255))

    # main island
    near = [int(round(v)) for v in (s.line(24.2, 0.8, 0.4, 5) - bump(480, 170, 1.3))[::b]]
    for i, h in enumerate(near):
        for y in range(h, 30):
            cube(i * b, y * b, grass if y == h else soil if y < h + 2 else rock)
    # keep
    wall, trim = (206, 196, 216), (132, 110, 190)
    base = 22 * b
    for gx in range(20, 34):
        for gy in range(5):
            cube(gx * b, base + (0 - gy) * b + b, wall if (gx + gy) % 5 else dim(wall, 0.86))
    for tx, th in ((18, 9), (33, 9), (24, 8), (28, 8)):
        for gx in range(2):
            for gy in range(th):
                cube((tx + gx) * b, base - gy * b + b, dim(wall, 1.05))
        for gx in range(-1, 3):
            cube((tx + gx) * b, base - th * b + b, trim)
        for gx in range(0, 2):
            cube((tx + gx) * b, base - (th + 1) * b + b, trim)
    for gx in range(20, 33, 2):
        cube(gx * b, base - 4 * b, wall)
    with s.move("flicker", glow=0.9):
        for tx in (18.5, 33.5, 24.5, 28.5):
            s.rect(tx * b + 3, base - 5 * b, 12, 16, LAMP)
    # portal in the gate
    s.rect(24 * b + 9, base - 3 * b, 5 * b, 5 * b, (70, 54, 110))
    with s.move("shimmer", speed=6, amp=0, fill=0.95, glow=0.9):
        s.rect(25 * b, base - 2 * b - 6, 4 * b, 4 * b + 6, (170, 90, 255), (90, 230, 255))
    for gx in (24, 29):
        for gy in range(5):
            cube(gx * b, base - (3 - gy) * b, (96, 84, 130))
    for gx in range(24, 30):
        cube(gx * b, base - 4 * b, (250, 196, 80))

    block_tree(2 * b, near[2] * b, 5, (88, 200, 92), 2)
    block_tree(9 * b, near[9] * b, 4, (255, 140, 190))
    block_tree(40 * b, near[40] * b, 4, (255, 170, 80))
    block_tree(48 * b, near[48] * b, 5, (88, 200, 92), 2)
    for gx, c in ((17, (110, 230, 255)), (36, (220, 130, 255)), (15, (110, 230, 255))):  # crystal clusters
        with s.move("shimmer", speed=1.4, amp=0, fill=1, glow=0.5):
            y = near[gx] * b
            s.rect(gx * b + 4, y - 32, 9, 32, c, dim(c, 0.5))
            s.rect(gx * b + 13, y - 20, 8, 20, dim(c, 0.8), dim(c, 0.4))
            s.rect(gx * b - 4, y - 16, 8, 16, dim(c, 0.9), dim(c, 0.45))

    def dragon(k):  # blocky dragon
        x, y, c = 520, 118, (70, 170, 210)
        q = 9
        put = lambda gx, gy, col=c: s.rect(x + gx * q, y + gy * q, q, q, col)
        for gx in range(-3, 4):
            put(gx, 0), put(gx, 1, dim(c, 0.7))
        for i, gy in enumerate((0, -1, -1, 0)):
            put(4 + i, gy, dim(c, 0.9 - 0.08 * i))
        put(-4, -1), put(-5, -2), put(-6, -2), put(-7, -2), put(-6, -1, dim(c, 0.8)), put(-7, -1, dim(c, 0.8)), put(-5, -3, (255, 210, 90))
        s.rect(x - 6 * q, y - 2 * q + 2, 4, 4, (255, 240, 120))
        rise = (-4, -2, 1, -1)[k]
        for i in range(5):
            gy = round(rise * (i + 1) / 5)
            for d in range(3 - i // 2):
                put(-1 + i // 2 + d, gy - (1 if rise <= 0 else -1), (240, 120, 90) if d else (200, 80, 80))
                put(i, gy + (0 if rise <= 0 else 1), (240, 120, 90))
    s.frames(4, [lambda k=k: dragon(k) for k in range(4)], kind="fly", speed=-9, gap=130, bob=2.5)
    s.save("304050", title="Block realm", game="Trove", back="#34287a #a0559c #ffae70")


def old_kingdom():
    """1343400: a walled castle town with a market, fountain and a wizard's tower."""
    s = Scene(121)
    s.sky()
    s.mountain(s.line(310, 66, 0.55, 5), (120, 140, 178), (226, 234, 246), 40, 40)
    s.fade((168, 196, 226), 0.42)
    s.land(s.line(370, 20, 0.4, 4), (108, 164, 96), (66, 116, 74), 0.35, (24, 10))
    for x in range(-6, W, 30):
        s.lump(x + s.rng.randrange(-8, 8), 384 + s.rng.randrange(-6, 8), 24, 20, dim((82, 146, 74), s.rng.uniform(0.75, 1.1)), 0.15, 0.8, 8)

    stone, slate, red = (192, 180, 164), (86, 98, 124), (200, 64, 54)
    # wizard's tower on a crag
    s.mountain(np.where(np.abs(X - 118) < 100, 300 + np.abs(X - 118) ** 1.5 * 0.14 + s.line(0, 6, 0.6, 9), 900.0), (128, 118, 112), size=20)
    s.cylinder(92, 150, 54, 158, (170, 164, 190), 0.4, (12, 9, 0.16))
    s.cylinder(82, 134, 74, 26, (184, 176, 204), 0.4, (12, 9, 0.16))
    s.cone(74, 136, 90, 78, (96, 70, 160))
    for y in (182, 226, 268):
        s.window(112, y, 11, 17, frame=(90, 84, 110), bars=False)
    with s.move("shimmer", speed=4, amp=0, fill=0.8, glow=1.0):
        s.oval(119, 46, 11, 13, (150, 220, 255))
    with s.move("shimmer", speed=3, amp=0, fill=0.35, glow=0.4):
        s.poly([(114, 40), (124, 40), (130, 0), (108, 0)], (150, 210, 255))

    # castle: outer wall, keep and towers
    s.wall(330, 296, 300, 80, dim(stone, 0.86), 16, 9, 0.16)
    for x in range(330, 630, 20):
        s.rect(x, 284, 11, 13, dim(stone, 0.9))
    for x, w, top, roof in ((366, 46, 226, slate), (548, 46, 226, slate), (444, 72, 196, None)):
        s.cylinder(x, top, w, 300 - top, stone, 0.42, (12, 9, 0.16))
        if roof:
            s.cone(x - 7, top + 2, w + 14, 54, roof)
        else:
            for k in range(0, w, 16):
                s.rect(x + k, top - 12, 9, 13, stone)
        s.window(x + w / 2 - 5, top + 24, 10, 17, frame=(110, 100, 90), bars=False)
    front = 356
    s.wall(268, front, 424, 96, stone, 17, 9, 0.17)
    for x in range(268, 692, 22):
        s.rect(x, front - 13, 12, 14, dim(stone, 1.04))
    for x in (256, 412, 494, 640):
        s.cylinder(x, front - 34, 54, 130, dim(stone, 1.06), 0.42, (12, 9, 0.17))
        s.rect(x - 4, front - 36, 62, 8, dim(stone, 1.12), dim(stone, 0.7))
        for k in range(0, 60, 16):
            s.rect(x - 3 + k, front - 50, 10, 15, dim(stone, 1.1 - k * 0.006))
        s.rect(x + 23, front - 14, 7, 20, (40, 36, 48))
    for x in (277, 661):  # torches
        s.fire(x + 6, front + 34, 15)
    s.d.pieslice([468 - 4, 384, 492 + 4, 520], 180, 360, fill=(60, 44, 40, 255))
    for k in range(467, 494, 6):
        s.rect(k, 392, 2, 60, (120, 112, 110))
    for x in (426, 508):  # long banners
        s.frames(3, [lambda x=x, k=k: (s.poly([(x, front - 8), (x + 26, front - 8), (x + 26 + k, front + 44), (x + 13 + k, front + 56), (x + k, front + 44)], (56, 92, 190), (34, 56, 130)),
                                       s.poly([(x + 13 + k * 0.4, front + 6), (x + 20 + k * 0.4, front + 18), (x + 13 + k * 0.4, front + 30), (x + 6 + k * 0.4, front + 18)], (250, 214, 110)))
                     for k in (-2, 0, 2, 0)])
    for x in (389, 571, 480):  # flags
        top = 172 if x != 480 else 148
        s.rect(x - 1, top - 4, 3, 40, (110, 92, 80))
        s.frames(4, [lambda x=x, top=top, k=k: s.poly([(x + 2, top - 2), (x + 20, top + 2 * k), (x + 40, top + 4 - 3 * k), (x + 22, top + 12 + 2 * k), (x + 2, top + 14)], red, dim(red, 0.7)) for k in (-1, 0, 1, 0)])

    ground = np.full(W, 442.0) + s.line(0, 5, 0.4, 4)
    s.land(ground, (112, 172, 74), (62, 112, 52), 0.38, (11, 7), 100)
    # cobbled square
    s.poly([(440, 444), (520, 444), (690, 528), (270, 528)], (176, 166, 156), (120, 112, 112))
    s.paint(s.poly_mask([(440, 444), (520, 444), (690, 528), (270, 528)]), np.array((178, 168, 158)) * (s.blocks(15, 7, 0.24) * np.interp(YY, (444, 528), (1.05, 0.72)))[..., None])

    # timber-framed house and inn
    def house(x, w, h, base, wall, roof):
        s.wall(x, base - h, w, h, wall, 13, 8, 0.12)
        for dx in (0, w / 3, 2 * w / 3, w - 6):
            s.rect(x + dx, base - h, 6, h, (104, 70, 48))
        for f in (0, 0.48):
            s.rect(x, base - h + f * h, w, 6, (104, 70, 48))
        s.tiles([(x - 14, base - h + 4), (x + 16, base - h - 50), (x + w - 16, base - h - 50), (x + w + 14, base - h + 4)], roof, 10, 7, 0.24)
        s.window(x + w * 0.42, base - h + 14, 18, 20)
        s.window(x + 10, base - h * 0.4, 16, 16)
        s.rect(x + w * 0.7, base - 32, 20, 32, (92, 58, 42))
    house(742, 100, 96, 452, (216, 200, 172), slate)
    house(848, 118, 124, 460, (206, 184, 152), (150, 92, 62))
    s.wall(884, 248, 18, 56, (150, 144, 142), 9, 7)

    # willow
    with s.move("sway", amp=2.6, foliage="leaf"):
        s.taper([(214, 456), (208, 410), (222, 366)], 21, 12, (112, 82, 58))
        s.lump(220, 352, 56, 34, (126, 178, 70), 0.12, 0.7, 9)
        for k in range(13):
            x = 166 + k * 9
            n = 44 + 22 * ((k * 5) % 4)
            s.stroke([(x, 352), (x - 3, 352 + n * 0.5), (x + 1, 352 + n)], dim((132, 190, 76), 0.75 + 0.1 * (k % 4)), 5)

    # market tent
    x, y = 604, 462
    for k in range(8):
        c = (222, 74, 48) if k % 2 else (250, 186, 74)
        s.poly([(x + 48, y - 62), (x - 10 + k * 14.5, y - 30), (x - 10 + (k + 1) * 14.5, y - 30)], c, dim(c, 0.75))
        s.rect(x - 10 + k * 14.5, y - 30, 14.5, 9, dim(c, 0.9))
    for dx in (-6, 98):
        s.rect(x + dx, y - 24, 5, 30, (120, 82, 56))
    s.rect(x - 4, y - 10, 104, 15, (150, 100, 64), (98, 62, 44))
    for k, c in enumerate(((230, 70, 60), (250, 180, 60), (120, 190, 80), (230, 70, 60), (180, 110, 210), (250, 180, 60))):
        s.oval(x + 8 + k * 16, y - 12, 6, 5, c)

    # fountain with running water
    s.cylinder(430, 476, 100, 22, dim(stone, 1.05), 0.5, (13, 8, 0.12))
    s.oval(480, 477, 50, 9, dim(stone, 1.15))
    with s.move("shimmer", speed=4, amp=0, fill=1, glow=0.12):
        s.oval(480, 477, 43, 6, (110, 194, 236))
    s.cylinder(472, 436, 16, 42, stone, 0.5)
    s.oval(480, 438, 25, 6, dim(stone, 1.12))
    with s.move("fall", speed=12, fill=0.9):
        for dx in (-22, -12, 9, 19):
            s.rect(480 + dx, 442, 4, 34, (200, 236, 252))
    # glowing waystone circle
    with s.move("shimmer", speed=2.4, amp=0, fill=0.9, glow=0.8):
        ring = np.hypot((XX - 356) / 44, (YY - 500) / 13)
        s.paint(np.abs(ring - 1) < 0.17, (120, 210, 255))
    s.poly([(346, 502), (350, 466), (357, 458), (364, 466), (368, 502)], (140, 150, 176), (82, 88, 116))
    with s.move("flicker", glow=0.9):
        s.poly([(353, 490), (357, 474), (361, 490)], (150, 230, 255))
    s.tree(28, 466, 150, (224, 128, 52))
    for x, h in ((312, 58), (700, 64)):
        s.lump(x, 470, h * 0.5, h * 0.3, (92, 160, 76), 0.2, 0.9, 7)

    def villager(k, x, y, c, hat):
        a = k * math.pi / 2
        for off in (0, math.pi):
            s.stroke([(x, y - 14), (x + 6 * math.sin(a + off), y)], (74, 58, 56), 4)
        s.poly([(x - 7, y - 12), (x + 7, y - 12), (x + 5, y - 30), (x - 5, y - 30)], c, dim(c, 0.65))
        s.oval(x, y - 34, 5, 6, (240, 200, 164))
        s.poly([(x - 8, y - 37), (x + 8, y - 37), (x + 1, y - 50)], hat)
    s.frames(5, [lambda k=k: villager(k, 300, 516, (70, 90, 190), (60, 74, 170)) for k in range(4)], kind="fly", speed=2.4, gap=80)
    s.frames(4, [lambda k=k: villager(k, 640, 520, (170, 60, 60), (120, 84, 50)) for k in range(4)], kind="fly", speed=-1.9, gap=50)
    s.save("1343400", title="Castle town", game="RuneScape", plants=0.96, particles="smoke@298,40")


def default():
    """Mountain lake with a cabin."""
    s = Scene(4)
    s.sky()
    s.mountain(s.line(262, 120, 0.58, 5), (120, 128, 166), (240, 245, 255), 92, 44)
    s.fade((160, 184, 222), 0.3)
    s.mountain(s.line(352, 50, 0.55, 6), (74, 104, 120), size=30)
    s.fade((130, 168, 190), 0.25)
    for x in range(0, W, 22):
        h = s.rng.randrange(28, 58)
        s.poly([(x - 10, 412), (x, 412 - h), (x + 10, 412)], dim((52, 104, 88), s.rng.uniform(0.8, 1.15)), (28, 64, 60))
    with s.move("flow", speed=2, mirror=1):
        s.land(np.full(W, 408.0), (56, 112, 160), (16, 40, 78), 0.1, (60, 5))
        for _ in range(130):
            x, y = s.rng.randrange(W), s.rng.randrange(412, 524)
            s.stroke([(x, y), (x + s.rng.randrange(16, 70), y)], (136, 198, 232), 3)
    with s.move("fly", speed=1.3, gap=20, bob=0.6):  # sailing boat
        s.poly([(326, 450), (398, 450), (384, 466), (342, 466)], (196, 112, 66), (120, 64, 44))
        s.poly([(360, 384), (360, 444), (326, 444)], (250, 244, 228), (206, 198, 196))
        s.poly([(366, 394), (366, 444), (394, 444)], (206, 202, 206), (156, 152, 166))
    shore = np.minimum(s.line(572, 8) - bump(50, 190, 150), s.line(572, 8) - bump(800, 230, 158))
    s.land(shore, (96, 150, 70), (34, 66, 38), 0.42, (12, 7))
    for x, h in ((12, 170), (52, 140), (96, 176), (140, 128), (186, 150), (228, 100), (742, 150), (786, 190), (832, 160), (878, 205), (922, 170), (954, 190)):
        s.pine(x, shore[x] + 14, h, (70, 158, 98))
    # cabin with a porch and jetty
    x, y = 596, 462
    s.poly([(x - 60, y + 18), (x + 20, y + 14), (x - 40, y + 30), (x - 130, y + 34)], (176, 124, 80), (124, 82, 54))
    for px in (-118, -84, -52):
        s.rect(x + px, y + 28, 5, 18, (110, 72, 50))
    s.wall(x + 74, y - 112, 18, 52, (152, 148, 154), 9, 7)
    s.wall(x, y - 52, 112, 58, (170, 106, 64), 40, 8, 0.2)
    s.tiles([(x - 16, y - 48), (x + 22, y - 94), (x + 90, y - 94), (x + 128, y - 48)], (186, 74, 58), 10, 7)
    s.poly([(x + 28, y - 50), (x + 56, y - 82), (x + 84, y - 50)], (186, 120, 74))
    s.window(x + 48, y - 68, 15, 13)
    s.window(x + 12, y - 38, 22, 20)
    s.window(x + 80, y - 38, 20, 20)
    s.rect(x + 46, y - 36, 22, 42, (92, 56, 40))
    s.save("default", title="Quiet lake", plants=0.94, particles="smoke@226,56")


SCENES = {f.__name__: f for f in (
    default, alien_planet, snowy_peaks, farm, deep_sea, red_colony, pastel_ranch, inferno,
    future_city, night_shift, endless_run, voxel_world, old_kingdom,
    themes.cyberpunk, themes.cosmic, themes.cosmos, themes.arch, themes.pop, themes.milkyway)}


def draw(name):
    SCENES[name]()
    return name


if __name__ == "__main__":
    with ProcessPoolExecutor(8) as pool:
        for done in pool.map(draw, sys.argv[1:] or list(SCENES)):
            print("drew", done)
