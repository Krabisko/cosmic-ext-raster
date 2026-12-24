"""ASCII live wallpaper for COSMIC (or any desktop with wlr-layer-shell).

python wallpaper.py                      run as the wallpaper
python wallpaper.py --preview out.png    draw one frame to a file, or a clip to out.mp4 (see --help)
"""
import argparse
import datetime as dt
import subprocess
import threading
import time
from collections import deque

import cairo
import numpy as np

import sources
from animate import COLS, PHASES, PLANTS, Canvas, Screen, World, set_font

TW, TH = 8, 17      # text cell of the clock and panels on a 1920 pixel wide screen
PANEL = 68          # panel width in characters
ICONS = {
    "moon": ("    _..     ", "  .' .`   *", "  :  :     ", "  `. `._,' ", "    `--'  *"),
    "clear": ("   \\ | /   ", "    .-.    ", " --(   )-- ", "    `-'    ", "   / | \\   "),
    "partly": ("  \\ | /    ", "   .-..--. ", " -(  (    )", "   `(______)", "           "),
    "cloud": ("           ", "    .--.   ", " .-(    )-.", "(__________)", "           "),
    "fog": ("           ", " ~ ~ ~ ~ ~ ", "~ ~ ~ ~ ~ ~", " ~ ~ ~ ~ ~ ", "           "),
    "rain": ("    .--.   ", " .-(    )-.", "(__________)", "  / / / /  ", " / / / /   "),
    "snow": ("    .--.   ", " .-(    )-.", "(__________)", "  *  *  *  ", "    *  *   "),
    "storm": ("    .--.   ", " .-(    )-.", "(__________)", "  / /_ / / ", " /  / / /  "),
}
DIGITS = {
    "0": "01110 10001 10001 10001 10001 10001 01110", "1": "00100 01100 00100 00100 00100 00100 01110",
    "2": "01110 10001 00001 00110 01000 10000 11111", "3": "11110 00001 00001 01110 00001 00001 11110",
    "4": "00010 00110 01010 10010 11111 00010 00010", "5": "11111 10000 11110 00001 00001 10001 01110",
    "6": "00110 01000 10000 11110 10001 10001 01110", "7": "11111 00001 00010 00100 01000 01000 01000",
    "8": "01110 10001 10001 01110 10001 10001 01110", "9": "01110 10001 10001 01111 00001 00010 01100",
    ":": "000 010 010 000 010 010 000",
}


def hms(hour):
    return f"{int(hour):02d}:{int(hour % 1 * 60):02d}"


