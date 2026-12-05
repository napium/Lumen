//! Gigabyte IT5702 Mainboard-RGB (048D:5702) per Feature-Report (siehe gigabyte_b550.py).

use crate::{scale, Device, Fx, HardwareInfo, HardwareLighting, HardwareMode, Rgb};
use anyhow::{anyhow, Result};
use hidapi::{HidApi, HidDevice};
use std::time::Duration;

const VID: u16 = 0x048D;
pub const PIDS: &[u16] = &[0x5702, 0x5711, 0x8297, 0x8950];
const REPORT_ID: u8 = 0xCC;
// Feature-Report 0xCC: Report-ID + 63 Datenbytes; Linux (hidraw) lehnt abweichende Längen mit EPIPE ab.
const REPORT_LEN: usize = 64;
const ZONES: [u8; 7] = [0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26];
pub const X_BOARD: f32 = 0.30;

pub struct Board {
    dev: HidDevice,
    pid: u16,
    product_name: String,
}

impl Board {
    pub fn open() -> Result<Self> {
        let api = HidApi::new()?;
        let mut candidates: Vec<_> = api
            .device_list()
            .filter(|d| d.vendor_id() == VID && PIDS.contains(&d.product_id()))
            .collect();
        candidates.sort_by_key(|d| !(d.usage_page() == 0xFF89 && d.usage() == 0xCC));
        let info = candidates
            .into_iter()
            .next()
            .ok_or_else(|| anyhow!("Gigabyte ITE RGB-Controller (048D:5702/5711/8297) nicht gefunden"))?;
        let pid = info.product_id();
        let mut product_name = info
            .product_string()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| format!("Gigabyte ITE RGB ({pid:04X})"));
        let dev = info.open_device(&api)?;
        if let Some(fw) = Self::query_firmware(&dev) {
            product_name = fw;
        }
        Ok(Self { dev, pid, product_name })
    }

    fn query_firmware(dev: &HidDevice) -> Option<String> {
        let mut cmd = [0u8; REPORT_LEN];
        cmd[0] = REPORT_ID;
        cmd[1] = 0x60;
        dev.send_feature_report(&cmd).ok()?;
        std::thread::sleep(Duration::from_millis(10));
        let mut res = [0u8; REPORT_LEN];
        res[0] = REPORT_ID;
        let n = dev.get_feature_report(&mut res).ok()?;
        if n <= 12 {
            return None;
        }
        let raw = &res[12..n];
        let end = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
        let s = String::from_utf8_lossy(&raw[..end]).trim().to_string();
        (!s.is_empty()).then_some(s)
    }

    // Der Controller quittiert Reports gelegentlich mit EPIPE; ein zweiter Versuch genügt meist.
    fn send(&self, pkt: &[u8]) -> Result<()> {
        if self.dev.send_feature_report(pkt).is_err() {
            std::thread::sleep(Duration::from_millis(10));
            self.dev.send_feature_report(pkt)?;
        }
        Ok(())
    }

    fn set_zone(&self, ch: u8, (r, g, b): Rgb) -> Result<()> {
        let mut pkt = [0u8; REPORT_LEN];
        pkt[0] = REPORT_ID;
        pkt[1] = ch;
        pkt[2] = 1 << (ch - 0x20);
        pkt[11] = 0x01; // statisch
        pkt[12] = 0x5A;
        (pkt[14], pkt[15], pkt[16]) = (b, g, r);
        self.send(&pkt)?;
        Ok(())
    }

    fn apply(&self) -> Result<()> {
        let mut pkt = [0u8; REPORT_LEN];
        pkt[0] = REPORT_ID;
        pkt[1] = 0x28;
        pkt[2] = 0xFF;
        self.send(&pkt)?;
        Ok(())
    }

    fn send_cc(&self, cmd: u8, val: u8) -> Result<()> {
        let mut pkt = [0u8; REPORT_LEN];
        pkt[0] = REPORT_ID;
        pkt[1] = cmd;
        pkt[2] = val;
        self.send(&pkt)?;
        Ok(())
    }

    fn set_zone_effect(&self, ch: u8, mode: u8, speed: u8, brightness: u8, (r, g, b): Rgb) -> Result<()> {
        let mut pkt = [0u8; REPORT_LEN];
        pkt[0] = REPORT_ID;
        pkt[1] = ch;
        pkt[2] = 1 << (ch - 0x20);
        pkt[11] = mode;
        pkt[12] = brightness;
        (pkt[14], pkt[15], pkt[16]) = (b, g, r);
        match mode {
            0x02 => {
                // Pulse (Atem-Effekt)
                let p: u16 = match speed {
                    0 => 1400,
                    1 => 900,
                    _ => 500,
                };
                pkt[22..24].copy_from_slice(&p.to_le_bytes());
                pkt[24..26].copy_from_slice(&p.to_le_bytes());
                pkt[26..28].copy_from_slice(&200u16.to_le_bytes());
            }
            0x04 => {
                // Color Cycle
                let p0: u16 = match speed {
                    0 => 1800,
                    1 => 1000,
                    _ => 400,
                };
                let p1: u16 = p0.saturating_sub(200);
                pkt[22..24].copy_from_slice(&p0.to_le_bytes());
                pkt[24..26].copy_from_slice(&p1.to_le_bytes());
                pkt[30] = 7;
            }
            _ => {}
        }
        self.send(&pkt)?;
        Ok(())
    }

    pub fn set_all(&self, c: Rgb) -> Result<()> {
        for z in ZONES {
            self.set_zone(z, c)?;
        }
        self.apply()
    }
}

