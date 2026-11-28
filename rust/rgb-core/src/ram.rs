//! Corsair Vengeance RGB Pro (4 Module) über PIIX4-SMBus und PawnIO (siehe corsair_vengeance.py, smbus_scan.py).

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

    const DLL: &str = r"C:\Program Files\PawnIO\PawnIOLib.dll";
    const MUTEX_NAME: &str = "Global\\Access_SMBUS.HTP.Method";

    const ADDRESSES: [u64; 4] = [0x58, 0x59, 0x5A, 0x5B];
    const I2C_WRITE: u64 = 0;
    const PROTO_BLOCK_DATA: u64 = 5;
    const REG_COLOR_BLOCK_1: u64 = 0x31;
    const X_RAM: (f32, f32) = (0.62, 0.78);

    extern "system" {
        fn CreateMutexW(attrs: *mut c_void, initial: i32, name: *const u16) -> *mut c_void;
        fn WaitForSingleObject(h: *mut c_void, ms: u32) -> u32;
        fn ReleaseMutex(h: *mut c_void) -> i32;
    }

    type OpenFn = unsafe extern "system" fn(*mut *mut c_void) -> i32;
    type LoadFn = unsafe extern "system" fn(*mut c_void, *const u8, usize) -> i32;
    type ExecFn = unsafe extern "system" fn(*mut c_void, *const u8, *const u64, usize, *mut u64, usize, *mut usize) -> i32;
    type CloseFn = unsafe extern "system" fn(*mut c_void);

    fn find_module() -> Result<Vec<u8>> {
        let mut candidates: Vec<PathBuf> = Vec::new();
        if let Ok(exe) = std::env::current_exe() {
            let mut dir = exe.parent().map(|p| p.to_path_buf());
            while let Some(d) = dir {
                candidates.push(d.join("pawnio").join("SmbusPIIX4.bin"));
                dir = d.parent().map(|p| p.to_path_buf());
            }
        }
        candidates.push(PathBuf::from("pawnio").join("SmbusPIIX4.bin"));
        candidates.push(PathBuf::from(r"C:\Program Files\PawnIO\SmbusPIIX4.bin"));
        for p in &candidates {
            if let Ok(bytes) = std::fs::read(p) {
                return Ok(bytes);
            }
        }
        bail!("pawnio\\SmbusPIIX4.bin nicht gefunden")
    }

    struct PawnIo {
        lib: Library,
        handle: *mut c_void,
        mutex: *mut c_void,
    }

    // Das Handle wird nur aus dem Thread benutzt, dem das Gerät gehört.
    unsafe impl Send for PawnIo {}

    impl PawnIo {
        fn open() -> Result<Self> {
            let module = find_module()?;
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
                    bail!("pawnio_load: 0x{:08X}", hr as u32);
                }
                let name: Vec<u16> = MUTEX_NAME.encode_utf16().chain(Some(0)).collect();
                let mutex = CreateMutexW(std::ptr::null_mut(), 0, name.as_ptr());
                Ok(Self { lib, handle, mutex })
            }
        }

        fn smbus_block_write(&self, addr: u64, reg: u64, cells: &[u64]) -> Result<()> {
            let mut input = vec![addr, I2C_WRITE, reg, PROTO_BLOCK_DATA];
            input.extend_from_slice(cells);
            let mut out = [0u64; 1];
            let mut ret = 0usize;
            unsafe {
                let exec: Symbol<ExecFn> = self.lib.get(b"pawnio_execute")?;
                WaitForSingleObject(self.mutex, 2000);
                let hr = exec(self.handle, b"ioctl_smbus_xfer\0".as_ptr(), input.as_ptr(), input.len(), out.as_mut_ptr(), 0, &mut ret);
                ReleaseMutex(self.mutex);
                if hr < 0 {
                    bail!("Direct-Write 0x{addr:02X}: 0x{:08X}", hr as u32);
                }
            }
            Ok(())
        }
    }

    impl Drop for PawnIo {
        fn drop(&mut self) {
            unsafe {
                if let Ok(close) = self.lib.get::<CloseFn>(b"pawnio_close") {
                    close(self.handle);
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
    }

    impl Ram {
        pub fn open() -> Result<Self> {
            Ok(Self { io: PawnIo::open()? })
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
    }

    impl Device for Ram {
        fn name(&self) -> &'static str { "ram" }
        fn rate(&self) -> f32 { 20.0 }
        fn led_count(&self) -> usize { ADDRESSES.len() * LEDS }

        fn led_positions(&self) -> Vec<(f32, f32)> {
            let n = (ADDRESSES.len() - 1) as f32;
            let mut out = Vec::with_capacity(ADDRESSES.len() * LEDS);
            for m in 0..ADDRESSES.len() {
                let x = X_RAM.0 + (X_RAM.1 - X_RAM.0) * m as f32 / n;
                for i in 0..LEDS {
                    out.push((x, i as f32 / (LEDS - 1) as f32));
                }
            }
            out
        }

        fn show_colors(&mut self, colors: &[Rgb]) -> Result<()> {
            for (m, &addr) in ADDRESSES.iter().enumerate() {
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
            let n = (ADDRESSES.len() - 1) as f32;
            for (m, &addr) in ADDRESSES.iter().enumerate() {
                let x = X_RAM.0 + (X_RAM.1 - X_RAM.0) * m as f32 / n;
                let colors: Vec<Rgb> = (0..LEDS).map(|i| fx(t, x, i as f32 / (LEDS - 1) as f32, "ram")).collect();
                self.set_direct(addr, &colors)?;
            }
            Ok(())
        }

        fn close(&mut self) -> Result<()> {
            for &addr in &ADDRESSES {
                self.set_direct(addr, &[(0, 0, 0); LEDS])?;
            }
            Ok(())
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
