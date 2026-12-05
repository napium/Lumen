//! Corsair Vengeance RGB Pro / DRAM über SMBus und PawnIO (siehe corsair_vengeance.py, smbus_scan.py).

#[cfg(windows)]
use crate::{scale, HardwareInfo, HardwareLighting, HardwareMode};
use crate::{Device, Fx, Rgb};
use anyhow::{anyhow, Result};

pub const LEDS: usize = 10;

#[cfg(windows)]
mod imp {
    use super::*;
    use anyhow::bail;
    use libloading::{Library, Symbol};
    use std::ffi::c_void;
    use std::path::PathBuf;
    use std::time::Duration;

    const DLL: &str = r"C:\Program Files\PawnIO\PawnIOLib.dll";
    const MUTEX_NAME: &str = "Global\\Access_SMBUS.HTP.Method";

    const CANDIDATE_ADDRESSES: [u64; 8] = [0x58, 0x59, 0x5A, 0x5B, 0x5C, 0x5D, 0x5E, 0x5F];
    const I2C_WRITE: u64 = 0;
    const I2C_READ: u64 = 1;
    const PROTO_BYTE_DATA: u64 = 2;
    const PROTO_BLOCK_DATA: u64 = 5;
    const REG_RESET_BUFFER: u64 = 0x0B;
    const REG_SET_BINARY_DATA: u64 = 0x20;
    const REG_BINARY_START: u64 = 0x21;
    const REG_STATUS: u64 = 0x30;
    const REG_COLOR_BLOCK_1: u64 = 0x31;
    const REG_GET_BINARY_DATA: u64 = 0x40;
    const REG_GET_CHECKSUM: u64 = 0x42;
    const REG_GET_DEVICE_INFO: u64 = 0x61;
    const REG_WRITE_CONFIGURATION: u64 = 0x82;
    const ID_EFFECT_CONFIGURATION: u64 = 1;
    const ID_COLOR_DATA: u64 = 2;
    const X_RAM: (f32, f32) = (0.62, 0.78);

    extern "system" {
        fn CreateMutexW(attrs: *mut c_void, initial: i32, name: *const u16) -> *mut c_void;
        fn WaitForSingleObject(h: *mut c_void, ms: u32) -> u32;
        fn ReleaseMutex(h: *mut c_void) -> i32;
        fn CloseHandle(h: *mut c_void) -> i32;
    }

    type OpenFn = unsafe extern "system" fn(*mut *mut c_void) -> i32;
    type LoadFn = unsafe extern "system" fn(*mut c_void, *const u8, usize) -> i32;
    type ExecFn = unsafe extern "system" fn(*mut c_void, *const u8, *const u64, usize, *mut u64, usize, *mut usize) -> i32;
    type CloseFn = unsafe extern "system" fn(*mut c_void);

    fn find_modules() -> Result<Vec<(String, Vec<u8>)>> {
        let mut found = Vec::new();
        for name in ["SmbusPIIX4.bin", "SmbusI801.bin"] {
            let mut candidates: Vec<PathBuf> = Vec::new();
            if let Ok(exe) = std::env::current_exe() {
                let mut dir = exe.parent().map(|p| p.to_path_buf());
                while let Some(d) = dir {
                    candidates.push(d.join("pawnio").join(name));
                    dir = d.parent().map(|p| p.to_path_buf());
                }
            }
            candidates.push(PathBuf::from("pawnio").join(name));
            candidates.push(PathBuf::from(r"C:\Program Files\PawnIO").join(name));
            for p in &candidates {
                if let Ok(bytes) = std::fs::read(p) {
                    found.push((name.to_string(), bytes));
                    break;
                }
            }
            if !found.iter().any(|(n, _)| n == name) {
                if let Some(b) = crate::pawnio_embedded(name) {
                    found.push((name.to_string(), b.to_vec()));
                }
            }
        }
        if found.is_empty() {
            bail!("pawnio\\SmbusPIIX4.bin (oder SmbusI801.bin) nicht gefunden");
        }
        Ok(found)
    }

    struct PawnIo {
        lib: Library,
        handle: *mut c_void,
        mutex: *mut c_void,
        module_name: String,
    }

    // Das Handle wird nur aus dem Thread benutzt, dem das Gerät gehört.
    unsafe impl Send for PawnIo {}

