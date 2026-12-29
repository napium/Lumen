//! Hintergrund-Sampler für systemreaktive Effekte (siehe metrics.py): CPU, RAM, GPU-Last, Audio-Spektrum, Wassertemperatur.

use crate::Rgb;
use anyhow::{anyhow, Result};
#[cfg(not(any(target_os = "macos", target_os = "linux")))]
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use rustfft::{num_complex::Complex, FftPlanner};
#[cfg(windows)]
use std::io::{BufRead, BufReader};
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use crate::sync::Mutex;
use std::time::Duration;

pub const BANDS: usize = 16;
const FRAMES: usize = 1024;
#[cfg(windows)]
const GPU_CMD: &str = "Get-Counter '\\GPU Engine(*)\\Utilization Percentage' -Continuous | ForEach-Object { ($_.CounterSamples | Measure-Object CookedValue -Sum).Sum }";

pub struct Metrics {
    cpu: AtomicU32,
    ram: AtomicU32,
    gpu: AtomicU32,
    liquid: AtomicU32,
    input_pulse: AtomicU32,
    audio_gain: AtomicU32,
    bands: Mutex<[f32; BANDS]>,
    screen_grid: Mutex<[[Rgb; 8]; 4]>,
    generation: AtomicU32,
    gpu_gen: AtomicU32,
    gpu_running: AtomicBool,
    audio_gen: AtomicU32,
    audio_running: AtomicBool,
    screen_gen: AtomicU32,
    screen_running: AtomicBool,
    gpu_child: Mutex<Option<Child>>,
}

