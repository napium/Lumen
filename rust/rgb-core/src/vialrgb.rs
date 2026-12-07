//! Generischer QMK/VialRGB Direct-Mode-Treiber über VIA Raw HID (0xFF60 / 0x0061).
//! Unterstützt z. B. das 0xCB 1337 Makropad (0xCB00:0x1337, 12 LEDs).

use crate::{Device, Fx, HardwareInfo, Rgb};
use anyhow::{anyhow, Result};
use hidapi::{HidApi, HidDevice, DeviceInfo};

const CMD_LIGHTING_SET: u8 = 0x07;
const CMD_LIGHTING_GET: u8 = 0x08;
const VIALRGB_GET_INFO: u8 = 0x40;
const VIALRGB_SET_MODE: u8 = 0x41;
const VIALRGB_DIRECT_FASTSET: u8 = 0x42;
const VIALRGB_GET_NUM_LEDS: u8 = 0x43;
const VIALRGB_GET_LED_INFO: u8 = 0x44;
const VIALRGB_EFFECT_OFF: u16 = 0;
const VIALRGB_EFFECT_DIRECT: u16 = 1;

fn rgb_to_qmk_hsv((r, g, b): Rgb, max_val: u8) -> (u8, u8, u8) {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let v = ((max as u16 * max_val as u16) / 255) as u8;
    if max == min {
        return (0, 0, v);
    }
    let d = (max - min) as f32;
    let s = ((d / max as f32) * 255.0).round() as u8;
    let rf = r as f32;
    let gf = g as f32;
    let bf = b as f32;
    let mut h = if max == r {
        (gf - bf) / d + if g < b { 6.0 } else { 0.0 }
    } else if max == g {
        (bf - rf) / d + 2.0
    } else {
        (rf - gf) / d + 4.0
    };
    h /= 6.0;
    ((h * 255.0).round() as u8, s, v)
}

pub struct VialRgb {
    dev: HidDevice,
    name: &'static str,
    vid: u16,
    pid: u16,
    product_name: String,
    max_brightness: u8,
    positions: Vec<(f32, f32)>,
    raw_info: Vec<(u8, u8, u8)>,
    direct_active: bool,
}

impl VialRgb {
    fn open_from_info(api: &HidApi, info: &DeviceInfo, name: &'static str) -> Result<Self> {
        let vid = info.vendor_id();
        let pid = info.product_id();
        let product_name = info
            .product_string()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| format!("VialRGB ({vid:04X}:{pid:04X})"));
        let dev = info.open_device(api)?;

        let mut me = Self {
            dev,
            name,
            vid,
            pid,
            product_name,
            max_brightness: 255,
            positions: Vec::new(),
            raw_info: Vec::new(),
            direct_active: false,
        };

        let info_res = me.xfer(&[CMD_LIGHTING_GET, VIALRGB_GET_INFO])?;
        if info_res[4] > 0 {
            me.max_brightness = info_res[4];
        }

        let cnt_res = me.xfer(&[CMD_LIGHTING_GET, VIALRGB_GET_NUM_LEDS])?;
        let count = (cnt_res[2] as usize) | ((cnt_res[3] as usize) << 8);
        anyhow::ensure!(count > 0 && count <= 512, "{name}: VialRGB-LED-Anzahl ungültig ({count})");

        let mut raw_pos = Vec::with_capacity(count);
        for i in 0..count {
            let r = me.xfer(&[CMD_LIGHTING_GET, VIALRGB_GET_LED_INFO, (i & 0xFF) as u8, (i >> 8) as u8])?;
            raw_pos.push((r[2] as f32, r[3] as f32));
            me.raw_info.push((r[2], r[3], r[4]));
        }
        let max_x = raw_pos.iter().map(|p| p.0).fold(1.0f32, f32::max);
        let max_y = raw_pos.iter().map(|p| p.1).fold(1.0f32, f32::max);
        me.positions = raw_pos
            .into_iter()
            .map(|(x, y)| (x / max_x, 1.0 - y / max_y))
            .collect();