class Overlay:
    """Clock, stats and weather as a see-through picture, redrawn only when its text changes."""

    def __init__(self, screen, bottom, phase, cfg, data, now, season, sun, profile, seconds):
        self.k = screen.width / 1920
        self.pixels = np.zeros((screen.height, screen.width, 4), np.uint8)
        self.light = np.zeros((screen.rows, COLS, 3), np.float32)
        self.areas, self.screen = [], screen
        self.color, self.accent = np.array(PHASES[phase][1]), np.array(PHASES[phase][2])
        self.glow = 0.75 if phase != "day" else 0.4
        surface = cairo.ImageSurface.create_for_data(self.pixels, cairo.FORMAT_ARGB32, screen.width, screen.height)
        self.cr = cairo.Context(surface)
        self.cr.scale(self.k, self.k)
        set_font(self.cr, cfg["font"], TW)
        self.height = screen.height / self.k
        top = bottom / self.k - 9 * TH - 8
        self.stats(24, top, data, profile)
        self.weather(1920 - 24 - PANEL * TW, top, cfg, data.get("weather"), season, sun, now)
        self.clock(now, top if cfg["clock"] == "bottom-right" else None, seconds)
        surface.flush()

    # -- helpers --

    def area(self, x, y, w, h):
        """Register a rectangle to be laid over the scene."""
        x0, y0 = max(int(x * self.k), 0), max(int(y * self.k), 0)
        x1, y1 = min(int((x + w) * self.k), self.screen.width), min(int((y + h) * self.k), self.screen.height)
        self.areas.append((x0, y0, x1 - x0, y1 - y0))

    def text(self, x, y, s, rgb=None, alpha=1.0):
        self.cr.set_source_rgba(*(np.minimum(self.color if rgb is None else rgb, 255) / 255), alpha)
        self.cr.move_to(x, y + TH * 0.76)
        self.cr.show_text(s)

    def panel(self, x, y, title):
        w, h, cr = PANEL * TW, 9 * TH, self.cr
        cr.new_path()
        for cx, cy, a in ((x + w - 10, y + 14, -90), (x + w - 10, y + h - 12, 0), (x + 10, y + h - 12, 90), (x + 10, y + 14, 180)):
            cr.arc(cx, cy, 8, np.radians(a), np.radians(a + 90))
        cr.close_path()
        fill = cairo.LinearGradient(0, y, 0, y + h)
        fill.add_color_stop_rgba(0, 0.05, 0.07, 0.14, 0.84)
        fill.add_color_stop_rgba(1, 0.015, 0.02, 0.05, 0.92)
        cr.set_source(fill)
        cr.fill()
        self.text(x, y, "." + "-" * (PANEL - 2) + ".", self.accent, 0.75)
        for r in range(1, 8):
            self.text(x, y + r * TH, "|", self.accent, 0.55)
            self.text(x + (PANEL - 1) * TW, y + r * TH, "|", self.accent, 0.55)
        self.text(x, y + 8 * TH, "'" + "-" * (PANEL - 2) + "'", self.accent, 0.75)
        cr.set_source_rgb(0.04, 0.055, 0.12)
        cr.rectangle(x + 3 * TW, y, (len(title) + 4) * TW, TH)
        cr.fill()
        self.text(x + 3 * TW, y, "[ ", self.accent, 0.8)
        self.text(x + 5 * TW, y, title)
        self.text(x + (5 + len(title)) * TW, y, " ]", self.accent, 0.8)
        self.area(x - 2, y - 2, w + 4, h + 4)

    # -- contents --

    def stats(self, x, y, data, profile):
        self.panel(x, y, "system")
        m, game, past = data.get("metrics"), data.get("game") or {}, data.get("history") or {}
        for i, name in enumerate(("cpu", "gpu", "ram") if m else ()):
            v, top = m[name], y + (i + 1.3) * TH
            self.text(x + 2 * TW, top, name.upper())
            if v is None:
                self.text(x + 7 * TW, top, "no data", alpha=0.6)
                continue
            n = round(v["load"] / 100 * 20)
            self.text(x + 6 * TW, top, "[" + " " * 20 + "]", alpha=0.6)
            self.text(x + (7 + n) * TW, top, "." * (20 - n), alpha=0.3)
            for k in range(n):  # green to red along the bar
                f = k / 19
                self.text(x + (7 + k) * TW, top, "#", (90 + 165 * min(f * 1.6, 1), 235 - 150 * max(f - 0.45, 0) * 1.8, 140 - 60 * f))
            temp = f"{v['temp']:.0f}°C" if v.get("temp") is not None else ""
            memory = f"{v['used']:.1f}/{v['total']:.0f}G" if "used" in v else ""
            self.text(x + 29 * TW, top, f"{v['load']:3.0f}% {temp:>5} {memory:>8}")
            for k, load in enumerate(list(past.get(name, ()))[-16:]):  # recent use, newest on the right
                level = min(int(load / 100 * 9 + 0.5), 8)
                self.text(x + (50 + k) * TW, top, "_.:-=+*#@"[level], self.accent, 0.35 + 0.65 * (k + 1) / 16)
        top = y + 5 * TH
        if profile:
            tone = {"performance": (255, 150, 110), "power-saver": (130, 230, 150)}.get(profile, self.accent)
            self.text(x + 2 * TW, top, "power profile", alpha=0.6)
            self.text(x + 17 * TW, top, profile, tone)
            if profile == "power-saver":
                self.text(x + 30 * TW, top, "(motion paused)", alpha=0.5)
        if game.get("name"):
            name = game["name"] if len(game["name"]) <= 48 else game["name"][:45] + "..."
            self.text(x + 2 * TW, top + 1.4 * TH, "now playing" if game["running"] else "last played", alpha=0.6)
            self.text(x + 17 * TW, top + 1.4 * TH, name, (255, 215, 130))

    def weather(self, x, y, cfg, w, season, sun, now):
        self.panel(x, y, "weather")
        if not w:
            self.text(x + 2 * TW, y + 1.5 * TH, "loading..." if cfg["city"] else "set your city in")
            if not cfg["city"]:
                self.text(x + 2 * TW, y + 2.7 * TH, "~/.config/cosmic-ext-ascii-wallpaper/config.toml", self.accent)
            self.text(x + 2 * TW, y + 6.4 * TH, season, alpha=0.75)
            return
        icon, text = sources.describe_weather(w["code"])
        tone = {"clear": (255, 220, 120), "storm": (255, 235, 150), "rain": (140, 190, 255)}.get(icon, (205, 222, 245))
        night = not sun[0] <= now.hour + now.minute / 60 <= sun[1]
        for i, line in enumerate(ICONS["moon" if night and icon == "clear" else icon]):
            self.text(x + 3 * TW, y + (1.7 + i) * TH, line, tone)
        age = now.timestamp() - w["at"]
        old = f" (old, {age / 3600:.0f}h)" if age > 3000 else ""
        rows = ((f"{w['temp']:.0f}°C  {text}", None, 1), (f"feels like {w['feels']:.0f}°C, wind {w['wind']:.0f} km/h", None, 0.75),
                (w["place"]["name"][:28] + old, self.accent, 1), (f"sunrise {hms(sun[0])}   sunset {hms(sun[1])}", None, 0.75), (season, None, 0.75))
        for i, (line, rgb, alpha) in enumerate(rows):
            self.text(x + 20 * TW, y + (1.4 + i * 1.18) * TH, line, rgb, alpha)

    def clock(self, now, above, seconds):
        """Big digits with a colour gradient, a shadow, and light spilling onto the scene."""
        sx, sy = (2, 1) if above else (4, 2)
        glyphs = [DIGITS[c].split() for c in now.strftime("%H:%M")]
        width = (sum(len(g[0]) + 1 for g in glyphs) - 1) * sx * TW
        left = 1920 - 24 - (PANEL * TW + width) / 2 if above else (1920 - width) / 2
        top = above - 11.5 * TH if above else self.height * 0.40 - 8 * TH
        blocks, x = [], left
        for g in glyphs:
            blocks += [(x + c * sx * TW, top + r * sy * TH) for r, bits in enumerate(g) for c, bit in enumerate(bits) if bit == "1"]
            x += (len(g[0]) + 1) * sx * TW
        cr, high = self.cr, 7 * sy * TH
        for grow, alpha in ((13, 0.10), (8, 0.16), (4, 0.30)):  # soft dark edge
            for bx, by in blocks:
                cr.rectangle(bx - grow, by - grow + 3, sx * TW + 2 * grow, sy * TH + 2 * grow)
            cr.set_source_rgba(0.01, 0.015, 0.05, alpha)
            cr.fill()
        shade = cairo.LinearGradient(0, top, 0, top + high)
        shade.add_color_stop_rgb(0, 1, 1, 1)
        shade.add_color_stop_rgb(0.45, *(self.color / 255))
        shade.add_color_stop_rgb(1, *(self.accent / 255))
        for dx, dy, source in ((5, 5, None), (0, 0, shade)):
            cr.set_source(source) if source else cr.set_source_rgba(*(self.accent / 255 * 0.35), 0.8)
            for bx, by in blocks:
                for k in range(sy):
                    cr.move_to(bx + dx, by + dy + (k + 0.76) * TH)
                    cr.show_text("#" * sx)
        cell = self.screen.cw / self.k, self.screen.chh / self.k
        offset = (self.screen.rows * self.screen.chh - self.screen.height) / self.k
        for bx, by in blocks:
            r, c = int((by + offset) / cell[1]), int(bx / cell[0])
            self.light[r:r + round(sy * TH / cell[1]), c:c + round(sx * TW / cell[0])] = self.accent * self.glow

        date = now.strftime("%A %d %B %Y")
        n = 31 if above else 60
        y = top + high + 0.5 * TH
        bar, wide = left + (width - (n + 2) * TW) / 2, max(n + 4, len(date) + 4) * TW
        cr.set_source_rgba(0.02, 0.03, 0.08, 0.62)
        cr.rectangle(left + (width - wide) / 2, y - 2, wide, 2 * TH + 8)
        cr.fill()
        if seconds:
            done = round(now.second / 59 * (n - 1))
            self.text(bar, y, "[" + " " * n + "]", self.accent, 0.7)
            self.text(bar + (2 + done) * TW, y, "-" * (n - 1 - done), alpha=0.25)
            self.text(bar + TW, y, "=" * done, self.accent)
            self.text(bar + (1 + done) * TW, y, ">")
        else:
            self.text(bar, y, "-" * (n + 2), self.accent, 0.5)
        self.text(left + (width - len(date) * TW) / 2, y + 1.15 * TH, date)
        self.area(min(left, left + (width - wide) / 2) - 16, top - 14, max(width, wide) + 32, high + 3 * TH + 14)


