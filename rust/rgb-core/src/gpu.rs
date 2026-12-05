//! Gigabyte RX 7800 XT Gaming OC (RGB Fusion 2, I2C 0x62) über AMD ADL (siehe gigabyte_gpu.py, amd_adl.py).

#[cfg(windows)]
use crate::{scale, HardwareInfo, HardwareLighting, HardwareMode};
use crate::{Device, Fx, Rgb};
use anyhow::{anyhow, Result};

pub const X_GPU: f32 = 0.50;

#[cfg(windows)]
mod imp {
    use super::*;
    use anyhow::bail;
    use libloading::{Library, Symbol};
    use std::ffi::{c_char, c_int, c_void};
    use std::time::Duration;

    const ADDR: c_int = 0x62;
    const ZONES: usize = 5;
    const MODE_STATIC: u8 = 0x01;
    const MODE_BREATHING: u8 = 0x02;
    const MODE_COLOR_CYCLE: u8 = 0x03;
    const REG_COLOR: u8 = 0x40;
    const REG_MODE: u8 = 0x88;
    const REG_COLOR_LEFT_MID: u8 = 0xB0;
    const REG_COLOR_RIGHT: u8 = 0xB1;
    const REG_SAVE: u8 = 0xAA;
    const BRIGHTNESS_MAX: u8 = 0x63;
    const ADAPTER_INFO_SIZE: usize = 1572;

    #[repr(C)]
    struct AdlI2c {
        size: c_int,
        line: c_int,
        address: c_int,
        offset: c_int,
        action: c_int,
        speed: c_int,
        data_size: c_int,
        data: *mut c_char,
    }

    extern "system" {
        fn malloc(size: usize) -> *mut c_void;
    }

    unsafe extern "system" fn adl_alloc(size: c_int) -> *mut c_void {
        malloc(size as usize)
    }

    struct Adl {
        lib: Library,
        ctx: *mut c_void,
    }

    unsafe impl Send for Adl {}

    impl Adl {
        fn open() -> Result<Self> {
            unsafe {
                let lib = Library::new("atiadlxx.dll").map_err(|e| anyhow!("atiadlxx.dll nicht ladbar: {e}"))?;
                let create: Symbol<unsafe extern "system" fn(unsafe extern "system" fn(c_int) -> *mut c_void, c_int, *mut *mut c_void) -> c_int> =
                    lib.get(b"ADL2_Main_Control_Create")?;
                let mut ctx = std::ptr::null_mut();
                if create(adl_alloc, 1, &mut ctx) != 0 {
                    bail!("ADL2_Main_Control_Create fehlgeschlagen");
                }
                Ok(Self { lib, ctx })
            }
        }

        fn find_adapter(&self) -> Result<(c_int, String)> {
            unsafe {
                let count_fn: Symbol<unsafe extern "system" fn(*mut c_void, *mut c_int) -> c_int> = self.lib.get(b"ADL2_Adapter_NumberOfAdapters_Get")?;
                let info_fn: Symbol<unsafe extern "system" fn(*mut c_void, *mut u8, c_int) -> c_int> = self.lib.get(b"ADL2_Adapter_AdapterInfo_Get")?;
                let mut n: c_int = 0;
                count_fn(self.ctx, &mut n);
                if n <= 0 {
                    bail!("Keine ADL-Adapter gefunden");
                }
                let mut buf = vec![0u8; ADAPTER_INFO_SIZE * n as usize];
                if info_fn(self.ctx, buf.as_mut_ptr(), buf.len() as c_int) != 0 {
                    bail!("ADL2_Adapter_AdapterInfo_Get fehlgeschlagen");
                }
                let mut candidates = Vec::new();
                for raw in buf.chunks_exact(ADAPTER_INFO_SIZE) {
                    let idx = i32::from_le_bytes(raw[4..8].try_into().unwrap());
                    let name_raw = &raw[280..536];
                    let nend = name_raw.iter().position(|&b| b == 0).unwrap_or(name_raw.len());
                    let name = String::from_utf8_lossy(&name_raw[..nend]).trim().to_string();
                    let pnp_raw = &raw[1312..1568];
                    let end = pnp_raw.iter().position(|&b| b == 0).unwrap_or(pnp_raw.len());
                    let pnp = String::from_utf8_lossy(&pnp_raw[..end]).to_uppercase();
                    if !pnp.contains("VEN_1002") {
                        continue;
                    }
                    // Gigabyte Subsystem (1458) priorisieren
                    let is_gigabyte = pnp.contains("1458");
                    if is_gigabyte {
                        candidates.push((idx, name));
                    }
                }
                for (i, (idx, name)) in candidates.iter().enumerate() {
                    let attempts = if i == 0 { 40 } else { 8 };
                    for _ in 0..attempts {
                        let _ = self.write(*idx, &[0xAB, 0, 0, 0, 0, 0, 0, 0]);
                        if let Some(d) = self.read(*idx, 4) {
                            if d[0] == 0xAB && d[1..4] != [0xAB, 0xAB, 0xAB] {
                                let label = if name.is_empty() { "Gigabyte AMD GPU".into() } else { name.clone() };
                                return Ok((*idx, label));
                            }
                        }
                        std::thread::sleep(Duration::from_millis(40));
                    }
                }
            }
            bail!("RGB-Fusion2-Controller (0x62) auf keinem ADL-Adapter gefunden")
        }

