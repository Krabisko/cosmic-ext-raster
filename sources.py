"""Data for the wallpaper: running game, weather, system metrics, time and season."""
import datetime as dt
import json
import re
import subprocess
import time
import tomllib
from pathlib import Path

import psutil
import requests

STEAM = Path.home() / ".local/share/Steam"
CONFIG = Path.home() / ".config/cosmic-ext-ascii-wallpaper/config.toml"
STATE = Path.home() / ".local/state/cosmic-ext-ascii-wallpaper/state.json"
DEFAULTS = {"city": "", "scene": "auto", "clock": "center", "bottom_margin": 80, "font": "JetBrainsMono NFM",
            "animate": True, "animate_while_gaming": False, "fps_performance": 30, "fps_balanced": 15}
NOT_GAMES = re.compile(r"^(Proton\b|Steam Linux Runtime|Steamworks)")


def load_config(path=CONFIG):
    try:
        return DEFAULTS | tomllib.loads(path.read_text())
    except FileNotFoundError:
        return dict(DEFAULTS)
    except (OSError, tomllib.TOMLDecodeError) as e:
        print(f"config ignored: {e}", flush=True)
        return dict(DEFAULTS)


def frame_rate(cfg, profile, playing):
    """Frames per second for a power profile; 0 = picture stands still."""
    if not cfg["animate"] or profile == "power-saver" or (playing and not cfg["animate_while_gaming"]):
        return 0
    return min(max(cfg["fps_performance" if profile == "performance" else "fps_balanced"], 1), 60)


def load_state(path=STATE):
    try:
        return json.loads(path.read_text())
    except (OSError, ValueError):
        return {}


def save_state(state, path=STATE):
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_suffix(".tmp")
    tmp.write_text(json.dumps(state))
    tmp.replace(path)


# --- games ---------------------------------------------------------------

def installed_games(steam=STEAM):
    """{appid: (name, last_played)} from every Steam library, without Proton and runtimes."""
    try:
        text = (steam / "steamapps/libraryfolders.vdf").read_text()
    except OSError:
        return {}
    games = {}
    for lib in re.findall(r'"path"\s+"([^"]+)"', text):
        for manifest in Path(lib).glob("steamapps/appmanifest_*.acf"):
            try:
                fields = dict(re.findall(r'"(appid|name|LastPlayed)"\s+"([^"]*)"',
                                         manifest.read_text(errors="replace")))
            except OSError:
                continue
            name = fields.get("name", "")
            if "appid" in fields and not NOT_GAMES.match(name):
                games[fields["appid"]] = (name, int(fields.get("LastPlayed") or 0))
    return games


def running_appids(proc=Path("/proc")):
    """Steam starts every game through `reaper SteamLaunch AppId=<id> -- ...`."""
    found = []
    for cmdline in proc.glob("[0-9]*/cmdline"):
        try:
            m = re.search(rb"SteamLaunch\0AppId=(\d+)", cmdline.read_bytes())
        except OSError:
            continue
        if m and m[1].decode() not in found:
            found.append(m[1].decode())
    return found


def pids_named(name, proc=Path("/proc")):
    found = set()
    for comm in proc.glob("[0-9]*/comm"):
        try:
            if comm.read_text().strip() == name:
                found.add(comm.parent.name)
        except OSError:
            pass
    return found


def current_game(games, running, seen, now):
    """Return ({appid, name, running}, seen). `seen` is what the state file keeps."""
    for appid in running:
        if appid in games:
            seen = {"appid": appid, "name": games[appid][0], "at": int(now)}
            return {"appid": appid, "name": seen["name"], "running": True}, seen
    last = max(games, key=lambda a: games[a][1], default=None)
    if last and games[last][1] > (seen or {}).get("at", 0):
        seen = {"appid": last, "name": games[last][0], "at": games[last][1]}
    if not seen:
        return {"appid": None, "name": None, "running": False}, None
    return {"appid": seen["appid"], "name": seen["name"], "running": False}, seen


# --- weather -------------------------------------------------------------