class Painter:
    """Keeps the picture for one monitor size. Has no GTK in it, so --preview works anywhere."""

    def __init__(self, width, height, logical_height):
        self.size, self.logical_height = (width, height), logical_height
        self.screen = self.world_key = self.overlay_key = self.done = None

    def draw(self, cfg, data, now, t, profile=None, moving=True):
        """Update the pixels for time t; returns False if nothing had to change."""
        weather = data.get("weather")
        hour = now.hour + now.minute / 60
        sun = sources.sun_times(weather)
        phase = sources.day_phase(hour, *sun)
        season = data.get("season") or sources.season(now.month, weather["place"]["lat"] if weather else 1.0)
        appid = (data.get("game") or {}).get("appid") if cfg["scene"] == "auto" else cfg["scene"]

        if not self.screen or self.screen.font != cfg["font"]:
            self.screen, self.world_key = Screen(*self.size, cfg["font"]), None
            self.canvas = Canvas(self.screen.rows)
        # The sun and moon move slowly, so the world is rebuilt every 10 minutes.
        key = (appid, phase, season, now.date(), int(hour * 6), weather and (weather["code"], weather["wind"], weather["temp"]))
        if key != self.world_key:
            self.world = World(self.screen.rows, appid, phase, season, weather, now.date(), hour, *sun)
            self.world_key, self.overlay_key = key, None
        key = (id(data), now.minute, moving and now.second, cfg["clock"], cfg["city"], cfg["bottom_margin"], profile)
        if key != self.overlay_key:
            bottom = self.screen.height * (1 - cfg["bottom_margin"] / self.logical_height)
            self.overlay = Overlay(self.screen, bottom, phase, cfg, data, now, season, sun, profile, moving)
            self.overlay_key, self.overlay_data = key, data
        elif self.done == t:
            return False
        self.done = t
        self.world.frame(self.canvas, t)
        self.screen.paint(self.canvas, self.overlay)
        return True


