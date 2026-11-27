//! Gemeinsame Typen: Farbe, Effekt-Signatur und das `Device`-Trait aller Geräte.

use anyhow::Result;

pub mod dualsense;
pub mod h150i;
pub mod nodecore;

pub type Rgb = (u8, u8, u8);

/// Räumliche X-Position des Controllers (reagiert wie die Front).
pub const X_PAD: f32 = 0.10;

/// Effekt: Farbe für Zeit `t` (s), Position `x` (0 = Front/links .. 1 = hinten/rechts),
/// `y` (0 = unten .. 1 = oben) und Gerätename.
pub type Fx<'a> = &'a (dyn Fn(f32, f32, f32, &str) -> Rgb + Sync);

pub trait Device: Send {
    fn name(&self) -> &'static str;
    /// Gewünschte Aktualisierungsrate in Hz.
    fn rate(&self) -> f32;
    fn show(&mut self, fx: Fx, t: f32) -> Result<()>;
    /// Schaltet das Gerät aus bzw. gibt es frei.
    fn close(&mut self) -> Result<()>;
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
    if wanted("pad") {
        match dualsense::DualSense::open() {
            Ok(d) => devices.push(Box::new(d)),
            Err(e) => eprintln!("[-] pad: {e}"),
        }
    }
    devices
}