def describe_weather(code):
    """WMO weather code -> (icon name, text)."""
    for codes, icon, text in (
        ((0,), "clear", "clear"), ((1,), "clear", "mostly clear"),
        ((2,), "partly", "partly cloudy"), ((3,), "cloud", "overcast"),
        ((45, 48), "fog", "fog"), ((51, 53, 55, 56, 57), "rain", "drizzle"),
        ((61, 63, 65, 66, 67), "rain", "rain"), ((71, 73, 75, 77), "snow", "snow"),
        ((80, 81, 82), "rain", "showers"), ((85, 86), "snow", "snow showers"),
        ((95, 96, 99), "storm", "thunderstorm"),
    ):
        if code in codes:
            return icon, text
    return "cloud", "unknown"


def fetch_weather(city, place=None):
    """Open-Meteo lookup. `place` is an earlier geocoding result, reused for the same city."""
    if not place or place.get("query") != city:
        r = requests.get("https://geocoding-api.open-meteo.com/v1/search",
                         params={"name": city, "count": 1}, timeout=10)
        r.raise_for_status()
        hits = r.json().get("results")
        if not hits:
            raise LookupError(f"city not found: {city}")
        place = {"query": city, "name": hits[0]["name"],
                 "lat": hits[0]["latitude"], "lon": hits[0]["longitude"]}
    r = requests.get("https://api.open-meteo.com/v1/forecast", timeout=10, params={
        "latitude": place["lat"], "longitude": place["lon"],
        "current": "temperature_2m,apparent_temperature,weather_code,wind_speed_10m",
        "daily": "sunrise,sunset", "forecast_days": 1,
        "timezone": "auto", "timeformat": "unixtime"})
    r.raise_for_status()
    d = r.json()
    cur = d["current"]
    return {"place": place, "at": int(time.time()), "code": cur["weather_code"],
            "temp": cur["temperature_2m"], "feels": cur["apparent_temperature"],
            "wind": cur["wind_speed_10m"],
            "sunrise": d["daily"]["sunrise"][0], "sunset": d["daily"]["sunset"][0]}


# --- time and season -----------------------------------------------------

def season(month, lat=1.0):
    names = ("winter", "spring", "summer", "autumn")
    i = month % 12 // 3
    return names[i if lat >= 0 else (i + 2) % 4]


def sun_times(weather=None):
    """Sunrise and sunset as hours of the local day; 6:30 and 19:00 until weather is known."""
    if not weather:
        return 6.5, 19.0
    def hour(ts):
        t = dt.datetime.fromtimestamp(ts)
        return t.hour + t.minute / 60
    return hour(weather["sunrise"]), hour(weather["sunset"])


def day_phase(hour, sunrise, sunset):
    if abs(hour - sunrise) <= 0.75:
        return "dawn"
    if abs(hour - sunset) <= 0.75:
        return "dusk"
    return "day" if sunrise < hour < sunset else "night"


def moon_phase(day):
    """0 = new, 0.5 = full."""
    return ((day - dt.date(2000, 1, 6)).days % 29.530588) / 29.530588


# --- metrics -------------------------------------------------------------

def gpu_metrics():
    try:
        out = subprocess.run(
            ["nvidia-smi", "--query-gpu=utilization.gpu,temperature.gpu,memory.used,memory.total",
             "--format=csv,noheader,nounits"],
            capture_output=True, text=True, timeout=5, check=True).stdout
        load, temp, used, total = (float(x) for x in out.splitlines()[0].split(","))
        return {"load": load, "temp": temp, "used": used / 1024, "total": total / 1024}
    except (OSError, subprocess.SubprocessError, ValueError, IndexError):
        return None


def metrics():
    sensors = psutil.sensors_temperatures()
    core = sensors.get("coretemp") or []
    package = [t.current for t in core if t.label.startswith("Package")]
    ram_temps = [t.current for t in sensors.get("spd5118", [])]
    mem = psutil.virtual_memory()
    return {"cpu": {"load": psutil.cpu_percent(), "temp": package[0] if package else None},
            "gpu": gpu_metrics(),
            "ram": {"load": mem.percent, "used": (mem.total - mem.available) / 2**30,
                    "total": mem.total / 2**30, "temp": max(ram_temps, default=None)}}
