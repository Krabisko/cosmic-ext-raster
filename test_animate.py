import datetime as dt
import itertools
import tempfile
import unittest
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path
from unittest import mock

import numpy as np

import animate
from animate import COVER, PHASES, SCENES, SCENE_ROWS, Canvas, Screen, World

ROWS = 90

DAY = dt.date(2026, 10, 12)


def world(appid, phase="day", season="summer", code=1, wind=12, temp=8):
    weather = {"code": code, "wind": wind, "temp": temp}
    return World(ROWS, appid, phase, season, weather, DAY, 12, 7, 18)


def picture(w, t):
    c = Canvas(ROWS)
    w.frame(c, t)
    return c


def try_conditions(appid):
    """Draw one scene in every season, time of day and kind of weather."""
    for season, phase, code in itertools.product(COVER, PHASES, (0, 2, 3, 45, 63, 73, 95)):
        w = world(appid, phase, season, code)
        for t in (0, 19.2, 86400 * 30):
            c = picture(w, t)
            assert np.isfinite(c.bg).all() and c.bg.max() <= 256, (appid, season, phase, code, t)
    return appid


class Animation(unittest.TestCase):
    def test_every_scene_in_every_condition(self):
        names = [path.stem for path in SCENES.glob("*.txt")]
        with ProcessPoolExecutor(8) as pool:
            self.assertEqual(list(pool.map(try_conditions, names)), names)

    def test_every_scene_moves(self):
        for path in SCENES.glob("*.txt"):
            with self.subTest(scene=path.stem):
                w = world(path.stem)
                self.assertGreater((picture(w, 1).ch != picture(w, 3).ch).sum(), 50)

    def test_trees_sway_at_the_top_and_stand_at_the_bottom(self):
        w = world("489830", wind=40)
        w.sky, w.layers = False, [x for x in w.layers if x.get("foliage") == "pine"][:1]
        w.head, w.still = {}, Canvas(ROWS)
        frames = [picture(w, t / 2).ch for t in range(20)]
        rows = np.nonzero(frames[0].any(1))[0]
        self.assertTrue(any((f[rows[0]] != frames[0][rows[0]]).any() for f in frames))
        self.assertTrue(all((f[rows[-1]] == frames[0][rows[-1]]).all() for f in frames))

    def test_weather_and_season_change_the_picture(self):
        base = picture(world("413150"), 5)
        for change in ({"code": 63}, {"code": 73}, {"code": 45}, {"season": "winter"}, {"season": "autumn"}):
            with self.subTest(**change):
                self.assertGreater((picture(world("413150", **change), 5).ch != base.ch).sum(), 100)

    def test_plain_art_file(self):
        with tempfile.TemporaryDirectory() as d, mock.patch.object(animate, "SCENES", Path(d)):
            for text in ("/\\\n\\/\n", "title: x\n---\n/\\\n\\/\n", "colors: a=#ff0000\n---\n/\\\n\\/\n---\naa\naa\n"):
                (Path(d) / "1.txt").write_text(text)
                layer = [x for x in animate.load_scene("1")[1] if x["kind"] == "static"][0]
                self.assertEqual((len(layer["ch"]), layer["r0"]), (4, SCENE_ROWS - 2))
            self.assertEqual(tuple(layer["rgb"][0][0]), (255, 0, 0))

    def test_water_mirrors_the_scene(self):
        w = world("default")
        c = picture(w, 3)
        self.assertGreater((c.water > 0).sum(), 500)
        before = c.bg.copy()
        w.reflect(c, 3)
        self.assertTrue((before != c.bg)[c.water > 0].any())
        self.assertTrue((before == c.bg)[c.water == 0].all())

    def test_light_spreads_and_fades(self):
        s, c = Screen(1920, 1080, "monospace"), Canvas(ROWS)
        c.light[43:48, 156:165] = 255
        out = s.paint(c)[..., :3].sum(-1)
        near, close, far = out[45 * 12 + 6, 160 * 6 + 3], out[45 * 12 + 6, 172 * 6], out[100, 100]
        self.assertGreater(near, close)
        self.assertGreater(close, far)
        self.assertEqual(far, 0)


if __name__ == "__main__":
    unittest.main()
