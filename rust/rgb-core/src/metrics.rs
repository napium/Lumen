//! Hintergrund-Sampler für systemreaktive Effekte (siehe metrics.py): CPU, RAM, GPU-Last, Audio-Spektrum, Wassertemperatur.

use anyhow::{anyhow, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use rustfft::{num_complex::Complex, FftPlanner};
use std::io::{BufRead, BufReader};
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;
use std::time::Duration;

pub const BANDS: usize = 16;
const FRAMES: usize = 1024;
const GPU_CMD: &str = "Get-Counter '\\GPU Engine(*)\\Utilization Percentage' -Continuous | ForEach-Object { ($_.CounterSamples | Measure-Object CookedValue -Sum).Sum }";

pub struct Metrics {
    cpu: AtomicU32,
    ram: AtomicU32,
    gpu: AtomicU32,
    liquid: AtomicU32,
    bands: Mutex<[f32; BANDS]>,
    generation: AtomicU32,
    gpu_child: Mutex<Option<Child>>,
}

pub static METRICS: Metrics = Metrics {
    cpu: AtomicU32::new(0),
    ram: AtomicU32::new(0),
    gpu: AtomicU32::new(0),
    liquid: AtomicU32::new(0x41F0_0000), // 30.0
    bands: Mutex::new([0.0; BANDS]),
    generation: AtomicU32::new(0),
    gpu_child: Mutex::new(None),
};

fn get(a: &AtomicU32) -> f32 {
    f32::from_bits(a.load(Ordering::Relaxed))
}

fn put(a: &AtomicU32, v: f32) {
    a.store(v.to_bits(), Ordering::Relaxed)
}

#[cfg(windows)]
#[repr(C)]
struct MemoryStatus {
    length: u32,
    memory_load: u32,
    rest: [u64; 7],
}

#[cfg(windows)]
extern "system" {
    fn GetSystemTimes(idle: *mut u64, kernel: *mut u64, user: *mut u64) -> i32;
    fn GlobalMemoryStatusEx(s: *mut MemoryStatus) -> i32;
}

impl Metrics {
    pub fn cpu(&self) -> f32 {
        get(&self.cpu)
    }
    pub fn ram(&self) -> f32 {
        get(&self.ram)
    }
    pub fn gpu(&self) -> f32 {
        get(&self.gpu)
    }
    pub fn liquid(&self) -> f32 {
        get(&self.liquid)
    }
    pub fn set_liquid(&self, v: f32) {
        put(&self.liquid, v)
    }
    pub fn bands(&self) -> [f32; BANDS] {
        *self.bands.lock().unwrap()
    }

    /// Startet nur die Quellen, die der Effekt braucht ("sys", "gpu", "audio").
    pub fn start(&'static self, need: &[&str]) {
        let g = self.generation.load(Ordering::Relaxed);
        if need.contains(&"sys") {
            std::thread::spawn(move || self.sys_loop(g));
        }
        if need.contains(&"gpu") {
            std::thread::spawn(move || self.gpu_loop(g));
        }
        if need.contains(&"audio") {
            std::thread::spawn(move || {
                if let Err(e) = self.audio_loop(g) {
                    eprintln!("[-] Audio: {e}");
                }
            });
        }
    }

    pub fn stop(&self) {
        self.generation.fetch_add(1, Ordering::Relaxed);
        if let Some(c) = self.gpu_child.lock().unwrap().as_mut() {
            let _ = c.kill();
        }
    }

    #[cfg(windows)]
    fn sys_loop(&self, g: u32) {
        let times = || unsafe {
            let (mut i, mut k, mut u) = (0u64, 0u64, 0u64);
            GetSystemTimes(&mut i, &mut k, &mut u);
            (i, k + u) // Kernel-Zeit enthält die Idle-Zeit
        };
        let mut prev = times();
        while self.generation.load(Ordering::Relaxed) == g {
            std::thread::sleep(Duration::from_millis(500));
            let cur = times();
            let total = cur.1.saturating_sub(prev.1) as f32;
            let idle = cur.0.saturating_sub(prev.0) as f32;
            if total > 0.0 {
                put(&self.cpu, (1.0 - idle / total).clamp(0.0, 1.0));
            }
            prev = cur;
            let mut s = MemoryStatus { length: std::mem::size_of::<MemoryStatus>() as u32, memory_load: 0, rest: [0; 7] };
            unsafe { GlobalMemoryStatusEx(&mut s) };
            put(&self.ram, s.memory_load as f32 / 100.0);
        }
    }

    #[cfg(not(windows))]
    fn sys_loop(&self, g: u32) {
        let read_cpu = || -> Option<(u64, u64)> {
            let s = std::fs::read_to_string("/proc/stat").ok()?;
            let line = s.lines().next()?;
            let nums: Vec<u64> = line.split_whitespace().skip(1).filter_map(|v| v.parse().ok()).collect();
            let total: u64 = nums.iter().sum();
            let idle = nums.get(3).copied().unwrap_or(0) + nums.get(4).copied().unwrap_or(0);
            Some((idle, total))
        };
        let mut prev = read_cpu();
        while self.generation.load(Ordering::Relaxed) == g {
            std::thread::sleep(Duration::from_millis(500));
            if let (Some(p), Some(cur)) = (prev, read_cpu()) {
                let total = cur.1.saturating_sub(p.1) as f32;
                let idle = cur.0.saturating_sub(p.0) as f32;
                if total > 0.0 {
                    put(&self.cpu, (1.0 - idle / total).clamp(0.0, 1.0));
                }
                prev = Some(cur);
            }
            if let Ok(mem) = std::fs::read_to_string("/proc/meminfo") {
                let mut total = 0f32;
                let mut avail = 0f32;
                for l in mem.lines() {
                    if let Some(rest) = l.strip_prefix("MemTotal:") {
                        total = rest.split_whitespace().next().and_then(|v| v.parse().ok()).unwrap_or(0.0);
                    } else if let Some(rest) = l.strip_prefix("MemAvailable:") {
                        avail = rest.split_whitespace().next().and_then(|v| v.parse().ok()).unwrap_or(0.0);
                    }
                }
                if total > 0.0 {
                    put(&self.ram, ((total - avail) / total).clamp(0.0, 1.0));
                }
            }
        }
    }

    #[cfg(windows)]
    fn gpu_loop(&self, g: u32) {
        let child = Command::new("powershell")
            .args(["-NoProfile", "-Command", GPU_CMD])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .creation_flags(0x0800_0000)
            .spawn();
        let Ok(mut child) = child else { return };
        let out = child.stdout.take();
        *self.gpu_child.lock().unwrap() = Some(child);
        let Some(out) = out else { return };
        for line in BufReader::new(out).lines().map_while(Result::ok) {
            if self.generation.load(Ordering::Relaxed) != g {
                break;
            }
            if let Ok(v) = line.trim().replace(',', ".").parse::<f32>() {
                put(&self.gpu, (v / 100.0).min(1.0));
            }
        }
    }

    #[cfg(not(windows))]
    fn gpu_loop(&self, g: u32) {
        while self.generation.load(Ordering::Relaxed) == g {
            if let Ok(entries) = std::fs::read_dir("/sys/class/drm") {
                for e in entries.flatten() {
                    let p = e.path().join("device/gpu_busy_percent");
                    if let Ok(txt) = std::fs::read_to_string(p) {
                        if let Ok(v) = txt.trim().parse::<f32>() {
                            put(&self.gpu, (v / 100.0).clamp(0.0, 1.0));
                            break;
                        }
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    }

    fn audio_loop(&self, g: u32) -> Result<()> {
        let host = cpal::default_host();
        let dev = host.default_output_device().ok_or_else(|| anyhow!("kein Ausgabegerät"))?;
        let cfg = dev.default_output_config()?;
        anyhow::ensure!(cfg.sample_format() == cpal::SampleFormat::F32, "Loopback-Format nicht F32");
        let channels = cfg.channels() as usize;
        let rate = cfg.sample_rate().0 as f32;
        let mut an = Analyzer::new(rate);
        let me: &'static Metrics = &METRICS;
        // Auf Windows liefert ein Eingabestream auf einem Ausgabegerät den Loopback.
        let stream = dev.build_input_stream(
            &cfg.into(),
            move |data: &[f32], _| {
                for frame in data.chunks(channels) {
                    an.push(frame.iter().sum::<f32>() / channels as f32);
                    if let Some(bands) = an.take() {
                        *me.bands.lock().unwrap() = bands;
                    }
                }
            },
            |e| eprintln!("[-] Audio-Stream: {e}"),
            None,
        )?;
        stream.play()?;
        while self.generation.load(Ordering::Relaxed) == g {
            std::thread::sleep(Duration::from_millis(100));
        }
        Ok(())
    }
}

struct Analyzer {
    buf: Vec<f32>,
    window: Vec<f32>,
    ranges: Vec<(usize, usize)>,
    peak: [f32; BANDS],
    bands: [f32; BANDS],
    fft: std::sync::Arc<dyn rustfft::Fft<f32>>,
    ready: bool,
}

impl Analyzer {
    fn new(rate: f32) -> Self {
        let edges: Vec<f32> = (0..=BANDS).map(|i| 40.0 * (16000.0f32 / 40.0).powf(i as f32 / BANDS as f32)).collect();
        let hz = |k: usize| k as f32 * rate / FRAMES as f32;
        let ranges = (0..BANDS)
            .map(|i| {
                let ks: Vec<usize> = (0..=FRAMES / 2).filter(|&k| hz(k) >= edges[i] && hz(k) < edges[i + 1]).collect();
                (ks.first().copied().unwrap_or(0), ks.last().map_or(0, |l| l + 1))
            })
            .collect();
        let window = (0..FRAMES).map(|n| 0.5 - 0.5 * (2.0 * std::f32::consts::PI * n as f32 / (FRAMES - 1) as f32).cos()).collect();
        Self {
            buf: Vec::with_capacity(FRAMES * 2),
            window,
            ranges,
            peak: [1e-3; BANDS],
            bands: [0.0; BANDS],
            fft: FftPlanner::new().plan_fft_forward(FRAMES),
            ready: false,
        }
    }

    fn push(&mut self, s: f32) {
        self.buf.push(s);
        if self.buf.len() == FRAMES {
            let mut data: Vec<Complex<f32>> = self.buf.iter().zip(&self.window).map(|(s, w)| Complex::new(s * w, 0.0)).collect();
            self.buf.clear();
            self.fft.process(&mut data);
            for (i, &(a, b)) in self.ranges.iter().enumerate() {
                let raw = if b > a { (1.0 + data[a..b].iter().map(|c| c.norm()).sum::<f32>() / (b - a) as f32 * 50.0).ln() } else { 0.0 };
                self.peak[i] = (self.peak[i] * 0.995).max(raw.max(0.3));
                let new = (raw / self.peak[i]).clamp(0.0, 1.0).powi(3);
                let old = self.bands[i];
                // schneller Anstieg, langsamer Abfall
                self.bands[i] = if new > old { new } else { old * 0.85 + new * 0.15 };
            }
            self.ready = true;
        }
    }

    fn take(&mut self) -> Option<[f32; BANDS]> {
        std::mem::take(&mut self.ready).then_some(self.bands)
    }
}