impl Device for Board {
    fn name(&self) -> &'static str {
        "board"
    }

    fn rate(&self) -> f32 {
        5.0
    }

    fn led_count(&self) -> usize {
        ZONES.len()
    }

    fn led_positions(&self) -> Vec<(f32, f32)> {
        vec![
            (0.24, 0.72), // io (Back I/O Shield links oben)
            (0.32, 0.80), // cpu_led (oben mitte)
            (0.40, 0.30), // pch (Chipset rechts unten)
            (0.28, 0.36), // pcie (Mitte links)
            (0.26, 0.20), // led_c1 (Header unten)
            (0.34, 0.18), // d_led1 (ARGB unten)
            (0.38, 0.78), // d_led2 (ARGB oben)
        ]
    }

    fn show_colors(&mut self, colors: &[Rgb]) -> Result<()> {
        if colors.len() <= 1 {
            return self.set_all(colors.first().copied().unwrap_or((0, 0, 0)));
        }
        for (i, &z) in ZONES.iter().enumerate() {
            let c = colors.get(i).copied().or_else(|| colors.first().copied()).unwrap_or((0, 0, 0));
            self.set_zone(z, c)?;
        }
        self.apply()
    }

    fn show(&mut self, fx: Fx, t: f32) -> Result<()> {
        self.set_all(fx(t, X_BOARD, 0.5, "board"))
    }

    fn close(&mut self) -> Result<()> {
        self.set_all((0, 0, 0))
    }

    fn info(&self) -> HardwareInfo {
        HardwareInfo {
            hw_id: "board".into(),
            product_name: self.product_name.clone(),
            protocol: "Gigabyte RGB Fusion 2 USB-HID".into(),
            bus_info: format!("USB-HID {:04X}:{:04X}", VID, self.pid),
            led_count: 1,
        }
    }

    fn apply_hardware(&mut self, cfg: &HardwareLighting, persist: bool) -> Result<()> {
        match cfg.mode {
            HardwareMode::Off => {
                self.set_all((0, 0, 0))?;
            }
            HardwareMode::Static => {
                self.set_all(scale(cfg.color, cfg.brightness))?;
            }
            HardwareMode::Pulse => {
                let br = ((cfg.brightness as u16 * 100) / 255).clamp(1, 100) as u8;
                for z in ZONES {
                    self.set_zone_effect(z, 0x02, cfg.speed, br, cfg.color)?;
                }
                self.apply()?;
            }
            HardwareMode::Cycle => {
                for z in ZONES {
                    self.set_zone_effect(z, 0x04, cfg.speed, cfg.brightness, (0, 0, 0))?;
                }
                self.apply()?;
            }
        }
        if persist {
            self.send_cc(0x47, 0x01)?;
            std::thread::sleep(Duration::from_millis(20));
            self.send_cc(0x5E, 0x00)?;
            std::thread::sleep(Duration::from_millis(20));
        }
        Ok(())
    }
}