    impl PawnIo {
        fn open_with(module_name: String, module: &[u8]) -> Result<Self> {
            unsafe {
                let lib = Library::new(DLL).map_err(|e| anyhow!("PawnIOLib.dll nicht ladbar ({e}); winget install namazso.PawnIO"))?;
                let mut handle: *mut c_void = std::ptr::null_mut();
                let open: Symbol<OpenFn> = lib.get(b"pawnio_open")?;
                let hr = open(&mut handle);
                if hr < 0 {
                    bail!("pawnio_open: 0x{:08X}", hr as u32);
                }
                let load: Symbol<LoadFn> = lib.get(b"pawnio_load")?;
                let hr = load(handle, module.as_ptr(), module.len());
                if hr < 0 {
                    if let Ok(close) = lib.get::<CloseFn>(b"pawnio_close") {
                        close(handle);
                    }
                    bail!("pawnio_load ({module_name}): 0x{:08X}", hr as u32);
                }
                let name: Vec<u16> = MUTEX_NAME.encode_utf16().chain(Some(0)).collect();
                let mutex = CreateMutexW(std::ptr::null_mut(), 0, name.as_ptr());
                Ok(Self { lib, handle, mutex, module_name })
            }
        }

        fn lock_mutex(mutex: *mut c_void) -> bool {
            let r = unsafe { WaitForSingleObject(mutex, 2000) };
            r == 0 || r == 0x80 // WAIT_OBJECT_0 | WAIT_ABANDONED
        }

        fn smbus_block_write(&self, addr: u64, reg: u64, cells: &[u64]) -> Result<()> {
            let mut input = vec![addr, I2C_WRITE, reg, PROTO_BLOCK_DATA];
            input.extend_from_slice(cells);
            let mut out = [0u64; 1];
            let mut ret = 0usize;
            unsafe {
                let exec: Symbol<ExecFn> = self.lib.get(b"pawnio_execute")?;
                let locked = Self::lock_mutex(self.mutex);
                let hr = exec(self.handle, b"ioctl_smbus_xfer\0".as_ptr(), input.as_ptr(), input.len(), out.as_mut_ptr(), 0, &mut ret);
                if locked {
                    ReleaseMutex(self.mutex);
                }
                if hr < 0 {
                    bail!("Direct-Write 0x{addr:02X}: 0x{:08X}", hr as u32);
                }
            }
            Ok(())
        }

        fn smbus_write_byte(&self, addr: u64, reg: u64, val: u64) -> Result<()> {
            let input = [addr, I2C_WRITE, reg, PROTO_BYTE_DATA, val];
            let mut out = [0u64; 1];
            let mut ret = 0usize;
            unsafe {
                let exec: Symbol<ExecFn> = self.lib.get(b"pawnio_execute")?;
                let locked = Self::lock_mutex(self.mutex);
                let hr = exec(self.handle, b"ioctl_smbus_xfer\0".as_ptr(), input.as_ptr(), input.len(), out.as_mut_ptr(), 0, &mut ret);
                if locked {
                    ReleaseMutex(self.mutex);
                }
                if hr < 0 {
                    bail!("Byte-Write 0x{addr:02X} Reg 0x{reg:02X}: 0x{:08X}", hr as u32);
                }
            }
            Ok(())
        }

        fn smbus_read_byte(&self, addr: u64, reg: u64) -> Result<u8> {
            let input = [addr, I2C_READ, reg, PROTO_BYTE_DATA];
            let mut out = [0u64; 1];
            let mut ret = 0usize;
            unsafe {
                let exec: Symbol<ExecFn> = self.lib.get(b"pawnio_execute")?;
                let locked = Self::lock_mutex(self.mutex);
                let hr = exec(self.handle, b"ioctl_smbus_xfer\0".as_ptr(), input.as_ptr(), input.len(), out.as_mut_ptr(), 1, &mut ret);
                if locked {
                    ReleaseMutex(self.mutex);
                }
                if hr < 0 || ret == 0 {
                    bail!("Byte-Read 0x{addr:02X} Reg 0x{reg:02X}: 0x{:08X}", hr as u32);
                }
            }
            Ok((out[0] & 0xFF) as u8)
        }
    }

    impl Drop for PawnIo {
        fn drop(&mut self) {
            unsafe {
                if let Ok(close) = self.lib.get::<CloseFn>(b"pawnio_close") {
                    close(self.handle);
                }
                if !self.mutex.is_null() {
                    CloseHandle(self.mutex);
                }
            }
        }
    }

    fn crc8(data: &[u8]) -> u8 {
        let mut crc = 0u8;
        for &b in data {
            crc ^= b;
            for _ in 0..8 {
                crc = if crc & 0x80 != 0 { (crc << 1) ^ 0x07 } else { crc << 1 };
            }
        }
        crc
    }

    pub struct Ram {
        io: PawnIo,
        addresses: Vec<u64>,
        detected: Vec<u64>,
    }

