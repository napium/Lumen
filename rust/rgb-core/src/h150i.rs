//! Corsair H150i RGB PRO XT (1B1C:0C22), 16 Pumpen-LEDs, CoolIT-Protokoll (siehe corsair_h150i.py).

use crate::{scale, Device, Fx, HardwareLighting, HardwareMode, Rgb};
use anyhow::{anyhow, Result};
use hidapi::{HidApi, HidDevice};
use std::f32::consts::PI;
use std::time::{Duration, Instant};

const VID: u16 = 0x1B1C;
const PID: u16 = 0x0C22;
const CMD_GET_STATUS: u8 = 0b000;
const CMD_SET_LIGHTING1: u8 = 0b100;

pub const LEDS: usize = 16;
pub const X_AIO: f32 = 0.50;
const RING: f32 = 0.03;
const RING_Y: f32 = 0.08;

pub fn crc8(data: &[u8]) -> u8 {
    let mut crc = 0u8;
    for &b in data {
        crc ^= b;
        for _ in 0..8 {
            crc = if crc & 0x80 != 0 { (crc << 1) ^ 0x07 } else { crc << 1 };
        }
    }
    crc
}

pub struct H150i {
    dev: HidDevice,
    seq: u8,
    positions: Vec<(f32, f32)>,
    last_poll: Option<Instant>,
    /// Zuletzt gelesene Kühlmitteltemperatur in °C.
    pub liquid_temp: Option<f32>,
}

impl H150i {
    pub fn open() -> Result<Self> {
        let api = HidApi::new()?;
        let dev = api.open(VID, PID).map_err(|e| anyhow!("H150i nicht gefunden: {e}"))?;
        let positions = (0..LEDS)
            .map(|i| {
                let a = 2.0 * PI * i as f32 / LEDS as f32;
                (X_AIO + RING * a.cos(), 0.5 + RING_Y * a.sin())
            })
            .collect();
        Ok(Self { dev, seq: 1, positions, last_poll: None, liquid_temp: None })
    }

    fn send(&mut self, feature: Option<u8>, command: u8, data: &[u8]) -> Result<[u8; 64]> {
        let mut buf = [0u8; 65]; // Byte 0 = Report-ID
        buf[1] = 0x3F;
        buf[2] = (self.seq << 3) | (command & 7);
        self.seq = self.seq % 31 + 1;
        let mut start = 3;
        if let Some(f) = feature {
            buf[3] = f;
            start = 4;
        }
        let n = data.len().min(64 - start);
        buf[start..start + n].copy_from_slice(&data[..n]);
        buf[64] = crc8(&buf[2..64]);
        self.dev.write(&buf)?;
        let mut res = [0u8; 64];
        self.dev.read_timeout(&mut res, 1000)?;
        Ok(res)
    }

    pub fn liquid_temp_c(&mut self) -> Result<f32> {
        let res = self.send(Some(0xFF), CMD_GET_STATUS, &[])?;
        Ok(res[8] as f32 + res[7] as f32 / 256.0)
    }

    pub fn set_leds(&mut self, colors: &[Rgb]) -> Result<()> {
        let mut data = Vec::with_capacity(60);
        for &(r, g, b) in colors.iter().take(20) {
            data.extend_from_slice(&[b, g, r]);
        }
        self.send(None, CMD_SET_LIGHTING1, &data)?;
        Ok(())
    }
}

impl Device for H150i {
    fn name(&self) -> &'static str {
        "aio"
    }

    fn rate(&self) -> f32 {
        20.0
    }

    fn led_count(&self) -> usize {
        LEDS
    }

    fn led_positions(&self) -> Vec<(f32, f32)> {
        self.positions.clone()
    }

    fn show_colors(&mut self, colors: &[Rgb]) -> Result<()> {
        if self.last_poll.map_or(true, |p| p.elapsed() > Duration::from_secs(2)) {
            self.last_poll = Some(Instant::now());
            if let Ok(v) = self.liquid_temp_c() {
                self.liquid_temp = Some(v);
                crate::metrics::METRICS.set_liquid(v);
            }
        }
        self.set_leds(colors)
    }

    fn show(&mut self, fx: Fx, t: f32) -> Result<()> {
        let colors: Vec<Rgb> = self.positions.iter().map(|&(x, y)| fx(t, x, y, "aio")).collect();
        self.show_colors(&colors)
    }

    fn close(&mut self) -> Result<()> {
        self.set_leds(&[(0, 0, 0); LEDS])
    }

    fn apply_hardware(&mut self, cfg: &HardwareLighting, _persist: bool) -> Result<()> {
        match cfg.mode {
            HardwareMode::Off => self.set_leds(&[(0, 0, 0); LEDS]),
            _ => {
                let c = scale(cfg.color, cfg.brightness);
                self.set_leds(&[c; LEDS])
            }
        }
    }
}
