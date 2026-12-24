import datetime as dt
import tempfile
import unittest
from pathlib import Path

import sources as s


def write(path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(data) if isinstance(data, bytes) else path.write_text(data)


class Games(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.dir = Path(tmp.name)

    def test_reads_all_libraries_and_skips_tools(self):
        a, b = self.dir / "a", self.dir / "b"
        write(a / "steamapps/libraryfolders.vdf", f'"0" {{ "path"\t\t"{a}" }} "1" {{ "path"\t\t"{b}" }}')
        acf = '"AppState"\n{{\n\t"appid"\t\t"{}"\n\t"name"\t\t"{}"\n\t"LastPlayed"\t\t"{}"\n}}'
        write(a / "steamapps/appmanifest_1.acf", acf.format(1, "Proton 10.0", 0))
        write(b / "steamapps/appmanifest_275850.acf", acf.format(275850, "No Man's Sky", 50))
        write(b / "steamapps/appmanifest_2.acf", acf.format(2, "Steam Linux Runtime 4.0", 0))
        self.assertEqual(s.installed_games(a), {"275850": ("No Man's Sky", 50)})

    def test_running_appids(self):
        write(self.dir / "10/cmdline", b"/x/reaper\0SteamLaunch\0AppId=275850\0--\0game")
        write(self.dir / "11/cmdline", b"grep\0AppId=999")
        self.assertEqual(s.running_appids(self.dir), ["275850"])

    def test_game_stays_after_quit(self):
        games = {"1": ("One", 100), "2": ("Two", 50)}
        game, seen = s.current_game(games, [], None, 200)
        self.assertEqual((game["appid"], game["running"]), ("1", False))
        game, seen = s.current_game(games, ["2"], seen, 200)
        self.assertEqual((game["appid"], game["running"]), ("2", True))
        game, seen = s.current_game(games, [], seen, 300)
        self.assertEqual((game["appid"], game["running"]), ("2", False))

    def test_no_games(self):
        self.assertIsNone(s.current_game({}, [], None, 1)[0]["appid"])


class Sky(unittest.TestCase):
    def test_season(self):
        self.assertEqual([s.season(m) for m in (12, 1, 3, 6, 9, 11)],
                         ["winter", "winter", "spring", "summer", "autumn", "autumn"])
        self.assertEqual(s.season(12, lat=-33), "summer")

    def test_day_phase(self):
        self.assertEqual([s.day_phase(h, 7, 16) for h in (3, 7.5, 12, 15.5, 22)],
                         ["night", "dawn", "day", "dusk", "night"])

    def test_moon(self):
        self.assertAlmostEqual(s.moon_phase(dt.date(2026, 12, 24)), 0.5, delta=0.05)


class Config(unittest.TestCase):
    def test_bad_config_uses_defaults(self):
        with tempfile.TemporaryDirectory() as d:
            p = Path(d) / "c.toml"
            p.write_text("city = ")
            self.assertEqual(s.load_config(p), s.DEFAULTS)


class Power(unittest.TestCase):
    def test_frame_rate(self):
        cfg = s.DEFAULTS
        self.assertEqual([s.frame_rate(cfg, p, False) for p in ("performance", "balanced", None, "power-saver")], [30, 15, 15, 0])
        self.assertEqual(s.frame_rate(cfg, "performance", True), 0)
        self.assertEqual(s.frame_rate(cfg | {"animate_while_gaming": True}, "performance", True), 30)
        self.assertEqual(s.frame_rate(cfg | {"animate_while_gaming": True}, "power-saver", True), 0)
        self.assertEqual(s.frame_rate(cfg | {"animate": False}, "performance", False), 0)


if __name__ == "__main__":
    unittest.main()
