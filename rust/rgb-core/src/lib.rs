//! Gemeinsame Typen: Farbe, Effekt-Signatur und das `Device`-Trait aller Geräte.

use anyhow::Result;
use serde::Serialize;

pub mod board;
pub mod config;
pub mod discovery;
pub mod player;
pub mod dualsense;
pub mod effects;
pub mod metrics;
pub mod sync;
#[cfg(windows)]
mod bus;
#[cfg(windows)]
mod dxgi_capture;
#[cfg(windows)]
mod gpu_load;
#[cfg(target_os = "macos")]
mod mac_capture;
pub mod gpu;
pub mod ram;
pub mod superio;

/// Eingebettete PawnIO-Module, damit die installierte Exe ohne `pawnio\`-Ordner funktioniert.
#[cfg(windows)]
pub(crate) fn pawnio_embedded(name: &str) -> Option<&'static [u8]> {
    match name {
        "SmbusPIIX4.bin" => Some(include_bytes!("../../../pawnio/SmbusPIIX4.bin")),
        "SmbusI801.bin" => Some(include_bytes!("../../../pawnio/SmbusI801.bin")),
        "LpcIO.bin" => Some(include_bytes!("../../../pawnio/LpcIO.bin")),
        _ => None,
    }
}
pub mod h150i;
pub mod logitech;
pub mod nodecore;
pub mod tetris;
pub mod vialrgb;

pub type Rgb = (u8, u8, u8);