        fn i2c(&self, adapter: c_int, action: c_int, data: &mut [u8]) -> c_int {
            unsafe {
                let f: Symbol<unsafe extern "system" fn(*mut c_void, c_int, *mut AdlI2c) -> c_int> = match self.lib.get(b"ADL2_Display_WriteAndReadI2C") {
                    Ok(f) => f,
                    Err(_) => return -1,
                };
                let mut req = AdlI2c {
                    size: std::mem::size_of::<AdlI2c>() as c_int,
                    line: 1,
                    address: ADDR << 1,
                    offset: 0,
                    action,
                    speed: 100,
                    data_size: data.len() as c_int,
                    data: data.as_mut_ptr() as *mut c_char,
                };
                f(self.ctx, adapter, &mut req)
            }
        }

        fn write(&self, adapter: c_int, data: &[u8]) -> c_int {
            self.i2c(adapter, 2, &mut data.to_vec())
        }

        fn read(&self, adapter: c_int, n: usize) -> Option<Vec<u8>> {
            let mut buf = vec![0u8; n];
            (self.i2c(adapter, 1, &mut buf) == 0).then_some(buf)
        }
    }

    impl Drop for Adl {
        fn drop(&mut self) {
            unsafe {
                if let Ok(f) = self.lib.get::<unsafe extern "system" fn(*mut c_void) -> c_int>(b"ADL2_Main_Control_Destroy") {
                    f(self.ctx);
                }
            }
        }
    }

    pub struct Gpu {
        adl: Adl,
        adapter: c_int,
        adapter_name: String,
        zone_color: [Rgb; 4],
    }

    impl Gpu {
        pub fn open() -> Result<Self> {
            let adl = Adl::open()?;
            let (adapter, adapter_name) = adl.find_adapter()?;
            Ok(Self { adl, adapter, adapter_name, zone_color: [(0, 0, 0); 4] })
        }

        fn w(&self, pkt: &[u8]) -> Result<()> {
            for _ in 0..100 {
                if self.adl.write(self.adapter, pkt) == 0 {
                    return Ok(());
                }
                std::thread::sleep(Duration::from_millis(30));
            }
            bail!("I2C-Write fehlgeschlagen")
        }

        fn set_zone_mode(&mut self, zone: usize, mode: u8, speed: u8, rgb: Rgb, brightness: u8) -> Result<()> {
            if zone < 4 {
                self.zone_color[zone] = rgb;
            }
            self.w(&[REG_MODE, mode, speed, brightness, 0, zone as u8 + 1, 0, 0])?;
            if mode == MODE_COLOR_CYCLE {
                return Ok(());
            }
            let c = self.zone_color;
            if zone < 2 {
                self.w(&[REG_COLOR_LEFT_MID, mode, c[0].0, c[0].1, c[0].2, c[1].0, c[1].1, c[1].2])
            } else if zone == 2 {
                self.w(&[REG_COLOR_RIGHT, mode, c[2].0, c[2].1, c[2].2, 0, 0, 0])
            } else {
                self.w(&[REG_COLOR, rgb.0, rgb.1, rgb.2, zone as u8 + 1, 0, 0, 0])
            }
        }