class Worker(threading.Thread):
    """Collects data off the UI thread and calls `publish(cfg, data)`."""

    def __init__(self, publish, raise_windows=lambda: None, profile=lambda: None):
        super().__init__(daemon=True)
        self.publish = publish
        self.raise_windows = raise_windows
        self.profile = profile
        self.history = {name: deque(maxlen=16) for name in ("cpu", "gpu", "ram")}

    def run(self):
        state = sources.load_state()
        games, games_at, next_weather = {}, -1e9, 0
        background = sources.pids_named("cosmic-bg")
        while True:
            try:
                cfg, tick = sources.load_config(), time.monotonic()
                found = sources.pids_named("cosmic-bg")
                if found != background:  # (re)started after us, so it now covers the wallpaper
                    background = found
                    self.raise_windows()
                if tick - games_at > 60:
                    games, games_at = sources.installed_games(), tick
                game, seen = sources.current_game(games, sources.running_appids(), state.get("seen"), time.time())
                changed = (seen or {}).get("appid") != (state.get("seen") or {}).get("appid")
                state["seen"] = seen
                weather = state.get("weather")
                if weather and weather["place"]["query"] != cfg["city"]:
                    weather, next_weather = None, 0
                metrics = sources.metrics()
                for name, values in self.history.items():
                    if metrics[name]:
                        values.append(metrics[name]["load"])
                self.publish(cfg, {"game": game, "metrics": metrics, "weather": weather,
                                   "history": {k: list(v) for k, v in self.history.items()}})
                if cfg["city"] and tick >= next_weather:
                    try:
                        state["weather"] = sources.fetch_weather(cfg["city"], (state.get("weather") or {}).get("place"))
                        state["weather_error"] = None
                        next_weather, changed = tick + 900, True
                    except Exception as e:  # offline or bad city: keep the last reading
                        print(f"weather: {e}", flush=True)
                        error = str(e) if isinstance(e, LookupError) else "weather service not reachable"
                        state["weather_error"], changed = error, True
                        next_weather = tick + 120
                if changed or game["running"]:
                    sources.save_state(state)
                time.sleep(10 if self.profile() == "power-saver" else 5 if game["running"] else 2)
            except Exception as e:
                print(f"worker: {e!r}", flush=True)
                time.sleep(5)


