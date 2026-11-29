//! Sony DualSense (PS5) Lightbar über USB, Output-Report 0x02 (siehe dualsense.py).

use crate::{scale, Device, Fx, HardwareInfo, HardwareLighting, HardwareMode, Rgb, X_PAD};
use anyhow::{anyhow, Result};
use hidapi::{HidApi, HidDevice};

const VID: u16 = 0x054C;
pub const PIDS: &[u16] = &[0x0CE6, 0x0DF2];

pub struct DualSense {
    dev: HidDevice,
    pid: u16,
    product_name: String,
}

impl DualSense {
    pub fn open() -> Result<Self> {
        let api = HidApi::new()?;
        let info = api
            .device_list()
            .find(|d| d.vendor_id() == VID && PIDS.contains(&d.product_id()) && matches!(d.bus_type(), hidapi::BusType::Usb))
            .ok_or_else(|| anyhow!("DualSense nicht gefunden (per USB verbinden)"))?;
        let pid = info.product_id();
        let product_name = info
            .product_string()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| if pid == 0x0DF2 { "Sony DualSense Edge".into() } else { "Sony DualSense".into() });
        let dev = info.open_device(&api)?;
        Ok(Self { dev, pid, product_name })
    }

    pub fn set_color(&self, rgb: (u8, u8, u8)) -> Result<()> {
        let mut buf = [0u8; 63];
        buf[0] = 0x02;
        buf[2] = 0x04 | 0x10; // Lightbar + Spieler-LEDs steuern
        buf[39] = 0x02;
        buf[42] = 0x02; // Standard-Blau-Animation abschalten
        (buf[45], buf[46], buf[47]) = rgb;
        self.dev.write(&buf)?;
        Ok(())
    }
}

impl Device for DualSense {
    fn name(&self) -> &'static str {
        "pad"
    }

    fn rate(&self) -> f32 {
        30.0
    }

    fn led_count(&self) -> usize {
        1
    }

    fn led_positions(&self) -> Vec<(f32, f32)> {
        vec![(X_PAD, 0.5)]
    }

    fn info(&self) -> HardwareInfo {
        HardwareInfo {
            hw_id: "pad".into(),
            product_name: self.product_name.clone(),
            protocol: "Sony DualSense USB-HID".into(),
            bus_info: format!("USB-HID {:04X}:{:04X}", VID, self.pid),
            led_count: 1,
        }
    }

    fn show_colors(&mut self, colors: &[Rgb]) -> Result<()> {
        self.set_color(colors.first().copied().unwrap_or((0, 0, 0)))
    }

    fn show(&mut self, fx: Fx, t: f32) -> Result<()> {
        self.set_color(fx(t, X_PAD, 0.5, "pad"))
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