        fn set_static(&mut self, zone: usize, rgb: Rgb, brightness: u8) -> Result<()> {
            self.set_zone_mode(zone, MODE_STATIC, 0x02, rgb, brightness)
        }

        pub fn set_all(&mut self, rgb: Rgb, brightness: u8) -> Result<()> {
            for z in 0..ZONES {
                self.set_static(z, rgb, brightness)?;
            }
            Ok(())
        }

        pub fn save(&self) -> Result<()> {
            self.w(&[REG_SAVE, 0, 0, 0, 0, 0, 0, 0])
        }
    }

    impl Device for Gpu {
        fn name(&self) -> &'static str { "gpu" }
        fn rate(&self) -> f32 { 4.0 }
        fn led_count(&self) -> usize { ZONES }

        fn led_positions(&self) -> Vec<(f32, f32)> {
            (0..ZONES)
                .map(|z| (0.38 + 0.24 * (z as f32 / (ZONES - 1) as f32), 0.05))
                .collect()
        }

        fn info(&self) -> HardwareInfo {
            HardwareInfo {
                hw_id: "gpu".into(),
                product_name: self.adapter_name.clone(),
                protocol: "Gigabyte RGB Fusion 2 GPU I2C".into(),
                bus_info: format!("ADL Adapter #{} (I2C 0x62)", self.adapter),
                led_count: ZONES,
            }
        }

        fn show_colors(&mut self, colors: &[Rgb]) -> Result<()> {
            for z in 0..ZONES {
                let rgb = colors.get(z).copied().or_else(|| colors.first().copied()).unwrap_or((0, 0, 0));
                let br = if rgb != (0, 0, 0) { BRIGHTNESS_MAX } else { 0 };
                self.set_static(z, rgb, br)?;
            }
            Ok(())
        }

        fn show(&mut self, fx: Fx, t: f32) -> Result<()> {
            let rgb = fx(t, X_GPU, 0.0, "gpu");
            let br = if rgb != (0, 0, 0) { BRIGHTNESS_MAX } else { 0 };
            self.set_all(rgb, br)
        }

        fn close(&mut self) -> Result<()> {
            self.set_all((0, 0, 0), 0)
        }

        fn apply_hardware(&mut self, cfg: &HardwareLighting, persist: bool) -> Result<()> {
            let br = ((cfg.brightness as u16 * BRIGHTNESS_MAX as u16) / 255) as u8;
            let spd = match cfg.speed {
                0 => 0x00,
                1 => 0x02,
                _ => 0x05,
            };
            match cfg.mode {
                HardwareMode::Off => self.set_all((0, 0, 0), 0)?,
                HardwareMode::Static => self.set_all(cfg.color, br)?,
                HardwareMode::Pulse => {
                    let c = scale(cfg.color, cfg.brightness);
                    for z in 0..ZONES {
                        self.set_zone_mode(z, MODE_BREATHING, spd, c, BRIGHTNESS_MAX)?;
                    }
                }
                HardwareMode::Cycle => {
                    for z in 0..ZONES {
                        self.set_zone_mode(z, MODE_COLOR_CYCLE, spd, (0, 0, 0), br)?;
                    }
                }
            }
            if persist {
                self.save()?;
            }
            Ok(())
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;

    pub struct Gpu;

    impl Gpu {
        pub fn open() -> Result<Self> {
            Err(anyhow!("GPU-ADL wird nur unter Windows unterstützt"))
        }
    }

    impl Device for Gpu {
        fn name(&self) -> &'static str { "gpu" }
        fn rate(&self) -> f32 { 4.0 }
        fn led_count(&self) -> usize { 5 }
        fn led_positions(&self) -> Vec<(f32, f32)> { vec![] }
        fn show_colors(&mut self, _: &[Rgb]) -> Result<()> { Ok(()) }
        fn show(&mut self, _: Fx, _: f32) -> Result<()> { Ok(()) }
        fn close(&mut self) -> Result<()> { Ok(()) }
    }
}

pub use imp::Gpu;