#[derive(Clone, Debug, Serialize)]
pub struct HardwareInfo {
    pub hw_id: String,
    pub product_name: String,
    pub protocol: String,
    pub bus_info: String,
    pub led_count: usize,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct AioTelemetry {
    pub liquid_temp_c: f32,
    pub pump_rpm: u16,
    pub pump_duty: u8,
    pub fan_rpms: Vec<u16>,
    pub fan_duties: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AioPumpMode {
    Quiet,
    Balanced,
    Extreme,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AioFanMode {
    Fixed(u8),
    Curve(Vec<(u8, u8)>),
}

#[derive(Clone, Debug)]
pub struct AioCoolingProfile {
    pub pump_mode: AioPumpMode,
    pub fans: [AioFanMode; 3],
}

/// Modi für eigenständige Hardware-Beleuchtung ohne laufendes Programm.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HardwareMode {
    Off,
    Static,
    Pulse,
    Cycle,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HardwareLighting {
    pub mode: HardwareMode,
    pub color: Rgb,
    /// 0 = langsam, 1 = mittel, 2 = schnell
    pub speed: u8,
    pub brightness: u8,
}

/// Räumliche X-Position des Controllers (reagiert wie die Front).
pub const X_PAD: f32 = 0.10;

/// Effekt: Farbe für Zeit `t` (s), Position `x` (0 = Front/links .. 1 = hinten/rechts),
/// `y` (0 = unten .. 1 = oben) und Gerätename.
pub type Fx<'a> = &'a (dyn Fn(f32, f32, f32, &str) -> Rgb + Sync);

pub trait Device: Send {
    fn name(&self) -> &'static str;
    /// Gewünschte Aktualisierungsrate in Hz.
    fn rate(&self) -> f32;
    /// Anzahl steuerbarer LEDs / Zonen dieses Geräts.
    fn led_count(&self) -> usize;
    /// Normierte (x, y)-Position jeder LED im Bereich 0..1 für Effekte und 2D-Vorschau.
    fn led_positions(&self) -> Vec<(f32, f32)>;
    /// Sendet einen vorberechneten RGB-Buffer (Länge == led_count()) an die Hardware.
    fn show_colors(&mut self, colors: &[Rgb]) -> Result<()>;
    fn show(&mut self, fx: Fx, t: f32) -> Result<()>;
    /// Schaltet das Gerät aus bzw. gibt es frei.
    fn close(&mut self) -> Result<()>;
    /// Metadaten des erkannten physischen Controllers.
    fn info(&self) -> HardwareInfo {
        HardwareInfo {
            hw_id: self.name().to_string(),
            product_name: self.name().to_string(),
            protocol: String::new(),
            bus_info: String::new(),
            led_count: self.led_count(),
        }
    }
    /// Optionales dynamisches Anpassen der LED-Anzahl zur Laufzeit (z. B. Node CORE).
    fn set_led_count(&mut self, _count: usize) -> Result<()> {
        Ok(())
    }
    /// Optionale Reihenfolge der Module von links nach rechts (Indizes der erkannten Module, z. B. RAM).
    fn set_order(&mut self, _order: &[usize]) {}
    /// Liest optionale Kühlungs-Telemetrie (Pumpen-/Lüfter-RPM & Duty).
    fn cooling_status(&mut self) -> Result<Option<AioTelemetry>> {
        Ok(None)
    }
    /// Übernimmt Lüfterkurven und Pumpenmodus auf unterstützten AIO-Geräten.
    fn apply_cooling(&mut self, _cfg: &AioCoolingProfile) -> Result<()> {
        anyhow::bail!("Kühlungssteuerung wird von '{}' nicht unterstützt", self.name())
    }
    /// Aktiviert eine eigenständige Hardware-Beleuchtung (für Betrieb ohne laufendes Programm).
    /// Mit `persist = true` wird – soweit unterstützt – zusätzlich in den Controller-Flash gespeichert.
    fn apply_hardware(&mut self, cfg: &HardwareLighting, persist: bool) -> Result<()> {
        let _ = persist;
        match cfg.mode {
            HardwareMode::Off => self.close(),
            _ => {
                let c = scale(cfg.color, cfg.brightness);
                self.show_colors(&vec![c; self.led_count()])
            }
        }
    }
}

pub fn parse_color(s: &str) -> Result<Rgb> {
    let s = s.trim_start_matches('#');
    anyhow::ensure!(s.len() == 6, "Farbe muss RRGGBB sein");
    let p = |i: usize| u8::from_str_radix(&s[i..i + 2], 16);
    Ok((p(0)?, p(2)?, p(4)?))
}

pub fn scale(c: Rgb, brightness: u8) -> Rgb {
    let f = |v: u8| (v as u16 * brightness as u16 / 255) as u8;
    (f(c.0), f(c.1), f(c.2))
}

/// Treibt jedes Gerät in einem eigenen Thread mit seiner Rate, bis `stop` gesetzt wird.
pub fn run_loop(devices: &mut [Box<dyn Device>], fx: Fx, stop: &std::sync::atomic::AtomicBool) {
    use std::sync::atomic::Ordering;
    use std::time::{Duration, Instant};
    let t0 = Instant::now();
    std::thread::scope(|s| {
        for d in devices.iter_mut() {
            s.spawn(move || {
                let period = Duration::from_secs_f32(1.0 / d.rate());
                while !stop.load(Ordering::Relaxed) {
                    let start = Instant::now();
                    if let Err(e) = d.show(fx, t0.elapsed().as_secs_f32()) {
                        eprintln!("[-] {}: {e}", d.name());
                        std::thread::sleep(Duration::from_secs(1));
                    }
                    std::thread::sleep(period.saturating_sub(start.elapsed()));
                }
            });
        }
    });
}

/// Öffnet alle verfügbaren Geräte; `only` ist eine optionale Namensliste.
pub fn open_devices(only: Option<&[String]>) -> Vec<Box<dyn Device>> {
    let wanted = |n: &str| only.map_or(true, |o| o.iter().any(|x| x == n));
    let mut devices: Vec<Box<dyn Device>> = Vec::new();
    if wanted("fans") {
        match nodecore::NodeCore::open() {
            Ok(d) => devices.push(Box::new(d)),
            Err(e) => eprintln!("[-] fans: {e}"),
        }
    }
    if wanted("aio") {
        match h150i::H150i::open() {
            Ok(d) => devices.push(Box::new(d)),
            Err(e) => eprintln!("[-] aio: {e}"),
        }
    }
    if wanted("board") {
        match board::Board::open() {
            Ok(d) => devices.push(Box::new(d)),
            Err(e) => eprintln!("[-] board: {e}"),
        }
    }
    if wanted("ram") {
        match ram::Ram::open() {
            Ok(d) => devices.push(Box::new(d)),
            Err(e) => eprintln!("[-] ram: {e}"),
        }
    }
    if wanted("gpu") {
        match gpu::Gpu::open() {
            Ok(d) => devices.push(Box::new(d)),
            Err(e) => eprintln!("[-] gpu: {e}"),
        }
    }
    if wanted("pad") {
        match dualsense::DualSense::open() {
            Ok(d) => devices.push(Box::new(d)),
            Err(e) => eprintln!("[-] pad: {e}"),
        }
    }
    if wanted("mouse") {
        match logitech::LogiMouse::open() {
            Ok(d) => devices.push(Box::new(d)),
            Err(e) => eprintln!("[-] mouse: {e}"),
        }
    }
    if wanted("macropad") {
        match vialrgb::VialRgb::open_any() {
            Ok(d) => devices.push(Box::new(d)),
            Err(e) => eprintln!("[-] macropad: {e}"),
        }
    }
    devices
}
