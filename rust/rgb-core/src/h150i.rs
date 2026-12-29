//! Corsair H150i RGB PRO XT (1B1C:0C22), 16 Pumpen-LEDs, CoolIT-Protokoll (siehe corsair_h150i.py).

use crate::{scale, AioCoolingProfile, AioFanMode, AioPumpMode, AioTelemetry, Device, Fx, HardwareInfo, HardwareLighting, HardwareMode, Rgb};
use anyhow::{anyhow, Result};
use hidapi::{HidApi, HidDevice};
use std::f32::consts::PI;
use std::time::{Duration, Instant};

const VID: u16 = 0x1B1C;
pub const PIDS: &[u16] = &[0x0C22, 0x0C21, 0x0C20, 0x0C18, 0x0C19, 0x0C17];
const FEATURE_COOLING: u8 = 0b000;
const FEATURE_COOLING2: u8 = 0b011;
const CMD_GET_STATUS: u8 = 0xFF;
const CMD_SET_COOLING: u8 = 0x14;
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
    pid: u16,
    product_name: String,
    seq: u8,
    positions: Vec<(f32, f32)>,
    pub last_poll: Option<Instant>,
    /// Zuletzt gelesene Kühlmitteltemperatur in °C.
    pub liquid_temp: Option<f32>,
    pub last_telemetry: Option<AioTelemetry>,
    missed_polls: u8,
}