        Ok(me)
    }

    pub fn open(vid: u16, pid: u16, name: &'static str) -> Result<Self> {
        let api = HidApi::new()?;
        let info = api
            .device_list()
            .find(|d| d.vendor_id() == vid && d.product_id() == pid && d.usage_page() == 0xFF60 && d.usage() == 0x0061)
            .ok_or_else(|| anyhow!("{name} (0x{vid:04X}:0x{pid:04X}) nicht gefunden"))?;
        Self::open_from_info(&api, info, name)
    }

    /// Sucht automatisch nach einem beliebigen VialRGB-Gerät (QMK VIA Raw HID 0xFF60:0x0061).
    pub fn open_any() -> Result<Self> {
        let api = HidApi::new()?;
        let mut candidates: Vec<_> = api
            .device_list()
            .filter(|d| d.usage_page() == 0xFF60 && d.usage() == 0x0061)
            .collect();
        candidates.sort_by_key(|d| !(d.vendor_id() == 0xCB00 && d.product_id() == 0x1337));
        for info in candidates {
            if let Ok(dev) = Self::open_from_info(&api, info, "macropad") {
                return Ok(dev);
            }
        }
        Err(anyhow!("Kein VialRGB-Gerät (0xFF60:0x0061) gefunden"))
    }

    pub fn open_1337() -> Result<Self> {
        Self::open_any()
    }

    fn xfer(&self, payload: &[u8]) -> Result<[u8; 32]> {
        let mut pkt = [0u8; 33];
        let n = payload.len().min(32);
        pkt[1..1 + n].copy_from_slice(&payload[..n]);
        let wrote = self.dev.write(&pkt)?;
        if wrote == 0 {
            anyhow::bail!("HID write gab 0 zurück");
        }
        let mut res = [0u8; 32];
        let read = self.dev.read_timeout(&mut res, 400)?;
        if read == 0 {
            anyhow::bail!("HID read Timeout");
        }
        Ok(res)
    }

    fn set_mode(&mut self, mode: u16, val: u8) -> Result<()> {
        self.xfer(&[
            CMD_LIGHTING_SET,
            VIALRGB_SET_MODE,
            (mode & 0xFF) as u8,
            (mode >> 8) as u8,
            128,
            0,
            255,
            val,
        ])?;
        Ok(())
    }

    /// Rohdaten der Firmware je LED: (x, y, LED-Flags) – für Layout-Analyse
    pub fn raw_led_info(&self) -> &[(u8, u8, u8)] {
        &self.raw_info
    }

    pub fn set_leds(&mut self, colors: &[Rgb]) -> Result<()> {
        if !self.direct_active {
            let br = self.max_brightness;
            self.set_mode(VIALRGB_EFFECT_DIRECT, br)?;
            self.direct_active = true;
        }
        let total = colors.len().min(self.positions.len());
        let mut offset = 0usize;
        while offset < total {
            let chunk_len = (total - offset).min(9);
            let mut pkt = Vec::with_capacity(5 + chunk_len * 3);
            pkt.extend_from_slice(&[
                CMD_LIGHTING_SET,
                VIALRGB_DIRECT_FASTSET,
                (offset & 0xFF) as u8,
                (offset >> 8) as u8,
                chunk_len as u8,
            ]);
            for &rgb in &colors[offset..offset + chunk_len] {
                let (h, s, v) = rgb_to_qmk_hsv(rgb, self.max_brightness);
                pkt.extend_from_slice(&[h, s, v]);
            }
            self.xfer(&pkt)?;
            offset += chunk_len;
        }
        Ok(())
    }
}

impl Device for VialRgb {
    fn name(&self) -> &'static str {
        self.name
    }

    fn rate(&self) -> f32 {
        25.0
    }

    fn led_count(&self) -> usize {
        self.positions.len()
    }

    fn led_positions(&self) -> Vec<(f32, f32)> {
        self.positions.clone()
    }

    fn info(&self) -> HardwareInfo {
        HardwareInfo {
            hw_id: self.name.to_string(),
            product_name: self.product_name.clone(),
            protocol: "QMK / VialRGB HID".into(),
            bus_info: format!("USB-HID {:04X}:{:04X}", self.vid, self.pid),
            led_count: self.positions.len(),
        }
    }

    fn show_colors(&mut self, colors: &[Rgb]) -> Result<()> {
        self.set_leds(colors)
    }

    fn show(&mut self, fx: Fx, t: f32) -> Result<()> {
        let colors: Vec<Rgb> = self.positions.iter().map(|&(x, y)| fx(t, x, y, self.name)).collect();
        self.set_leds(&colors)
    }

    fn close(&mut self) -> Result<()> {
        self.direct_active = false;
        self.set_mode(VIALRGB_EFFECT_OFF, 0)
    }

    fn apply_hardware(&mut self, cfg: &crate::HardwareLighting, persist: bool) -> Result<()> {
        self.direct_active = false;
        let (mode, (h, s, v)) = match cfg.mode {
            crate::HardwareMode::Off => (VIALRGB_EFFECT_OFF, (0, 0, 0)),
            crate::HardwareMode::Static => (2, rgb_to_qmk_hsv(crate::scale(cfg.color, cfg.brightness), self.max_brightness)),
            crate::HardwareMode::Pulse => (6, rgb_to_qmk_hsv(crate::scale(cfg.color, cfg.brightness), self.max_brightness)),
            crate::HardwareMode::Cycle => (10, (0, 255, ((cfg.brightness as u16 * self.max_brightness as u16) / 255) as u8)),
        };
        let speed = match cfg.speed {
            0 => 64,
            1 => 128,
            _ => 200,
        };
        self.xfer(&[
            CMD_LIGHTING_SET,
            VIALRGB_SET_MODE,
            (mode & 0xFF) as u8,
            (mode >> 8) as u8,
            speed,
            h,
            s,
            v,
        ])?;
        if persist {
            self.xfer(&[0x09])?; // id_lighting_save
        }
        Ok(())
    }
}