    impl Ram {
        fn probe_corsair_stick(io: &PawnIo, addr: u64) -> bool {
            if io.smbus_read_byte(addr, REG_STATUS).is_err() {
                return false;
            }
            if io.smbus_write_byte(addr, REG_GET_DEVICE_INFO, 0x00).is_err()
                || io.smbus_write_byte(addr, REG_BINARY_START, 0x00).is_err()
            {
                return false;
            }
            let mut info = [0u8; 32];
            for b in &mut info {
                match io.smbus_read_byte(addr, REG_GET_BINARY_DATA) {
                    Ok(v) => *b = v,
                    Err(_) => return false,
                }
            }
            let Ok(crc) = io.smbus_read_byte(addr, REG_GET_CHECKSUM) else {
                return false;
            };
            if crc != crc8(&info) {
                return false;
            }
            let vid = u16::from_le_bytes([info[0], info[1]]);
            vid == 0x1B1C
        }

        pub fn open() -> Result<Self> {
            let modules = find_modules()?;
            let mut last_err = None;
            for (name, bytes) in modules {
                match PawnIo::open_with(name, &bytes) {
                    Ok(io) => {
                        let addresses: Vec<u64> = CANDIDATE_ADDRESSES
                            .iter()
                            .copied()
                            .filter(|&a| Self::probe_corsair_stick(&io, a))
                            .collect();
                        if !addresses.is_empty() {
                            let mut s = Self { io, detected: addresses.clone(), addresses };
                            s.set_order(&[]);
                            return Ok(s);
                        }
                        last_err = Some(anyhow!("Kein Corsair-RGB-RAM auf SMBus 0x58–0x5F gefunden"));
                    }
                    Err(e) => last_err = Some(e),
                }
            }
            Err(last_err.unwrap_or_else(|| anyhow!("PawnIO RAM-Erkennung fehlgeschlagen")))
        }

        fn set_direct(&self, addr: u64, colors: &[Rgb]) -> Result<()> {
            let mut pkt = vec![colors.len() as u8];
            for &(r, g, b) in colors {
                pkt.extend_from_slice(&[r, g, b]);
            }
            pkt.push(crc8(&pkt));
            let mut block = vec![pkt.len() as u8];
            block.extend_from_slice(&pkt);
            block.resize(40, 0);
            let cells: Vec<u64> = block.chunks(8).map(|c| u64::from_le_bytes(c.try_into().unwrap())).collect();
            self.io.smbus_block_write(addr, REG_COLOR_BLOCK_1, &cells)
        }

        fn wait_ready(&self, addr: u64) {
            for _ in 0..20 {
                std::thread::sleep(Duration::from_millis(15));
                if let Ok(st) = self.io.smbus_read_byte(addr, REG_STATUS) {
                    if st & 0x08 == 0 {
                        return;
                    }
                }
            }
        }

        fn write_config_block(&self, addr: u64, config_id: u64, data: &[u8]) -> Result<()> {
            self.io.smbus_write_byte(addr, REG_RESET_BUFFER, 0x00)?;
            self.io.smbus_write_byte(addr, REG_BINARY_START, 0x00)?;
            for &b in data {
                self.io.smbus_write_byte(addr, REG_SET_BINARY_DATA, b as u64)?;
            }
            let dev_crc = self.io.smbus_read_byte(addr, REG_GET_CHECKSUM)?;
            if dev_crc != crc8(data) {
                bail!("RAM 0x{addr:02X}: CRC-Abweichung bei Hardware-Konfiguration");
            }
            self.io.smbus_write_byte(addr, REG_WRITE_CONFIGURATION, config_id)?;
            self.wait_ready(addr);
            Ok(())
        }

        fn apply_hw_stick(&self, addr: u64, cfg: &HardwareLighting) -> Result<()> {
            let speed = match cfg.speed {
                0 => 0x00,
                1 => 0x01,
                _ => 0x02,
            };
            let br = if cfg.mode == HardwareMode::Off { 0 } else { cfg.brightness };
            let (mode, random_byte, c) = match cfg.mode {
                HardwareMode::Off => (0x10u8, 0x01u8, (0u8, 0u8, 0u8)),
                HardwareMode::Static => (0x10, 0x01, scale(cfg.color, br)),
                HardwareMode::Pulse => (0x01, 0x01, cfg.color),
                HardwareMode::Cycle => (0x08, 0x00, (0, 0, 0)),
            };

            if mode == 0x10 {
                let mut color_buf = Vec::with_capacity(LEDS * 4);
                for _ in 0..LEDS {
                    color_buf.extend_from_slice(&[c.0, c.1, c.2, 0xFF]);
                }
                self.write_config_block(addr, ID_COLOR_DATA, &color_buf)?;
            }

            let mut eff = [0u8; 20];
            eff[0] = mode;
            eff[1] = speed;
            eff[2] = random_byte;
            eff[3] = 0x01; // direction down
            eff[4] = c.0;
            eff[5] = c.1;
            eff[6] = c.2;
            eff[7] = br;
            eff[8] = c.0;
            eff[9] = c.1;
            eff[10] = c.2;
            eff[11] = br;
            self.write_config_block(addr, ID_EFFECT_CONFIGURATION, &eff)
        }
    }

