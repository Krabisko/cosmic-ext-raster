//! System load. Only what is switched on is read.

use ascii_wallpaper_common::Switches;
use nvml_wrapper::{Nvml, enum_wrappers::device::{Clock, TemperatureSensor}};
use std::{collections::VecDeque, fs, path::Path, path::PathBuf, time::Instant};

/// How many readings a graph shows.
pub const HISTORY: usize = 16;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Memory {
    /// In GiB.
    pub used: f64,
    pub total: f64,
}

impl Memory {
    pub fn percent(&self) -> f64 {
        if self.total > 0.0 { self.used / self.total * 100.0 } else { 0.0 }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Gpu {
    pub load: f64,
    pub temp: Option<f64>,
    pub memory: Memory,
    pub watts: Option<f64>,
    pub mhz: Option<f64>,
    /// Percent of full speed.
    pub fan: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Metrics {
    pub cpu: f64,
    pub cpu_temp: Option<f64>,
    pub cpu_mhz: Option<f64>,
    /// Average number of waiting programs over a minute.
    pub waiting: Option<f64>,
    pub cores: Vec<f64>,
    pub gpu: Option<Gpu>,
    pub ram: Memory,
    pub ram_temp: Option<f64>,
    pub swap: Memory,
    pub disk: Option<Memory>,
    /// Bytes per second.
    pub disk_read: f64,
    pub disk_write: f64,
    pub net_down: f64,
    pub net_up: f64,
    /// Seconds since the computer started.
    pub uptime: f64,
    /// Recent load, newest last.
    pub cpu_past: Vec<f64>,
    pub gpu_past: Vec<f64>,
    pub ram_past: Vec<f64>,
    pub net_past: Vec<f64>,
}

#[derive(Default)]
pub struct Reader {
    /// Busy and total time per core; the first entry is all of them.
    times: Vec<(f64, f64)>,
    disk: Option<(Instant, f64, f64)>,
    net: Option<(Instant, f64, f64)>,
    nvml: Option<Option<Nvml>>,
    past: [VecDeque<f64>; 4],
}

fn number(path: impl AsRef<Path>) -> Option<f64> {
    fs::read_to_string(path).ok()?.trim().parse().ok()
}

fn entries(dir: &str) -> impl Iterator<Item = PathBuf> {
    fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path())
}

impl Reader {
    pub fn read(&mut self, on: &Switches) -> Metrics {
        let mut m = Metrics { uptime: first_number("/proc/uptime").unwrap_or(0.0), ..Metrics::default() };
        let mut load = self.cpu_load().into_iter();
        m.cpu = load.next().unwrap_or(0.0);
        m.cores = load.collect();
        if on.show_temperatures {
            (m.cpu_temp, m.ram_temp) = temperatures();
        }
        if on.show_cpu_details {
            let speeds = entries("/sys/devices/system/cpu").filter_map(|p| number(p.join("cpufreq/scaling_cur_freq")));
            m.cpu_mhz = speeds.reduce(f64::max).map(|khz| khz / 1000.0);
            m.waiting = first_number("/proc/loadavg");
        }
        if on.show_gpu {
            m.gpu = self.nvidia().or_else(amd);
        }
        (m.ram, m.swap) = memory(&fs::read_to_string("/proc/meminfo").unwrap_or_default());
        if on.show_disk {
            // Only the system disk: asking a network drive that is away can hang for minutes.
            m.disk = rustix::fs::statvfs("/").ok().map(|s| {
                let gib = s.f_frsize as f64 / (1u64 << 30) as f64;
                let used = (s.f_blocks - s.f_bfree) as f64 * gib;
                Memory { used, total: used + s.f_bavail as f64 * gib }
            });
            let now = disk_bytes(&fs::read_to_string("/proc/diskstats").unwrap_or_default(), |name| {
                Path::new("/sys/block").join(name).join("device").exists()
            });
            (m.disk_read, m.disk_write) = per_second(&mut self.disk, now);
        }
        if on.show_network {
            let now = net_bytes(&fs::read_to_string("/proc/net/dev").unwrap_or_default(), |name| {
                Path::new("/sys/class/net").join(name).join("device").exists()
            });
            (m.net_down, m.net_up) = per_second(&mut self.net, now);
        }
        let news = [Some(m.cpu), m.gpu.as_ref().map(|g| g.load), Some(m.ram.percent()), Some(m.net_down + m.net_up)];
        for (past, new) in self.past.iter_mut().zip(news) {
            past.extend(new);
            past.drain(..past.len().saturating_sub(HISTORY));
        }
        [m.cpu_past, m.gpu_past, m.ram_past, m.net_past] = self.past.each_ref().map(|p| p.iter().copied().collect());
        m
    }

    /// Percent since the last call: all cores together, then each one.
    fn cpu_load(&mut self) -> Vec<f64> {
        let now = cpu_times(&fs::read_to_string("/proc/stat").unwrap_or_default());
        let old = std::mem::replace(&mut self.times, now);
        let zero = (0.0, 0.0);
        let one = |(i, new): (usize, &(f64, f64))| {
            let old = old.get(i).unwrap_or(&zero);
            let total = new.1 - old.1;
            if total > 0.0 { ((new.0 - old.0) / total * 100.0).clamp(0.0, 100.0) } else { 0.0 }
        };
        self.times.iter().enumerate().map(one).collect()
    }

    fn nvidia(&mut self) -> Option<Gpu> {
        let nvml = self.nvml.get_or_insert_with(|| Path::new("/proc/driver/nvidia/version").exists().then(Nvml::init).and_then(Result::ok));
        let card = nvml.as_ref()?.device_by_index(0).ok()?;
        let memory = card.memory_info().ok();
        let gib = |bytes: u64| bytes as f64 / (1u64 << 30) as f64;
        Some(Gpu {
            load: card.utilization_rates().ok()?.gpu as f64,
            temp: card.temperature(TemperatureSensor::Gpu).ok().map(f64::from),
            memory: memory.map_or_else(Memory::default, |m| Memory { used: gib(m.used), total: gib(m.total) }),
            watts: card.power_usage().ok().map(|mw| mw as f64 / 1000.0),
            mhz: card.clock_info(Clock::Graphics).ok().map(f64::from),
            fan: card.fan_speed(0).ok().map(f64::from),
        })
    }
}

fn first_number(path: &str) -> Option<f64> {
    fs::read_to_string(path).ok()?.split_whitespace().next()?.parse().ok()
}

/// AMD cards (and others with the same files) through sysfs.
fn amd() -> Option<Gpu> {
    let card = entries("/sys/class/drm").map(|p| p.join("device")).find(|p| p.join("gpu_busy_percent").exists())?;
    let sensors = fs::read_dir(card.join("hwmon")).ok().and_then(|mut d| d.next()?.ok()).map(|e| e.path()).unwrap_or_default();
    let gib = |name: &str| number(card.join(name)).unwrap_or(0.0) / (1u64 << 30) as f64;
    Some(Gpu {
        load: number(card.join("gpu_busy_percent"))?,
        temp: number(sensors.join("temp1_input")).map(|v| v / 1000.0),
        memory: Memory { used: gib("mem_info_vram_used"), total: gib("mem_info_vram_total") },
        watts: number(sensors.join("power1_average")).or_else(|| number(sensors.join("power1_input"))).map(|v| v / 1e6),
        mhz: number(sensors.join("freq1_input")).map(|v| v / 1e6),
        fan: number(sensors.join("pwm1")).map(|v| v / 255.0 * 100.0),
    })
}

/// Processor and memory temperature. Other sensors on a mainboard often report nonsense, so they are left out.
fn temperatures() -> (Option<f64>, Option<f64>) {
    let (mut cpu, mut ram) = (None, None);
    for chip in entries("/sys/class/hwmon") {
        let read = || number(chip.join("temp1_input")).map(|v| v / 1000.0).filter(|v| (1.0..125.0).contains(v));
        match fs::read_to_string(chip.join("name")).unwrap_or_default().trim() {
            "coretemp" | "k10temp" | "zenpower" => cpu = cpu.or_else(read),
            "spd5118" | "jc42" => ram = read().into_iter().chain(ram).reduce(f64::max),
            _ => {}
        }
    }
    (cpu, ram)
}

fn cpu_times(text: &str) -> Vec<(f64, f64)> {
    let line = |l: &str| {
        // user nice system idle iowait irq softirq steal
        let v: Vec<f64> = l.split_whitespace().skip(1).take(8).filter_map(|v| v.parse().ok()).collect();
        let total: f64 = v.iter().sum();
        (total - v.iter().skip(3).take(2).sum::<f64>(), total)
    };
    text.lines().take_while(|l| l.starts_with("cpu")).map(line).collect()
}

fn memory(text: &str) -> (Memory, Memory) {
    let get = |key: &str| {
        let line = text.lines().find_map(|l| l.strip_prefix(key));
        line.and_then(|l| l.split_whitespace().next()?.parse::<f64>().ok()).unwrap_or(0.0) / (1 << 20) as f64
    };
    let (total, swap) = (get("MemTotal:"), get("SwapTotal:"));
    (Memory { used: total - get("MemAvailable:"), total }, Memory { used: swap - get("SwapFree:"), total: swap })
}

/// Bytes read and written by all drives since the start.
fn disk_bytes(text: &str, is_drive: impl Fn(&str) -> bool) -> (f64, f64) {
    let mut sum = (0.0, 0.0);
    for line in text.lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        if words.len() > 9 && is_drive(words[2]) {
            let sectors = |i: usize| words[i].parse::<f64>().unwrap_or(0.0) * 512.0;
            sum = (sum.0 + sectors(5), sum.1 + sectors(9));
        }
    }
    sum
}

/// Bytes received and sent by all network cards since the start.
fn net_bytes(text: &str, is_card: impl Fn(&str) -> bool) -> (f64, f64) {
    let mut sum = (0.0, 0.0);
    for (name, rest) in text.lines().filter_map(|l| l.split_once(':')).filter(|(name, _)| is_card(name.trim())) {
        let v: Vec<f64> = rest.split_whitespace().map(|v| v.parse().unwrap_or(0.0)).collect();
        if v.len() > 8 {
            sum = (sum.0 + v[0], sum.1 + v[8]);
        }
        let _ = name;
    }
    sum
}

fn per_second(old: &mut Option<(Instant, f64, f64)>, (a, b): (f64, f64)) -> (f64, f64) {
    let now = Instant::now();
    let before = old.replace((now, a, b));
    before.map_or((0.0, 0.0), |(at, x, y)| {
        let seconds = (now - at).as_secs_f64().max(0.05);
        (((a - x) / seconds).max(0.0), ((b - y) / seconds).max(0.0))
    })
}

/// 1536000 -> "1.5M"
pub fn short(bytes: f64) -> String {
    let (mut v, mut unit) = (bytes / 1000.0, 'K');
    for next in ['M', 'G', 'T'] {
        if v < 999.5 {
            break;
        }
        (v, unit) = (v / 1000.0, next);
    }
    if v < 9.95 && unit != 'K' { format!("{v:.1}{unit}") } else { format!("{v:.0}{unit}") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_kernel_files() {
        let mut reader = Reader { times: cpu_times("cpu 0 0 0 0 0 0 0 0\ncpu0 0 0 0 0 0 0 0 0\n"), ..Reader::default() };
        assert_eq!(cpu_times("cpu  30 0 20 40 10 0 0 0 5 5\ncpu0 1 0 0 1 0 0 0 0 0 0\nintr 5"), [(50.0, 100.0), (1.0, 2.0)]);
        assert!(reader.cpu_load().iter().all(|v| (0.0..=100.0).contains(v)));
        let (ram, swap) = memory("MemTotal: 4194304 kB\nMemFree: 1 kB\nMemAvailable: 1048576 kB\nSwapTotal: 0 kB\nSwapFree: 0 kB\n");
        assert_eq!((ram.used, ram.percent(), swap.percent()), (3.0, 75.0, 0.0));
        let disks = " 259 0 nvme0n1 9 9 2 9 9 9 4 9 0 0 0\n 259 1 nvme0n1p1 9 9 100 9 9 9 100 9 0 0 0\n";
        assert_eq!(disk_bytes(disks, |n| n == "nvme0n1"), (1024.0, 2048.0));
        let cards = "Inter-| Receive\n face |bytes\n  eno1: 500 1 0 0 0 0 0 0 70 1 0 0 0 0 0 0\n    lo: 9 1 0 0 0 0 0 0 9 1 0 0 0 0 0 0\n";
        assert_eq!(net_bytes(cards, |n| n == "eno1"), (500.0, 70.0));
    }

    #[test]
    fn works_on_this_computer() {
        let mut on = Switches::default();
        Switches::KEYS.iter().for_each(|key| on.set(key, true));
        let mut reader = Reader::default();
        for _ in 0..HISTORY + 3 {
            reader.read(&on);
        }
        let m = reader.read(&on);
        assert!(m.ram.total > 0.1 && m.uptime > 0.0 && !m.cores.is_empty() && m.disk.is_some());
        assert_eq!(m.cpu_past.len(), HISTORY);
    }

    #[test]
    fn short_numbers() {
        assert_eq!([0.0, 900.0, 1_536_000.0, 999_900.0, 25e6, 3.2e9].map(short), ["0K", "1K", "1.5M", "1.0M", "25M", "3.2G"]);
    }
}