def run():
    import ctypes
    ctypes.CDLL("libgtk4-layer-shell.so.0")  # must load before libwayland-client
    import gi
    gi.require_version("Gdk", "4.0")
    gi.require_version("Graphene", "1.0")
    gi.require_version("Gsk", "4.0")
    gi.require_version("Gtk", "4.0")
    gi.require_version("Gtk4LayerShell", "1.0")
    from gi.repository import Gdk, Gio, GLib, Graphene, Gsk, Gtk, Gtk4LayerShell as Layer

    app = Gtk.Application(application_id="com.krabisko.CosmicExtAsciiWallpaper.Background", flags=Gio.ApplicationFlags.NON_UNIQUE)
    shared = {"cfg": sources.load_config(), "data": {}, "t": 0.0, "profile": None, "last": time.monotonic()}
    windows, painters = [], {}

    class Picture(Gtk.Widget):
        """Shows the latest texture and remembers whether the desktop really drew it."""
        texture, drawn, sent = None, True, 0

        def do_snapshot(self, snapshot):
            self.drawn = True
            if self.texture:
                area = Graphene.Rect().init(0, 0, self.get_width(), self.get_height())
                snapshot.append_scaled_texture(self.texture, Gsk.ScalingFilter.LINEAR, area)

    def add_window(monitor):
        win = Gtk.ApplicationWindow(application=app)
        Layer.init_for_window(win)
        Layer.set_namespace(win, "cosmic-ext-ascii-wallpaper")
        Layer.set_layer(win, Layer.Layer.BACKGROUND)
        Layer.set_monitor(win, monitor)
        Layer.set_exclusive_zone(win, -1)
        Layer.set_keyboard_mode(win, Layer.KeyboardMode.NONE)
        for edge in (Layer.Edge.TOP, Layer.Edge.BOTTOM, Layer.Edge.LEFT, Layer.Edge.RIGHT):
            Layer.set_anchor(win, edge, True)
        picture = Picture()
        win.set_child(picture)
        win.present()
        windows.append((win, picture))

    def rebuild(*_):
        while windows:
            windows.pop()[0].destroy()
        for monitor in Gdk.Display.get_default().get_monitors():
            add_window(monitor)

    def rebuild_soon():
        """Newest window is on top; give cosmic-bg time to place its own first."""
        GLib.timeout_add(2000, lambda: rebuild() or False)

    def monitors_changed(*_):
        rebuild()
        rebuild_soon()

    def frame():
        cfg, data, profile = shared["cfg"], shared["data"], shared["profile"]
        started = time.monotonic()
        fps = sources.frame_rate(cfg, profile, (data.get("game") or {}).get("running"))
        if fps:  # after a pause the picture continues where it stopped
            shared["t"] += min(started - shared["last"], 0.2)
        shared["last"] = started
        by_size = {}
        for win, picture in windows:
            # A covered window is not drawn by the desktop: only look in once a second.
            if picture.get_width() and (picture.drawn or started - picture.sent >= 1):
                scale = win.get_surface().get_scale()
                size = (round(picture.get_width() * scale), round(picture.get_height() * scale), picture.get_height())
                by_size.setdefault(size, []).append(picture)
        for size, pictures in by_size.items():
            painter = painters.setdefault(size, Painter(*size))
            if painter.draw(cfg, data, dt.datetime.now(), shared["t"], profile, bool(fps)):
                screen = painter.screen
                painter.texture = Gdk.MemoryTexture.new(screen.width, screen.height, Gdk.MemoryFormat.B8G8R8X8,
                                                        GLib.Bytes.new(screen.out.tobytes()), screen.width * 4)
            for picture in pictures:
                if picture.texture is not painter.texture:
                    picture.texture, picture.drawn, picture.sent = painter.texture, False, started
                    picture.queue_draw()
        delay = 1 / fps - (time.monotonic() - started) if fps else 1.0
        GLib.timeout_add(max(int(delay * 1000), 5), frame, priority=GLib.PRIORITY_DEFAULT_IDLE)
        return False

    def follow_power_profile():
        """Keep shared["profile"] equal to the profile chosen in the desktop settings."""
        for name in ("org.freedesktop.UPower.PowerProfiles", "net.hadess.PowerProfiles"):
            try:
                proxy = Gio.DBusProxy.new_for_bus_sync(Gio.BusType.SYSTEM, Gio.DBusProxyFlags.NONE, None, name,
                                                       "/" + name.replace(".", "/"), name, None)
            except GLib.Error as e:
                print(f"power profile: {e.message}", flush=True)
                continue

            def update(*_):
                value = proxy.get_cached_property("ActiveProfile")
                shared["profile"] = value.unpack() if value else None
            update()
            if shared["profile"]:
                proxy.connect("g-properties-changed", update)
                return proxy
        return None

    def activate(_app):
        app.hold()
        shared["proxy"] = follow_power_profile()  # keep a reference, or the signal stops
        rebuild()
        Gdk.Display.get_default().get_monitors().connect("items-changed", monitors_changed)
        Worker(lambda cfg, data: GLib.idle_add(lambda: shared.update(cfg=cfg, data=data)),
               lambda: GLib.idle_add(rebuild_soon), lambda: shared["profile"]).start()
        frame()

    app.connect("activate", activate)
    app.run([])