pub static METRICS: Metrics = Metrics {
    cpu: AtomicU32::new(0),
    ram: AtomicU32::new(0),
    gpu: AtomicU32::new(0),
    liquid: AtomicU32::new(0), // 0 = kein Wassertemperatur-Sensor (H150i) vorhanden
    input_pulse: AtomicU32::new(0),
    audio_gain: AtomicU32::new(0x3F80_0000), // 1.0
    bands: Mutex::new([0.0; BANDS]),
    screen_grid: Mutex::new([[(0, 0, 0); 8]; 4]),
    generation: AtomicU32::new(0),
    gpu_gen: AtomicU32::new(0),
    gpu_running: AtomicBool::new(false),
    audio_gen: AtomicU32::new(0),
    audio_running: AtomicBool::new(false),
    screen_gen: AtomicU32::new(0),
    screen_running: AtomicBool::new(false),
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
#[repr(C)]
struct LastInputInfo {
    cb_size: u32,
    dw_time: u32,
}

#[cfg(windows)]
#[repr(C)]
struct BitmapInfoHeader {
    bi_size: u32,
    bi_width: i32,
    bi_height: i32,
    bi_planes: u16,
    bi_bit_count: u16,
    bi_compression: u32,
    bi_size_image: u32,
    bi_x_pels_per_meter: i32,
    bi_y_pels_per_meter: i32,
    bi_clr_used: u32,
    bi_clr_important: u32,
}

#[cfg(windows)]
#[link(name = "user32")]
extern "system" {
    fn GetDC(hwnd: *mut core::ffi::c_void) -> *mut core::ffi::c_void;
    fn ReleaseDC(hwnd: *mut core::ffi::c_void, hdc: *mut core::ffi::c_void) -> i32;
    fn GetSystemMetrics(index: i32) -> i32;
    fn GetLastInputInfo(plii: *mut LastInputInfo) -> i32;
}

#[cfg(windows)]
#[link(name = "gdi32")]
extern "system" {
    fn CreateCompatibleDC(hdc: *mut core::ffi::c_void) -> *mut core::ffi::c_void;
    fn DeleteDC(hdc: *mut core::ffi::c_void) -> i32;
    fn SelectObject(hdc: *mut core::ffi::c_void, h: *mut core::ffi::c_void) -> *mut core::ffi::c_void;
    fn DeleteObject(ho: *mut core::ffi::c_void) -> i32;
    fn SetStretchBltMode(hdc: *mut core::ffi::c_void, mode: i32) -> i32;
    fn StretchBlt(
        hdc_dest: *mut core::ffi::c_void, x_dest: i32, y_dest: i32, w_dest: i32, h_dest: i32,
        hdc_src: *mut core::ffi::c_void, x_src: i32, y_src: i32, w_src: i32, h_src: i32,
        rop: u32,
    ) -> i32;
    fn CreateDIBSection(
        hdc: *mut core::ffi::c_void, pbmi: *const BitmapInfoHeader, usage: u32,
        ppv_bits: *mut *mut u8, h_section: *mut core::ffi::c_void, offset: u32,
    ) -> *mut core::ffi::c_void;
}

#[cfg(windows)]
#[link(name = "kernel32")]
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
    pub fn gpu_running(&self) -> bool {
        self.gpu_running.load(Ordering::Relaxed)
    }
    pub fn liquid(&self) -> f32 {
        get(&self.liquid)
    }
    pub fn set_liquid(&self, v: f32) {
        put(&self.liquid, v)
    }
    pub fn input_pulse(&self) -> f32 {
        get(&self.input_pulse)
    }
    /// Audio-Capture läuft (unter macOS gibt es kein Loopback; dann endet der Loop sofort mit Fehler).
    pub fn audio_available(&self) -> bool {
        self.audio_running.load(Ordering::Relaxed)
    }
    pub fn audio_gain(&self) -> f32 {
        get(&self.audio_gain)
    }
    pub fn set_audio_gain(&self, g: f32) {
        put(&self.audio_gain, g.clamp(0.25, 3.0));
    }
    pub fn screen_sample(&self, x: f32, y: f32) -> Rgb {
        let col = ((x.clamp(0.0, 0.999) * 8.0) as usize).min(7);
        let row = (((1.0 - y.clamp(0.0, 0.999)) * 4.0) as usize).min(3);
        self.screen_grid.lock().map(|g| g[row][col]).unwrap_or((0, 0, 0))
    }
    pub fn is_screen_running(&self) -> bool {
        self.screen_running.load(Ordering::Relaxed)
    }
    pub fn screen_grid_flat(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(8 * 4 * 3);
        if let Ok(g) = self.screen_grid.lock() {
            for row in g.iter() {
                for &(r, gr, b) in row.iter() {
                    out.push(r);
                    out.push(gr);
                    out.push(b);
                }
            }
        }
        out
    }
    pub fn bands(&self) -> [f32; BANDS] {
        *self.bands.lock().unwrap()
    }

    /// Startet nur die Quellen, die der Effekt braucht ("sys", "gpu", "audio", "screen", "input").
    pub fn start(&'static self, need: &[&str]) {
        let g = self.generation.load(Ordering::Relaxed);
        if need.contains(&"sys") {
            std::thread::spawn(move || self.sys_loop(g));
        }
        if need.contains(&"gpu") {
            let gg = self.gpu_gen.fetch_add(1, Ordering::Relaxed) + 1;
            self.gpu_running.store(true, Ordering::Relaxed);
            std::thread::spawn(move || self.gpu_loop(gg));
        }
        if need.contains(&"audio") {
            let ag = self.audio_gen.fetch_add(1, Ordering::Relaxed) + 1;
            self.audio_running.store(true, Ordering::Relaxed);
            std::thread::spawn(move || self.audio_worker(ag));
        }
        if need.contains(&"screen") {
            let sg = self.screen_gen.fetch_add(1, Ordering::Relaxed) + 1;
            self.screen_running.store(true, Ordering::Relaxed);
            std::thread::spawn(move || {
                self.screen_loop(sg);
                if self.screen_gen.load(Ordering::Relaxed) == sg {
                    self.screen_running.store(false, Ordering::Relaxed);
                }
            });
        }
        if need.contains(&"input") {
            std::thread::spawn(move || self.input_loop(g));
        }
    }

    pub fn stop(&self) {
        self.generation.fetch_add(1, Ordering::Relaxed);
        self.gpu_gen.fetch_add(1, Ordering::Relaxed);
        self.gpu_running.store(false, Ordering::Relaxed);
        self.audio_gen.fetch_add(1, Ordering::Relaxed);
        self.audio_running.store(false, Ordering::Relaxed);
        self.screen_gen.fetch_add(1, Ordering::Relaxed);
        self.screen_running.store(false, Ordering::Relaxed);
        if let Some(c) = self.gpu_child.lock().unwrap().take().as_mut() {
            let _ = c.kill();
        }
    }

    /// Stoppt alles außer laufendem `gpu_loop`, `audio_loop` und `screen_loop`.
    pub fn restart_keeping_gpu(&'static self, need: &[&str]) {
        let want_gpu = need.contains(&"gpu");
        let gpu_alive = self.gpu_running.load(Ordering::Relaxed);
        let want_audio = need.contains(&"audio");
        let audio_alive = self.audio_running.load(Ordering::Relaxed);
        let want_screen = need.contains(&"screen");
        let screen_alive = self.screen_running.load(Ordering::Relaxed);

        self.generation.fetch_add(1, Ordering::Relaxed);
        if !want_gpu {
            self.gpu_gen.fetch_add(1, Ordering::Relaxed);
            self.gpu_running.store(false, Ordering::Relaxed);
            if let Some(c) = self.gpu_child.lock().unwrap().take().as_mut() {
                let _ = c.kill();
            }
        }
        if !want_audio {
            self.audio_gen.fetch_add(1, Ordering::Relaxed);
            self.audio_running.store(false, Ordering::Relaxed);
        }
        if !want_screen {
            self.screen_gen.fetch_add(1, Ordering::Relaxed);
            self.screen_running.store(false, Ordering::Relaxed);
        }
        let g = self.generation.load(Ordering::Relaxed);
        if need.contains(&"sys") {
            std::thread::spawn(move || self.sys_loop(g));
        }
        if want_gpu && !gpu_alive {
            let gg = self.gpu_gen.fetch_add(1, Ordering::Relaxed) + 1;
            self.gpu_running.store(true, Ordering::Relaxed);
            std::thread::spawn(move || self.gpu_loop(gg));
        }
        if want_audio && !audio_alive {
            let ag = self.audio_gen.fetch_add(1, Ordering::Relaxed) + 1;
            self.audio_running.store(true, Ordering::Relaxed);
            std::thread::spawn(move || self.audio_worker(ag));
        }
        if want_screen && !screen_alive {
            let sg = self.screen_gen.fetch_add(1, Ordering::Relaxed) + 1;
            self.screen_running.store(true, Ordering::Relaxed);
            std::thread::spawn(move || {
                self.screen_loop(sg);
                if self.screen_gen.load(Ordering::Relaxed) == sg {
                    self.screen_running.store(false, Ordering::Relaxed);
                }
            });
        }
        if need.contains(&"input") {
            std::thread::spawn(move || self.input_loop(g));
        }
    }

    #[cfg(windows)]
    fn sys_loop(&self, g: u32) {
        let times = || unsafe {
            let (mut i, mut k, mut u) = (0u64, 0u64, 0u64);
            GetSystemTimes(&mut i, &mut k, &mut u);
            (i, k + u) // Kernel-Zeit enthält die Idle-Zeit
        };
        let mut s = MemoryStatus { length: std::mem::size_of::<MemoryStatus>() as u32, memory_load: 0, rest: [0; 7] };
        unsafe { GlobalMemoryStatusEx(&mut s) };
        put(&self.ram, s.memory_load as f32 / 100.0);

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

    #[cfg(target_os = "linux")]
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

    #[cfg(all(not(windows), not(target_os = "linux")))]
    fn sys_loop(&self, g: u32) {
        let ncpu = Command::new("sysctl")
            .args(["-n", "hw.ncpu"])
            .output()
            .ok()
            .and_then(|o| String::from_utf8_lossy(&o.stdout).trim().parse::<f32>().ok())
            .unwrap_or(1.0)
            .max(1.0);
        let total_mem = Command::new("sysctl")
            .args(["-n", "hw.memsize"])
            .output()
            .ok()
            .and_then(|o| String::from_utf8_lossy(&o.stdout).trim().parse::<f64>().ok())
            .unwrap_or(0.0);

        while self.generation.load(Ordering::Relaxed) == g {
            if let Ok(o) = Command::new("ps").args(["-A", "-o", "%cpu"]).output() {
                let sum: f32 = String::from_utf8_lossy(&o.stdout)
                    .lines()
                    .skip(1)
                    .filter_map(|l| l.trim().replace(',', ".").parse::<f32>().ok())
                    .sum();
                put(&self.cpu, (sum / (ncpu * 100.0)).clamp(0.0, 1.0));
            }
            if total_mem > 0.0 {
                if let Ok(o) = Command::new("vm_stat").output() {
                    let s = String::from_utf8_lossy(&o.stdout);
                    let mut page_size = 4096.0f64;
                    let mut active = 0.0f64;
                    let mut wired = 0.0f64;
                    let mut compressed = 0.0f64;
                    for line in s.lines() {
                        if let Some(p) = line.split("page size of ").nth(1) {
                            if let Some(n) = p.split_whitespace().next().and_then(|v| v.parse::<f64>().ok()) {
                                page_size = n;
                            }
                        } else if let Some((k, v)) = line.split_once(':') {
                            let val = v.trim().trim_end_matches('.').parse::<f64>().unwrap_or(0.0);
                            if k.contains("Pages active") { active = val; }
                            else if k.contains("Pages wired down") { wired = val; }
                            else if k.contains("Pages occupied by compressor") { compressed = val; }
                        }
                    }
                    let used = (active + wired + compressed) * page_size;
                    put(&self.ram, (used / total_mem).clamp(0.0, 1.0) as f32);
                }
            }
            std::thread::sleep(Duration::from_millis(500));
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
        let Ok(mut child) = child else {
            if self.gpu_gen.load(Ordering::Relaxed) == g {
                self.gpu_running.store(false, Ordering::Relaxed);
            }
            return;
        };
        if self.gpu_gen.load(Ordering::Relaxed) != g {
            let _ = child.kill();
            return;
        }
        let out = child.stdout.take();
        *self.gpu_child.lock().unwrap() = Some(child);
        if let Some(out) = out {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                if self.gpu_gen.load(Ordering::Relaxed) != g {
                    break;
                }
                if let Ok(v) = line.trim().replace(',', ".").parse::<f32>() {
                    put(&self.gpu, (v / 100.0).min(1.0));
                }
            }
        }
        if self.gpu_gen.load(Ordering::Relaxed) == g {
            self.gpu_running.store(false, Ordering::Relaxed);
            if let Some(mut c) = self.gpu_child.lock().unwrap().take() {
                let _ = c.kill();
            }
        }
    }

    #[cfg(not(windows))]
    fn gpu_loop(&self, g: u32) {
        while self.gpu_gen.load(Ordering::Relaxed) == g {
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

    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    fn audio_loop(&self, g: u32) -> Result<()> {
        let host = cpal::default_host();
        let dev = host.default_output_device().ok_or_else(|| anyhow!("kein Ausgabegerät"))?;
        let cfg = dev.default_output_config()?;
        anyhow::ensure!(cfg.sample_format() == cpal::SampleFormat::F32, "Loopback-Format nicht F32");
        let channels = cfg.channels() as usize;
        let rate = cfg.sample_rate().0 as f32;
        let mut an = Analyzer::new(rate);
        let name = dev.name().unwrap_or_default();
        let broken = std::sync::Arc::new(AtomicBool::new(false));
        let broken_cb = broken.clone();

        // Audio-Callback bleibt allokations- & FFT-frei, damit kein Knacken auf USB/Wireless-Headsets entsteht
        let shared = std::sync::Arc::new(Mutex::new(Vec::<f32>::with_capacity(16384)));
        let shared_cb = shared.clone();
        let stream = dev.build_input_stream(
            &cfg.into(),
            move |data: &[f32], _| {
                if let Ok(mut q) = shared_cb.try_lock() {
                    if q.len() < 16384 {
                        for frame in data.chunks(channels) {
                            q.push(frame.iter().sum::<f32>() / channels as f32);
                        }
                    }
                }
            },
            move |e| {
                eprintln!("[-] Audio-Stream: {e}");
                broken_cb.store(true, Ordering::Relaxed);
            },
            None,
        )?;
        stream.play()?;
        // Beendet sich bei Stream-Fehlern und wenn Windows das Ausgabegerät wechselt
        let checked = std::cell::Cell::new(std::time::Instant::now());
        self.audio_pump(&shared, &mut an, || {
            if self.audio_gen.load(Ordering::Relaxed) != g || broken.load(Ordering::Relaxed) {
                return false;
            }
            if checked.get().elapsed() < Duration::from_secs(2) {
                return true;
            }
            checked.set(std::time::Instant::now());
            host.default_output_device().and_then(|d| d.name().ok()).unwrap_or_default() == name
        });
        drop(stream);
        Ok(())
    }

    /// Hält die Aufnahme am Laufen, solange sie gebraucht wird, auch nach einem Gerätewechsel.
    fn audio_worker(&'static self, g: u32) {
        let mut last_error = String::new();
        while self.audio_gen.load(Ordering::Relaxed) == g {
            match self.audio_loop(g) {
                Ok(()) => last_error.clear(),
                Err(e) if e.to_string() != last_error => {
                    last_error = e.to_string();
                    eprintln!("[-] Audio: {last_error}");
                }
                Err(_) => {}
            }
            if self.audio_gen.load(Ordering::Relaxed) == g {
                self.audio_running.store(false, Ordering::Relaxed);
                *self.bands.lock().unwrap() = [0.0; BANDS];
                std::thread::sleep(Duration::from_secs(1));
            }
        }
    }

    /// Linux: Monitor-Quelle des Standard-Ausgabegeräts (PulseAudio/PipeWire) über `parec`.
    #[cfg(target_os = "linux")]
    fn audio_loop(&self, g: u32) -> Result<()> {
        use std::io::Read;
        const RATE: u32 = 48_000;
        let sink = Command::new("pactl")
            .arg("get-default-sink")
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .filter(|s| !s.is_empty())
            .ok_or_else(|| anyhow!("kein Standard-Ausgabegerät (pactl nicht verfügbar?)"))?;
        let mut child = Command::new("parec")
            .args(["-d", &format!("{sink}.monitor"), "--format=float32le", "--channels=1", "--latency-msec=20"])
            .arg(format!("--rate={RATE}"))
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| anyhow!("parec nicht startbar: {e}"))?;
        let mut out = child.stdout.take().ok_or_else(|| anyhow!("parec ohne Ausgabe"))?;
        let shared = std::sync::Arc::new(Mutex::new(Vec::<f32>::with_capacity(16384)));
        let eof = std::sync::Arc::new(AtomicBool::new(false));
        let (shared_rd, eof_rd) = (shared.clone(), eof.clone());
        let reader = std::thread::spawn(move || {
            let mut buf = [0u8; 4096];
            let mut rest = Vec::<u8>::new();
            while let Ok(n) = out.read(&mut buf) {
                if n == 0 {
                    break;
                }
                rest.extend_from_slice(&buf[..n]);
                let whole = rest.len() / 4 * 4;
                if let Ok(mut q) = shared_rd.lock() {
                    if q.len() < 16384 {
                        q.extend(rest[..whole].chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])));
                    }
                }
                rest.drain(..whole);
            }
            eof_rd.store(true, Ordering::Relaxed);
        });
        let mut an = Analyzer::new(RATE as f32);
        self.audio_pump(&shared, &mut an, || self.audio_gen.load(Ordering::Relaxed) == g && !eof.load(Ordering::Relaxed));
        let _ = child.kill();
        let _ = child.wait();
        let _ = reader.join();
        if eof.load(Ordering::Relaxed) {
            return Err(anyhow!("parec beendet (Audio-Server nicht erreichbar?)"));
        }
        Ok(())
    }

    /// Liest gesammelte Samples aus `shared` und aktualisiert die Spektrum-Bänder, solange `keep_going` gilt.
    fn audio_pump(&self, shared: &Mutex<Vec<f32>>, an: &mut Analyzer, keep_going: impl Fn() -> bool) {
        let mut local = Vec::<f32>::with_capacity(16384);
        // Die Aufnahme läuft (wieder)
        self.audio_running.store(true, Ordering::Relaxed);
        while keep_going() {
            std::thread::sleep(Duration::from_millis(16));
            if let Ok(mut q) = shared.lock() {
                std::mem::swap(&mut *q, &mut local);
            }
            if !local.is_empty() {
                let gain = self.audio_gain();
                for &s in &local {
                    an.push(s, gain);
                    if let Some(bands) = an.take() {
                        *self.bands.lock().unwrap() = bands;
                    }
                }
                local.clear();
            }
        }
    }

    /// macOS: Systemton über ScreenCaptureKit (kein Loopback über CoreAudio/cpal verfügbar).
    #[cfg(target_os = "macos")]
    fn audio_loop(&self, g: u32) -> Result<()> {
        let shared = std::sync::Arc::new(Mutex::new(Vec::<f32>::with_capacity(16384)));
        let failure = std::sync::Arc::new(Mutex::new(None::<String>));
        let mut an = Analyzer::new(crate::mac_capture::AUDIO_RATE as f32);
        let alive = || self.audio_gen.load(Ordering::Relaxed) == g;
        std::thread::scope(|sc| {
            let (sh, fl) = (shared.clone(), failure.clone());
            sc.spawn(move || {
                if let Err(e) = crate::mac_capture::run_audio(sh, alive) {
                    *fl.lock().unwrap() = Some(e.to_string());
                }
            });
            self.audio_pump(&shared, &mut an, || alive() && failure.lock().unwrap().is_none());
        });
        let err = failure.lock().unwrap().take();
        match err {
            Some(e) => Err(anyhow!(e)),
            None => Ok(()),
        }
    }

    #[cfg(windows)]
    fn screen_loop(&self, g: u32) {
        let grid = &self.screen_grid;
        if crate::dxgi_capture::run(grid, || self.screen_gen.load(Ordering::Relaxed) == g).is_err() {
            self.screen_loop_gdi(g);
        }
    }

    #[cfg(windows)]
    fn screen_loop_gdi(&self, g: u32) {
        const SRCCOPY: u32 = 0x00CC_0020;
        const COLORONCOLOR: i32 = 3;
        const SW: i32 = 64;
        const SH: i32 = 32;
        unsafe {
            let bmi = BitmapInfoHeader {
                bi_size: std::mem::size_of::<BitmapInfoHeader>() as u32,
                bi_width: SW,
                bi_height: -SH, // top-down
                bi_planes: 1,
                bi_bit_count: 32,
                bi_compression: 0,
                bi_size_image: 0,
                bi_x_pels_per_meter: 0,
                bi_y_pels_per_meter: 0,
                bi_clr_used: 0,
                bi_clr_important: 0,
            };
            let hdc_screen = GetDC(std::ptr::null_mut());
            if hdc_screen.is_null() {
                return;
            }
            let hdc_mem = CreateCompatibleDC(hdc_screen);
            let mut bits: *mut u8 = std::ptr::null_mut();
            let hbm = CreateDIBSection(hdc_mem, &bmi, 0, &mut bits, std::ptr::null_mut(), 0);
            if hdc_mem.is_null() || hbm.is_null() || bits.is_null() {
                if !hbm.is_null() { DeleteObject(hbm); }
                if !hdc_mem.is_null() { DeleteDC(hdc_mem); }
                ReleaseDC(std::ptr::null_mut(), hdc_screen);
                return;
            }
            let old = SelectObject(hdc_mem, hbm);
            SetStretchBltMode(hdc_mem, COLORONCOLOR);
            while self.screen_gen.load(Ordering::Relaxed) == g {
                let sw = GetSystemMetrics(0).max(1);
                let sh = GetSystemMetrics(1).max(1);
                if StretchBlt(hdc_mem, 0, 0, SW, SH, hdc_screen, 0, 0, sw, sh, SRCCOPY) != 0 {
                    let px = std::slice::from_raw_parts(bits, (SW * SH * 4) as usize);
                    let mut grid = [[(0u8, 0u8, 0u8); 8]; 4];
                    for (row, r_arr) in grid.iter_mut().enumerate() {
                        for (col, cell) in r_arr.iter_mut().enumerate() {
                            let (mut r, mut gg, mut b) = (0u32, 0u32, 0u32);
                            for y in 0..8 {
                                for x in 0..8 {
                                    let idx = (((row * 8 + y) * SW as usize) + col * 8 + x) * 4;
                                    r += px[idx + 2] as u32;
                                    gg += px[idx + 1] as u32;
                                    b += px[idx] as u32;
                                }
                            }
                            *cell = ((r / 64) as u8, (gg / 64) as u8, (b / 64) as u8);
                        }
                    }
                    if let Ok(mut sg) = self.screen_grid.lock() {
                        *sg = grid;
                    }
                }
                std::thread::sleep(Duration::from_millis(150));
            }
            SelectObject(hdc_mem, old);
            DeleteObject(hbm);
            DeleteDC(hdc_mem);
            ReleaseDC(std::ptr::null_mut(), hdc_screen);
        }
    }

    #[cfg(target_os = "macos")]
    fn screen_loop(&self, g: u32) {
        crate::mac_capture::run_screen(&METRICS.screen_grid, || self.screen_gen.load(Ordering::Relaxed) == g);
    }

    #[cfg(not(any(windows, target_os = "macos")))]
    fn screen_loop(&self, g: u32) {
        while self.screen_gen.load(Ordering::Relaxed) == g {
            std::thread::sleep(Duration::from_millis(200));
        }
    }

    #[cfg(windows)]
    fn input_loop(&self, g: u32) {
        let mut last_tick = 0u32;
        let mut level = 0.0f32;
        while self.generation.load(Ordering::Relaxed) == g {
            let mut lii = LastInputInfo {
                cb_size: std::mem::size_of::<LastInputInfo>() as u32,
                dw_time: 0,
            };
            let ok = unsafe { GetLastInputInfo(&mut lii) } != 0;
            if ok && lii.dw_time != last_tick {
                if last_tick != 0 {
                    level = 1.0;
                }
                last_tick = lii.dw_time;
            } else {
                level *= 0.84;
            }
            put(&self.input_pulse, level.clamp(0.0, 1.0));
            std::thread::sleep(Duration::from_millis(28));
        }
    }

    #[cfg(not(windows))]
    fn input_loop(&self, g: u32) {
        while self.generation.load(Ordering::Relaxed) == g {
            std::thread::sleep(Duration::from_millis(200));
        }
    }
}

struct Analyzer {
    buf: Vec<f32>,
    scratch: Vec<Complex<f32>>,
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
            scratch: vec![Complex::new(0.0, 0.0); FRAMES],
            window,
            ranges,
            peak: [1e-3; BANDS],
            bands: [0.0; BANDS],
            fft: FftPlanner::new().plan_fft_forward(FRAMES),
            ready: false,
        }
    }

    fn push(&mut self, s: f32, gain: f32) {
        self.buf.push(s);
        if self.buf.len() == FRAMES {
            for (dst, (&sample, &w)) in self.scratch.iter_mut().zip(self.buf.iter().zip(&self.window)) {
                *dst = Complex::new(sample * w, 0.0);
            }
            self.buf.clear();
            self.fft.process(&mut self.scratch);
            for (i, &(a, b)) in self.ranges.iter().enumerate() {
                let raw = if b > a { (1.0 + self.scratch[a..b].iter().map(|c| c.norm()).sum::<f32>() / (b - a) as f32 * 50.0 * gain).ln() } else { 0.0 };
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
