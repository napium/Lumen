//! Corsair Lighting Node CORE (1B1C:0C1A), 6 Lüfter × 8 LEDs (siehe corsair_node_core.py).

use crate::{Device, Fx, HardwareInfo, HardwareLighting, HardwareMode, Rgb};
use anyhow::{anyhow, Result};
use hidapi::{HidApi, HidDevice};
use std::f32::consts::PI;

const VID: u16 = 0x1B1C;
pub const PIDS: &[u16] = &[0x0C1A, 0x0C0B];
const CMD_WRITE_COLORS: u8 = 0x32;
const CMD_TRIGGER: u8 = 0x33;
const CMD_BEGIN: u8 = 0x34;
const CMD_EFFECT_CONFIG: u8 = 0x35;
const CMD_CLEAR: u8 = 0x37;
const CMD_MODE: u8 = 0x38;
const CMD_BRIGHTNESS: u8 = 0x39;
const MAX_PER_PACKET: usize = 50;

pub const LEDS: usize = 48;
// v. unten, v. mitte, v. oben, hinten, oben rechts, oben links
const FAN_X: [f32; 6] = [0.04, 0.04, 0.04, 0.95, 0.65, 0.35];
const FAN_Y: [f32; 6] = [0.10, 0.50, 0.90, 0.50, 1.00, 1.00];
pub const RING: f32 = 0.03;
pub const RING_Y: f32 = 0.08;

pub struct NodeCore {
    dev: HidDevice,
    pid: u16,
    product_name: String,
    software_mode: bool,
    led_count: usize,
    positions: Vec<(f32, f32)>,
}

impl NodeCore {
    pub fn open() -> Result<Self> {
        Self::open_with_leds(LEDS)
    }

    pub fn open_with_leds(led_count: usize) -> Result<Self> {
        let api = HidApi::new()?;
        let info = api
            .device_list()
            .find(|d| d.vendor_id() == VID && PIDS.contains(&d.product_id()))
            .ok_or_else(|| anyhow!("Corsair Lighting Node nicht gefunden"))?;
        let pid = info.product_id();
        let product_name = info
            .product_string()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| if pid == 0x0C0B { "Corsair Lighting Node PRO".into() } else { "Corsair Lighting Node CORE".into() });
        let dev = info.open_device(&api)?;
        let count = led_count.clamp(1, 204);
        Ok(Self {
            dev,
            pid,
            product_name,
            software_mode: false,
            led_count: count,
            positions: Self::build_positions(count),
        })
    }

    fn build_positions(count: usize) -> Vec<(f32, f32)> {
        let per_fan = (count / 6).max(1);
        (0..count)
            .map(|i| {
                let fan = (i / per_fan).min(5);
                let a = 2.0 * PI * (i % per_fan) as f32 / per_fan as f32;
                (FAN_X[fan] + RING * a.cos(), FAN_Y[fan] + RING_Y * a.sin())
            })
            .collect()
    }

    fn send(&self, payload: &[u8]) -> Result<()> {
        let mut pkt = [0u8; 65];
        pkt[1..1 + payload.len()].copy_from_slice(payload);
        self.dev.write(&pkt)?;
        let mut res = [0u8; 64];
        self.dev.read_timeout(&mut res, 500)?;
        Ok(())
    }

    pub fn set_leds(&mut self, colors: &[Rgb]) -> Result<()> {
        if !self.software_mode {
            self.send(&[CMD_CLEAR, 0])?;
            self.send(&[CMD_MODE, 0, 0x02])?;
            self.software_mode = true;
        }
        for ch in 0..3u8 {
            let vals: Vec<u8> = colors.iter().map(|c| [c.0, c.1, c.2][ch as usize]).collect();
            let mut offset = 0;
            while offset < vals.len() {
                let chunk = &vals[offset..(offset + MAX_PER_PACKET).min(vals.len())];
                let mut cmd = vec![CMD_WRITE_COLORS, 0, offset as u8, chunk.len() as u8, ch];
                cmd.extend_from_slice(chunk);
                self.send(&cmd)?;
                offset += chunk.len();
            }
        }
        self.send(&[CMD_TRIGGER, 0xFF])
    }
}

impl Device for NodeCore {
    fn name(&self) -> &'static str {
        "fans"
    }

    fn rate(&self) -> f32 {
        30.0
    }

    fn led_count(&self) -> usize {
        self.led_count
    }

    fn led_positions(&self) -> Vec<(f32, f32)> {
        self.positions.clone()
    }

    fn info(&self) -> HardwareInfo {
        HardwareInfo {
            hw_id: "fans".into(),
            product_name: self.product_name.clone(),
            protocol: "Corsair DIY HID".into(),
            bus_info: format!("USB-HID {:04X}:{:04X}", VID, self.pid),
            led_count: self.led_count,
        }
    }

    fn set_led_count(&mut self, count: usize) -> Result<()> {
        let next = count.clamp(1, 204);
        if next != self.led_count {
            let _ = self.send(&[CMD_CLEAR, 0]);
            self.led_count = next;
            self.positions = Self::build_positions(next);
            self.software_mode = false;
        }
        Ok(())
    }

    fn show_colors(&mut self, colors: &[Rgb]) -> Result<()> {
        let n = self.led_count;
        if colors.len() >= n {
            self.set_leds(&colors[..n])
        } else {
            let mut buf = vec![(0, 0, 0); n];
            buf[..colors.len()].copy_from_slice(colors);
            self.set_leds(&buf)
        }
    }

    fn show(&mut self, fx: Fx, t: f32) -> Result<()> {
        let colors: Vec<Rgb> = self.positions.iter().map(|&(x, y)| fx(t, x, y, "fans")).collect();
        self.set_leds(&colors)
    }

    fn close(&mut self) -> Result<()> {
        let zeros = vec![(0, 0, 0); self.led_count];
        self.set_leds(&zeros)
    }

    fn apply_hardware(&mut self, cfg: &HardwareLighting, _persist: bool) -> Result<()> {
        let br_pct = if cfg.mode == HardwareMode::Off {
            0
        } else {
            ((cfg.brightness as u16 * 100) / 255).min(100) as u8
        };
        // Corsair-Speed: 0 = schnell, 1 = mittel, 2 = langsam
        let hw_speed = match cfg.speed {
            0 => 0x02,
            1 => 0x01,
            _ => 0x00,
        };
        let (mode, random, c) = match cfg.mode {
            HardwareMode::Off => (0x04, 0x00, (0, 0, 0)),
            HardwareMode::Static => (0x04, 0x00, cfg.color),
            HardwareMode::Pulse => (0x02, 0x00, cfg.color),
            HardwareMode::Cycle => (0x00, 0x01, (0, 0, 0)),
        };
        self.send(&[CMD_CLEAR, 0])?;
        self.send(&[CMD_BEGIN, 0])?;
        self.send(&[CMD_MODE, 0, 0x01])?;
        self.send(&[
            CMD_EFFECT_CONFIG,
            0x00,
            0x00,
            self.led_count.min(255) as u8,
            mode,
            hw_speed,
            0x01,
            random,
            0x00,
            c.0, c.1, c.2,
            c.0, c.1, c.2,
            c.0, c.1, c.2,
        ])?;
        self.send(&[CMD_BRIGHTNESS, 0x00, br_pct])?;
        self.send(&[CMD_TRIGGER, 0xFF])?;
        self.software_mode = false;
        Ok(())
    }
}
