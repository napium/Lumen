//! Logitech-Lightspeed-Mäuse (z. B. G305) über HID++ 2.0, Feature 0x8070 (Color LED Effects).
//! Spricht den Empfänger direkt an, ohne G HUB oder OpenRGB.

use crate::{scale, Device, Fx, HardwareInfo, HardwareLighting, HardwareMode, Rgb, X_PAD};
use anyhow::{anyhow, bail, Result};
use hidapi::{HidApi, HidDevice};
use std::time::{Duration, Instant};

const VID: u16 = 0x046D;
const LONG_LEN: usize = 20;
const PAGE_RGB_EFFECTS: u16 = 0x8070;
const PAGE_DEVICE_NAME: u16 = 0x0005;
const FX_MODE_ON: u16 = 0x0001;

pub struct LogiMouse {
    dev: HidDevice,
    idx: u8,
    feat: u8,
    zone: u8,
    fx_on: u8,
    last: Option<(Rgb, Instant)>,
    pub name: String,
    pub bus_info: String,
}

fn request(dev: &HidDevice, idx: u8, feat: u8, cmd: u8, data: &[u8]) -> Result<[u8; 64]> {
    let mut buf = [0u8; LONG_LEN];
    buf[0] = 0x11;
    buf[1] = idx;
    buf[2] = feat;
    buf[3] = cmd;
    buf[4..4 + data.len()].copy_from_slice(data);
    dev.write(&buf)?;

    let deadline = Instant::now() + Duration::from_millis(400);
    while Instant::now() < deadline {
        let mut resp = [0u8; 64];
        let n = dev.read_timeout(&mut resp, 100)?;
        if n < 5 || resp[0] != 0x11 || resp[1] != idx {
            continue;
        }
        if resp[2] == 0x8F || resp[2] == 0xFF {
            bail!("HID++-Fehler {:02X}", resp[6]);
        }
        if resp[2] == feat && resp[3] == cmd {
            return Ok(resp);
        }
    }
    bail!("keine Antwort vom Gerät")
}

fn feature_index(dev: &HidDevice, idx: u8, page: u16) -> Option<u8> {
    let r = request(dev, idx, 0x00, 0x01, &[(page >> 8) as u8, page as u8]).ok()?;
    (r[4] != 0).then_some(r[4])
}

fn device_name(dev: &HidDevice, idx: u8) -> Option<String> {
    let f = feature_index(dev, idx, PAGE_DEVICE_NAME)?;
    let len = request(dev, idx, f, 0x01, &[]).ok()?[4] as usize;
    let mut name = String::new();
    while name.len() < len.min(48) {
        let r = request(dev, idx, f, 0x11, &[name.len() as u8]).ok()?;
        let chunk: Vec<u8> = r[4..20].iter().take_while(|b| **b != 0).copied().collect();
        if chunk.is_empty() {
            break;
        }
        name.push_str(&String::from_utf8_lossy(&chunk));
    }
    let name = name.trim().to_string();
    (!name.is_empty()).then_some(name)
}

impl LogiMouse {
    /// Sucht einen Lightspeed-Empfänger bzw. eine kabelgebundene Logitech-Maus mit Farb-LED.
    pub fn open() -> Result<Self> {
        let api = HidApi::new()?;
        let mut seen = std::collections::BTreeSet::new();
        for info in api.device_list() {
            if info.vendor_id() != VID || info.usage_page() != 0xFF00 || info.usage() != 0x0002 {
                continue;
            }
            if !seen.insert(info.path().to_owned()) {
                continue;
            }
            let Ok(dev) = info.open_device(&api) else {
                continue;
            };
            // Drahtlos: Geräteindex 1..=6 am Empfänger, kabelgebunden: 0xFF
            for idx in [1u8, 2, 3, 4, 5, 6, 0xFF] {
                let Some(feat) = feature_index(&dev, idx, PAGE_RGB_EFFECTS) else {
                    continue;
                };
                match Self::probe_zone(&dev, idx, feat) {
                    Ok((zone, fx_on)) => {
                        let name = device_name(&dev, idx).unwrap_or_else(|| "Logitech-Maus".into());
                        let bus_info = format!("USB-HID {:04X}:{:04X} · HID++ Index {idx}", VID, info.product_id());
                        return Ok(Self { dev, idx, feat, zone, fx_on, last: None, name, bus_info });
                    }
                    Err(_) => continue,
                }
            }
        }
        Err(anyhow!("Keine Logitech-Maus mit RGB-LED gefunden"))
    }

    /// Ermittelt Zone 0 und den Effekt-Index für "statische Farbe".
    fn probe_zone(dev: &HidDevice, idx: u8, feat: u8) -> Result<(u8, u8)> {
        let count = request(dev, idx, feat, 0x00, &[])?[4];
        if count == 0 {
            bail!("keine LED-Zonen");
        }
        let zone = 0u8;
        let info = request(dev, idx, feat, 0x10, &[zone])?;
        let fx_count = info[7];
        for i in 0..fx_count {
            let r = request(dev, idx, feat, 0x20, &[zone, i])?;
            if u16::from_be_bytes([r[6], r[7]]) == FX_MODE_ON {
                return Ok((zone, i));
            }
        }
        bail!("Effekt 'statisch' nicht verfügbar")
    }

    pub fn set_color(&self, rgb: (u8, u8, u8)) -> Result<()> {
        request(&self.dev, self.idx, self.feat, 0x30, &[self.zone, self.fx_on, rgb.0, rgb.1, rgb.2, 0, 0, 0, 0, 0, 0, 0, 0])?;
        Ok(())
    }

    /// Sendet nur bei sichtbarer Änderung (Funk-Verbindung schonen), spätestens alle 5 s erneut.
    fn send_throttled(&mut self, rgb: Rgb) -> Result<()> {
        let due = match self.last {
            None => true,
            Some((c, at)) => {
                let d = (c.0 as i16 - rgb.0 as i16).abs() + (c.1 as i16 - rgb.1 as i16).abs() + (c.2 as i16 - rgb.2 as i16).abs();
                d >= 3 || at.elapsed() >= Duration::from_secs(5)
            }
        };
        if due {
            self.set_color(rgb)?;
            self.last = Some((rgb, Instant::now()));
        }
        Ok(())
    }
}

impl Device for LogiMouse {
    fn name(&self) -> &'static str {
        "mouse"
    }

    fn rate(&self) -> f32 {
        20.0
    }

    fn led_count(&self) -> usize {
        1
    }

    fn led_positions(&self) -> Vec<(f32, f32)> {
        vec![(X_PAD, 0.5)]
    }

    fn info(&self) -> HardwareInfo {
        HardwareInfo {
            hw_id: "mouse".into(),
            product_name: format!("Logitech {}", self.name),
            protocol: "Logitech HID++ 2.0 (Lightspeed)".into(),
            bus_info: self.bus_info.clone(),
            led_count: 1,
        }
    }

    fn show_colors(&mut self, colors: &[Rgb]) -> Result<()> {
        self.send_throttled(colors.first().copied().unwrap_or((0, 0, 0)))
    }

    fn show(&mut self, fx: Fx, t: f32) -> Result<()> {
        self.send_throttled(fx(t, X_PAD, 0.5, "mouse"))
    }

    fn close(&mut self) -> Result<()> {
        self.set_color((0, 0, 0))
    }

    fn apply_hardware(&mut self, cfg: &HardwareLighting, _persist: bool) -> Result<()> {
        match cfg.mode {
            HardwareMode::Off => self.set_color((0, 0, 0)),
            _ => self.set_color(scale(cfg.color, cfg.brightness)),
        }
    }
}