def preview(args):
    cfg = sources.load_config()
    cfg["clock"] = args.clock or cfg["clock"]
    now = dt.datetime.now()
    if args.hour is not None:
        now = now.replace(hour=int(args.hour), minute=int(args.hour % 1 * 60))
    games = sources.installed_games()
    if args.appid:
        cfg["scene"] = "auto"
    game, _ = sources.current_game(games, [], sources.load_state().get("seen"), time.time())
    if args.appid:
        game = {"appid": args.appid, "name": games.get(args.appid, ("Unknown", 0))[0], "running": True}
    data = {"game": game, "metrics": sources.metrics(), "season": args.season,
            "weather": sources.load_state().get("weather")}
    if args.weather is not None:
        midnight = now.replace(hour=0, minute=0, second=0).timestamp()
        data["weather"] = {"place": {"name": "Sampleville", "lat": 50}, "at": now.timestamp(), "code": args.weather,
                           "temp": args.temp, "feels": args.temp - 2, "wind": args.wind,
                           "sunrise": midnight + 7.5 * 3600, "sunset": midnight + 17 * 3600}
    past = np.random.default_rng(1)  # sample history, so the graphs are not empty
    data["history"] = {k: np.clip(v["load"] + past.normal(0, 14, 16).cumsum() * 0.5, 0, 100).tolist()
                       for k, v in data["metrics"].items() if v}
    painter = Painter(1920, 1080, 1137)
    painter.draw(cfg, data, now, args.at, args.profile)
    screen = painter.screen
    video = args.preview.endswith(".mp4")
    out = ["-pix_fmt", "yuv420p", "-crf", str(args.crf)] if video else ["-frames:v", "1"]
    ff = subprocess.Popen(["ffmpeg", "-loglevel", "error", "-y", "-f", "rawvideo", "-pix_fmt", "bgr0",
                           "-s", f"{screen.width}x{screen.height}", "-r", str(args.fps), "-i", "-", *out, args.preview],
                          stdin=subprocess.PIPE)
    for i in range(int(args.seconds * args.fps) if video else 1):
        painter.draw(cfg, data, now + dt.timedelta(seconds=i / args.fps), args.at + i / args.fps, args.profile)
        ff.stdin.write(screen.out.tobytes())
    ff.stdin.close()
    raise SystemExit(ff.wait())


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    p.add_argument("--preview", metavar="FILE", help=".png for one frame, .mp4 for a clip (needs ffmpeg)")
    p.add_argument("--appid", help="show this game's scene")
    p.add_argument("--clock", choices=("center", "bottom-right"))
    p.add_argument("--hour", type=float)
    p.add_argument("--season", choices=tuple(PLANTS))
    p.add_argument("--weather", type=int, metavar="WMO", help="sample weather: 0 clear, 3 overcast, 45 fog, 63 rain, 73 snow, 95 storm")
    p.add_argument("--temp", type=float, default=8)
    p.add_argument("--wind", type=float, default=14)
    p.add_argument("--at", type=float, default=20, help="animation time in seconds")
    p.add_argument("--seconds", type=float, default=6, help="clip length")
    p.add_argument("--fps", type=int, default=30)
    p.add_argument("--crf", type=int, default=21, help="clip quality, lower is better")
    p.add_argument("--profile", default="performance", help="power profile to show")
    a = p.parse_args()
    preview(a) if a.preview else run()
