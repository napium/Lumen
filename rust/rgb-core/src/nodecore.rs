//! Corsair Lighting Node CORE (1B1C:0C1A), 6 Lüfter × 8 LEDs (siehe corsair_node_core.py).

use crate::{Device, Fx, Rgb};
use anyhow::{anyhow, Result};
use hidapi::{HidApi, HidDevice};
use std::f32::consts::PI;

const VID: u16 = 0x1B1C;
const PID: u16 = 0x0C1A;
const CMD_WRITE_COLORS: u8 = 0x32;
const CMD_TRIGGER: u8 = 0x33;
const CMD_CLEAR: u8 = 0x37;
const CMD_MODE: u8 = 0x38;
const MAX_PER_PACKET: usize = 50;

pub const LEDS: usize = 48;
// v. unten, v. mitte, v. oben, hinten, oben rechts, oben links
const FAN_X: [f32; 6] = [0.04, 0.04, 0.04, 0.95, 0.65, 0.35];
const FAN_Y: [f32; 6] = [0.10, 0.50, 0.90, 0.50, 1.00, 1.00];
pub const RING: f32 = 0.03;
pub const RING_Y: f32 = 0.08;

pub struct NodeCore {
    dev: HidDevice,
    software_mode: bool,
    positions: Vec<(f32, f32)>,
}

impl NodeCore {
    pub fn open() -> Result<Self> {
        let api = HidApi::new()?;
        let dev = api.open(VID, PID).map_err(|e| anyhow!("Node CORE nicht gefunden: {e}"))?;
        let positions = (0..LEDS)
            .map(|i| {
                let a = 2.0 * PI * (i % 8) as f32 / 8.0;
                (FAN_X[i / 8] + RING * a.cos(), FAN_Y[i / 8] + RING_Y * a.sin())
            })
            .collect();
        Ok(Self { dev, software_mode: false, positions })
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
        LEDS
    }

    fn led_positions(&self) -> Vec<(f32, f32)> {
        self.positions.clone()
    }

    fn show_colors(&mut self, colors: &[Rgb]) -> Result<()> {
        self.set_leds(colors)
    }

    fn show(&mut self, fx: Fx, t: f32) -> Result<()> {
        let colors: Vec<Rgb> = self.positions.iter().map(|&(x, y)| fx(t, x, y, "fans")).collect();
        self.set_leds(&colors)
    }

    fn close(&mut self) -> Result<()> {
        self.set_leds(&[(0, 0, 0); LEDS])
    }
}