    impl Device for Ram {
        fn name(&self) -> &'static str { "ram" }
        fn rate(&self) -> f32 { 30.0 }
        fn led_count(&self) -> usize { self.addresses.len() * LEDS }

        fn set_order(&mut self, order: &[usize]) {
            let n = self.detected.len();
            let mut seen = vec![false; n];
            let valid = order.len() == n && order.iter().all(|&i| i < n && !std::mem::replace(&mut seen[i], true));
            self.addresses = if valid {
                order.iter().map(|&i| self.detected[i]).collect()
            } else if n == 4 {
                // Standard bei 4 Riegeln: SMBus-Reihenfolge 1,3,2,4 entspricht der Slot-Reihenfolge
                [0, 2, 1, 3].iter().map(|&i| self.detected[i]).collect()
            } else {
                self.detected.clone()
            };
        }

        fn led_positions(&self) -> Vec<(f32, f32)> {
            let count = self.addresses.len();
            let mut out = Vec::with_capacity(count * LEDS);
            for m in 0..count {
                let x = if count <= 1 {
                    (X_RAM.0 + X_RAM.1) * 0.5
                } else {
                    X_RAM.0 + (X_RAM.1 - X_RAM.0) * m as f32 / (count - 1) as f32
                };
                for i in 0..LEDS {
                    out.push((x, i as f32 / (LEDS - 1) as f32));
                }
            }
            out
        }

        fn info(&self) -> HardwareInfo {
            let addrs: Vec<String> = self.addresses.iter().map(|a| format!("0x{a:02X}")).collect();
            HardwareInfo {
                hw_id: "ram".into(),
                product_name: format!("{}× Corsair Vengeance RGB", self.addresses.len()),
                protocol: format!("Corsair DRAM SMBus ({})", self.io.module_name),
                bus_info: format!("SMBus {}", addrs.join(", ")),
                led_count: self.addresses.len() * LEDS,
            }
        }

        fn show_colors(&mut self, colors: &[Rgb]) -> Result<()> {
            for (m, &addr) in self.addresses.iter().enumerate() {
                let start = m * LEDS;
                let end = (start + LEDS).min(colors.len());
                let mut chunk = [(0, 0, 0); LEDS];
                if start < end {
                    chunk[..end - start].copy_from_slice(&colors[start..end]);
                }
                self.set_direct(addr, &chunk)?;
            }
            Ok(())
        }

        fn show(&mut self, fx: Fx, t: f32) -> Result<()> {
            let count = self.addresses.len();
            for (m, &addr) in self.addresses.iter().enumerate() {
                let x = if count <= 1 {
                    (X_RAM.0 + X_RAM.1) * 0.5
                } else {
                    X_RAM.0 + (X_RAM.1 - X_RAM.0) * m as f32 / (count - 1) as f32
                };
                let colors: Vec<Rgb> = (0..LEDS).map(|i| fx(t, x, i as f32 / (LEDS - 1) as f32, "ram")).collect();
                self.set_direct(addr, &colors)?;
            }
            Ok(())
        }

        fn close(&mut self) -> Result<()> {
            for &addr in &self.addresses {
                self.set_direct(addr, &[(0, 0, 0); LEDS])?;
            }
            Ok(())
        }

        fn apply_hardware(&mut self, cfg: &HardwareLighting, _persist: bool) -> Result<()> {
            let mut first_err = None;
            for &addr in &self.addresses {
                if let Err(e) = self.apply_hw_stick(addr, cfg) {
                    if first_err.is_none() {
                        first_err = Some(e);
                    }
                }
            }
            match first_err {
                Some(e) => Err(e),
                None => Ok(()),
            }
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;

    pub struct Ram;

    impl Ram {
        pub fn open() -> Result<Self> {
            Err(anyhow!("RAM-SMBus über PawnIO wird nur unter Windows unterstützt"))
        }
    }

    impl Device for Ram {
        fn name(&self) -> &'static str { "ram" }
        fn rate(&self) -> f32 { 20.0 }
        fn led_count(&self) -> usize { 4 * LEDS }
        fn led_positions(&self) -> Vec<(f32, f32)> { vec![] }
        fn show_colors(&mut self, _: &[Rgb]) -> Result<()> { Ok(()) }
        fn show(&mut self, _: Fx, _: f32) -> Result<()> { Ok(()) }
        fn close(&mut self) -> Result<()> { Ok(()) }
    }
}

pub use imp::Ram;