impl H150i {
    pub fn open() -> Result<Self> {
        let api = HidApi::new()?;
        let info = api
            .device_list()
            .find(|d| d.vendor_id() == VID && PIDS.contains(&d.product_id()))
            .ok_or_else(|| anyhow!("Corsair CoolIT/Platinum AIO nicht gefunden"))?;
        let pid = info.product_id();
        let product_name = info
            .product_string()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| format!("Corsair Hydro AIO ({pid:04X})"));
        let dev = info.open_device(&api)?;
        let positions = (0..LEDS)
            .map(|i| {
                let a = 2.0 * PI * i as f32 / LEDS as f32;
                (X_AIO + RING * a.cos(), 0.5 + RING_Y * a.sin())
            })
            .collect();
        Ok(Self { dev, pid, product_name, seq: 1, positions, last_poll: None, liquid_temp: None, last_telemetry: None, missed_polls: 0 })
    }

    fn fan_count(&self) -> usize {
        if matches!(self.pid, 0x0C22 | 0x0C37 | 0x0C41) { 3 } else { 2 }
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

    pub fn read_status(&mut self) -> Result<AioTelemetry> {
        let res = self.send(Some(CMD_GET_STATUS), FEATURE_COOLING, &[])?;
        // Nach einem Timeout ist der Puffer leer; das wären sonst 0 °C als Messwert
        if res.iter().all(|&b| b == 0) {
            anyhow::bail!("AIO antwortet nicht");
        }
        let liquid = res[8] as f32 + res[7] as f32 / 256.0;
        let to_pct = |b: u8| ((b as u16 * 100 + 127) / 255).min(100) as u8;
        let fan_offsets: &[(usize, usize)] = &[(14, 15), (21, 22), (42, 43)];
        let count = self.fan_count();
        let mut fan_rpms = Vec::with_capacity(count);
        let mut fan_duties = Vec::with_capacity(count);
        for &(duty_off, rpm_off) in &fan_offsets[..count] {
            fan_duties.push(to_pct(res[duty_off]));
            fan_rpms.push(u16::from_le_bytes([res[rpm_off], res[rpm_off + 1]]));
        }
        let pump_duty = to_pct(res[28]);
        let pump_rpm = u16::from_le_bytes([res[29], res[30]]);
        let tel = AioTelemetry {
            liquid_temp_c: liquid,
            pump_rpm,
            pump_duty,
            fan_rpms,
            fan_duties,
        };
        self.liquid_temp = Some(liquid);
        self.last_telemetry = Some(tel.clone());
        Ok(tel)
    }

    pub fn liquid_temp_c(&mut self) -> Result<f32> {
        self.read_status().map(|s| s.liquid_temp_c)
    }

    fn build_cooling_payload(fans: &[&AioFanMode], pump_byte: u8) -> [u8; 60] {
        let mut data = [0u8; 60];
        let prefix = [0x00u8, 0xFF, 0x05, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF];
        data[..8].copy_from_slice(&prefix);
        data[20] = pump_byte;
        data[26] = 7; // _PROFILE_LENGTH

        let pct_to_byte = |pct: u8| ((pct.min(100) as u16 * 255 + 50) / 100).min(255) as u8;
        let mode_offs = [8usize, 14];
        let duty_offs = [13usize, 19];
        let prof_offs = [27usize, 41];

        for (idx, fan) in fans.iter().take(2).enumerate() {
            match fan {
                AioFanMode::Fixed(pct) => {
                    data[mode_offs[idx]] = 0x02;
                    data[duty_offs[idx]] = pct_to_byte(*pct);
                }
                AioFanMode::Curve(pts) => {
                    data[mode_offs[idx]] = 0x00;
                    let mut sorted: Vec<(u8, u8)> = pts.iter().map(|&(t, d)| (t.min(60), d.min(100))).collect();
                    sorted.sort_by_key(|p| p.0);
                    if sorted.is_empty() {
                        sorted.push((25, 30));
                    }
                    while sorted.len() < 7 {
                        sorted.push((60, 100));
                    }
                    let base = prof_offs[idx];
                    for (pi, &(temp, duty)) in sorted.iter().take(7).enumerate() {
                        data[base + pi * 2] = temp;
                        data[base + pi * 2 + 1] = pct_to_byte(duty);
                    }
                }
            }
        }
        data
    }

    pub fn set_cooling(&mut self, cfg: &AioCoolingProfile) -> Result<()> {
        let pump_byte = match cfg.pump_mode {
            AioPumpMode::Quiet => 0x00,
            AioPumpMode::Balanced => 0x01,
            AioPumpMode::Extreme => 0x02,
        };
        if self.fan_count() >= 3 {
            let p2 = Self::build_cooling_payload(&[&cfg.fans[2]], 0xFF);
            self.send(Some(CMD_SET_COOLING), FEATURE_COOLING2, &p2)?;
        }
        let p1 = Self::build_cooling_payload(&[&cfg.fans[0], &cfg.fans[1]], pump_byte);
        self.send(Some(CMD_SET_COOLING), FEATURE_COOLING, &p1)?;
        Ok(())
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
        12.0
    }

    fn led_count(&self) -> usize {
        LEDS
    }

    fn led_positions(&self) -> Vec<(f32, f32)> {
        self.positions.clone()
    }

    fn info(&self) -> HardwareInfo {
        HardwareInfo {
            hw_id: "aio".into(),
            product_name: self.product_name.clone(),
            protocol: "Corsair CoolIT HID".into(),
            bus_info: format!("USB-HID {:04X}:{:04X}", VID, self.pid),
            led_count: LEDS,
        }
    }

    fn show_colors(&mut self, colors: &[Rgb]) -> Result<()> {
        if self.last_poll.map_or(true, |p| p.elapsed() > Duration::from_secs(5)) {
            self.last_poll = Some(Instant::now());
            match self.read_status() {
                Ok(tel) => {
                    self.missed_polls = 0;
                    crate::metrics::METRICS.set_liquid(tel.liquid_temp_c);
                }
                Err(_) => {
                    self.missed_polls = self.missed_polls.saturating_add(1);
                    // Bleibt die Antwort aus, gilt die Temperatur als unbekannt: Kurven gehen auf volle Drehzahl
                    if self.missed_polls >= 3 {
                        crate::metrics::METRICS.set_liquid(0.0);
                    }
                }
            }
        }
        self.set_leds(colors)
    }

    fn cooling_status(&mut self) -> Result<Option<AioTelemetry>> {
        Ok(self.last_telemetry.clone())
    }

    fn apply_cooling(&mut self, cfg: &AioCoolingProfile) -> Result<()> {
        self.set_cooling(cfg)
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
