//! Gigabyte IT5702 Mainboard-RGB (048D:5702) per Feature-Report (siehe gigabyte_b550.py).

use crate::{Device, Fx, Rgb};
use anyhow::{anyhow, Result};
use hidapi::{HidApi, HidDevice};

const VID: u16 = 0x048D;
const PID: u16 = 0x5702;
const REPORT_ID: u8 = 0xCC;
const ZONES: [u8; 7] = [0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26];
pub const X_BOARD: f32 = 0.30;

pub struct Board {
    dev: HidDevice,
}

impl Board {
    pub fn open() -> Result<Self> {
        let api = HidApi::new()?;
        let info = api
            .device_list()
            .filter(|d| d.vendor_id() == VID && d.product_id() == PID)
            .find(|d| d.usage_page() == 0xFF89 && d.usage() == 0xCC)
            .or_else(|| api.device_list().find(|d| d.vendor_id() == VID && d.product_id() == PID))
            .ok_or_else(|| anyhow!("Gigabyte IT5702 nicht gefunden"))?;
        let dev = info.open_device(&api)?;
        Ok(Self { dev })
    }

    fn set_zone(&self, ch: u8, (r, g, b): Rgb) -> Result<()> {
        let mut pkt = [0u8; 65];
        pkt[0] = REPORT_ID;
        pkt[1] = ch;
        pkt[2] = 1 << (ch - 0x20);
        pkt[11] = 0x01; // statisch
        pkt[12] = 0x5A;
        (pkt[14], pkt[15], pkt[16]) = (b, g, r);
        self.dev.send_feature_report(&pkt)?;
        Ok(())
    }

    fn apply(&self) -> Result<()> {
        let mut pkt = [0u8; 65];
        pkt[0] = REPORT_ID;
        pkt[1] = 0x28;
        pkt[2] = 0xFF;
        self.dev.send_feature_report(&pkt)?;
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
        8.0
    }

    fn led_count(&self) -> usize {
        1
    }

    fn led_positions(&self) -> Vec<(f32, f32)> {
        vec![(X_BOARD, 0.5)]
    }

    fn show_colors(&mut self, colors: &[Rgb]) -> Result<()> {
        self.set_all(colors.first().copied().unwrap_or((0, 0, 0)))
    }

    fn show(&mut self, fx: Fx, t: f32) -> Result<()> {
        self.set_all(fx(t, X_BOARD, 0.5, "board"))
    }

    fn close(&mut self) -> Result<()> {
        self.set_all((0, 0, 0))
    }
}
