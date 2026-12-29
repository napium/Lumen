//! Mainboard-Lüfter über einen ITE-Super-I/O-Chip (z. B. IT8688E) und PawnIO (`LpcIO.bin`).
//! Registerlayout und Zugriffsfolge folgen dem Linux-Treiber it87 und LibreHardwareMonitor.

use anyhow::{anyhow, Result};
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct FanReading {
    pub index: usize,
    pub rpm: Option<u32>,
    /// Aktuelles Tastverhältnis in Prozent, falls lesbar.
    pub duty_pct: Option<u8>,
    /// true, wenn Lumen den Kanal gerade selbst steuert.
    pub manual: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct SuperIoSnapshot {
    pub chip: String,
    pub fans: Vec<FanReading>,
    pub temps: Vec<Option<f32>>,
}

/// Originalzustand (PWM_CTRL, DUTY), der nach einem Absturz zurückgeschrieben werden soll. `None`, wenn
/// der Kanal nicht mehr so steht, wie Lumen ihn hinterlassen hat (z. B. nach einem Neustart des PCs).
#[cfg(any(windows, test))]
fn leftover_original(original: (u8, u8), current_ctrl: u8) -> Option<(u8, u8)> {
    let (ctrl, duty) = original;
    if current_ctrl != ctrl & 0x7F {
        return None;
    }
    // Ohne BIOS-Automatik (Bit 7) darf eine veränderte Datei den Lüfter nicht unter das Minimum ziehen
    let min = if ctrl & 0x80 == 0 { (MIN_DUTY_PCT as u16 * 255 / 100) as u8 } else { 0 };
    Some((ctrl, duty.max(min)))
}

#[cfg(test)]
mod tests {
    use super::leftover_original;

    #[test]
    fn restores_only_what_lumen_left_behind() {
        assert_eq!(leftover_original((0x80, 40), 0x00), Some((0x80, 40)));
        assert_eq!(leftover_original((0x80, 40), 0x80), None);
        assert_eq!(leftover_original((0x00, 0), 0x00), Some((0x00, 51)));
    }
}

#[cfg(windows)]
mod imp {
    use super::*;
    use crate::bus::{retry_while_busy, BusMutex};
    use libloading::{Library, Symbol};
    use std::ffi::c_void;
    use std::path::PathBuf;

    #[derive(serde::Serialize, serde::Deserialize)]
    struct Originals {
        chip: u64,
        fans: [Option<(u8, u8)>; 6],
    }

    const DLL: &str = r"C:\Program Files\PawnIO\PawnIOLib.dll";
    const MUTEX_NAME: &str = "Global\\Access_ISABUS.HTP.Method";

    const CHIP_ID_REG: u64 = 0x20;
    const LDN_SELECT_REG: u64 = 0x07;
    const ACTIVATE_REG: u64 = 0x30;
    const BASE_ADDR_REG: u64 = 0x60;
    const LDN_ENV_CTRL: u64 = 0x04;

    const ADDR_OFFSET: u64 = 5;
    const DATA_OFFSET: u64 = 6;
    const ITE_VENDOR_REG: u64 = 0x58;
    const ITE_VENDOR_ID: u64 = 0x90;

    const FAN_TACH: [u64; 6] = [0x0D, 0x0E, 0x0F, 0x80, 0x82, 0x4C];
    const FAN_TACH_EXT: [u64; 6] = [0x18, 0x19, 0x1A, 0x81, 0x83, 0x4D];
    const FAN_PWM_CTRL: [u64; 6] = [0x15, 0x16, 0x17, 0x7F, 0xA7, 0xAF];
    const FAN_PWM_DUTY: [u64; 6] = [0x63, 0x6B, 0x73, 0x7B, 0xA3, 0xAB];
    const FAN_MAIN_CTRL: u64 = 0x13;
    const FAN_16BIT_CTRL: u64 = 0x0C;
    const TEMP_BASE: u64 = 0x29;
    /// Untergrenze, damit weder Pumpe noch Lüfter versehentlich stehen bleiben.
    pub const MIN_DUTY_PCT: u8 = 20;

    type OpenFn = unsafe extern "system" fn(*mut *mut c_void) -> i32;
    type LoadFn = unsafe extern "system" fn(*mut c_void, *const u8, usize) -> i32;
    type ExecFn = unsafe extern "system" fn(*mut c_void, *const u8, *const u64, usize, *mut u64, usize, *mut usize) -> i32;
    type CloseFn = unsafe extern "system" fn(*mut c_void);

    fn find_module(name: &str) -> Result<Vec<u8>> {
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
            if let Ok(b) = std::fs::read(p) {
                return Ok(b);
            }
        }
        crate::pawnio_embedded(name).map(|b| b.to_vec()).ok_or_else(|| anyhow!("pawnio\\{name} nicht gefunden"))
    }

    struct Pio {
        lib: Library,
        handle: *mut c_void,
        mutex: BusMutex,
    }

    unsafe impl Send for Pio {}

    impl Pio {
        fn open(module: &[u8]) -> Result<Self> {
            unsafe {
                let lib = Library::new(DLL).map_err(|e| anyhow!("PawnIOLib.dll nicht ladbar ({e})"))?;
                let mut handle: *mut c_void = std::ptr::null_mut();
                let open: Symbol<OpenFn> = lib.get(b"pawnio_open")?;
                let hr = open(&mut handle);
                if hr < 0 {
                    return Err(anyhow!("pawnio_open: 0x{:08X}", hr as u32));
                }
                let load: Symbol<LoadFn> = lib.get(b"pawnio_load")?;
                let hr = load(handle, module.as_ptr(), module.len());
                if hr < 0 {
                    if let Ok(close) = lib.get::<CloseFn>(b"pawnio_close") {
                        close(handle);
                    }
                    return Err(anyhow!("pawnio_load (LpcIO): 0x{:08X}", hr as u32));
                }
                let mutex = BusMutex::new(MUTEX_NAME)?;
                Ok(Self { lib, handle, mutex })
            }
        }

        /// Führt einen ioctl unter dem ISA-Bus-Mutex aus.
        fn call(&self, name: &str, input: &[u64], out_len: usize) -> Result<u64> {
            let mut cname = name.as_bytes().to_vec();
            cname.push(0);
            let mut out = [0u64; 2];
            let mut ret = 0usize;
            let hr = unsafe {
                let exec: Symbol<ExecFn> = self.lib.get(b"pawnio_execute")?;
                retry_while_busy(|| {
                    let _bus = self.mutex.lock()?;
                    Ok(exec(self.handle, cname.as_ptr(), input.as_ptr(), input.len(), out.as_mut_ptr(), out_len, &mut ret))
                })?
            };
            if hr < 0 {
                return Err(anyhow!("{name}: 0x{:08X}", hr as u32));
            }
            Ok(out[0])
        }
    }

    impl Drop for Pio {
        fn drop(&mut self) {
            unsafe {
                if let Ok(close) = self.lib.get::<CloseFn>(b"pawnio_close") {
                    close(self.handle);
                }
            }
        }
    }

    fn chip_name(id: u64) -> Option<&'static str> {
        Some(match id {
            0x8620 => "IT8620E",
            0x8625 => "IT8625E",
            0x8628 => "IT8628E",
            0x8655 => "IT8655E",
            0x8665 => "IT8665E",
            0x8686 => "IT8686E",
            0x8688 => "IT8688E",
            0x8689 => "IT8689E",
            0x8705 => "IT8705F",
            0x8712 => "IT8712F",
            0x8716 => "IT8716F",
            0x8718 => "IT8718F",
            0x8720 => "IT8720F",
            0x8721 => "IT8721F",
            0x8726 => "IT8726F",
            0x8728 => "IT8728F",
            0x8771 => "IT8771E",
            0x8772 => "IT8772E",
            0x8790 => "IT8790E",
            _ => return None,
        })
    }

    /// Chips, bei denen das Tastverhältnis über ein eigenes Duty-Register (0x63…) läuft.
    fn has_duty_reg(id: u64) -> bool {
        matches!(id, 0x8620 | 0x8625 | 0x8628 | 0x8655 | 0x8665 | 0x8686 | 0x8688 | 0x8689 | 0x8790)
    }

    pub struct SuperIo {
        pio: Pio,
        reg_port: u64,
        chip_id: u64,
        base: u64,
        fan_count: usize,
        /// Originalzustand je Kanal (PWM_CTRL, DUTY), gesetzt sobald Lumen einen Kanal übernimmt.
        saved: [Option<(u8, u8)>; 6],
        /// Sicherung von `saved` für den Fall, dass Lumen nicht aufräumen kann.
        state_file: Option<PathBuf>,
    }

    impl SuperIo {
        /// Sichert die Originalzustände ab jetzt in `path` und stellt Kanäle wieder her, die ein
        /// abgebrochener Lauf übernommen hinterlassen hat. Liefert deren Anzahl.
        pub fn persist_originals_in(&mut self, path: PathBuf) -> usize {
            let stored = std::fs::read(&path)
                .ok()
                .and_then(|b| serde_json::from_slice::<Originals>(&b).ok())
                .filter(|o| o.chip == self.chip_id);
            self.state_file = Some(path);
            let mut recovered = 0;
            if let Some(stored) = stored {
                for (i, original) in stored.fans.into_iter().enumerate().take(self.fan_count) {
                    let Some(original) = original else { continue };
                    match self.rd(FAN_PWM_CTRL[i]) {
                        Ok(current) => {
                            if let Some(original) = leftover_original(original, current) {
                                self.saved[i] = Some(original);
                                if self.restore(i) {
                                    recovered += 1;
                                }
                            }
                        }
                        // Bus belegt: Eintrag behalten, sonst ginge der Originalzustand verloren
                        Err(_) => self.saved[i] = Some(original),
                    }
                }
            }
            self.store_originals();
            recovered
        }

        fn store_originals(&self) {
            let Some(path) = &self.state_file else { return };
            if self.saved.iter().all(Option::is_none) {
                let _ = std::fs::remove_file(path);
                return;
            }
            let tmp = path.with_extension("json.tmp");
            if let Ok(json) = serde_json::to_vec(&Originals { chip: self.chip_id, fans: self.saved }) {
                if std::fs::write(&tmp, json).is_ok() {
                    let _ = std::fs::rename(&tmp, path);
                }
            }
        }

        fn enter(&self) -> Result<()> {
            let p = self.reg_port;
            let last = if p == 0x4E { 0xAA } else { 0x55 };
            for v in [0x87u64, 0x01, 0x55, last] {
                self.pio.call("ioctl_pio_outb", &[p, v], 0)?;
            }
            Ok(())
        }

        fn leave(&self) {
            let p = self.reg_port;
            let _ = self.pio.call("ioctl_pio_outb", &[p, 0x02], 0);
            let _ = self.pio.call("ioctl_pio_outb", &[p + 1, 0x02], 0);
        }

        fn sio_in(&self, reg: u64) -> Result<u64> {
            self.pio.call("ioctl_superio_inb", &[reg], 1)
        }

        fn sio_out(&self, reg: u64, val: u64) -> Result<()> {
            self.pio.call("ioctl_superio_outb", &[reg, val], 0).map(|_| ())
        }

        // Register wählen und lesen/schreiben gehören zusammen, sonst trifft der Wert das falsche Register
        fn rd(&self, reg: u64) -> Result<u8> {
            let _bus = self.pio.mutex.lock()?;
            self.pio.call("ioctl_pio_outb", &[self.base + ADDR_OFFSET, reg], 0)?;
            Ok((self.pio.call("ioctl_pio_inb", &[self.base + DATA_OFFSET], 1)? & 0xFF) as u8)
        }

        fn wr(&self, reg: u64, val: u8) -> Result<()> {
            let _bus = self.pio.mutex.lock()?;
            self.pio.call("ioctl_pio_outb", &[self.base + ADDR_OFFSET, reg], 0)?;
            self.pio.call("ioctl_pio_outb", &[self.base + DATA_OFFSET, val as u64], 0)?;
            Ok(())
        }

        /// Sucht auf beiden Slots (0x2E/0x4E) nach einem unterstützten ITE-Chip.
        pub fn open() -> Result<Self> {
            let module = find_module("LpcIO.bin")?;
            let mut last_err = anyhow!("Kein unterstützter ITE-Super-I/O gefunden");
            for (slot, port) in [(0u64, 0x2Eu64), (1, 0x4E)] {
                let pio = Pio::open(&module)?;
                if let Err(e) = pio.call("ioctl_select_slot", &[slot], 0) {
                    last_err = e;
                    continue;
                }
                let mut me = Self { pio, reg_port: port, chip_id: 0, base: 0, fan_count: 0, saved: [None; 6], state_file: None };
                match me.detect() {
                    Ok(()) => return Ok(me),
                    Err(e) => last_err = e,
                }
            }
            Err(last_err)
        }

        fn detect(&mut self) -> Result<()> {
            let _bus = self.pio.mutex.lock()?;
            self.enter()?;
            let result = (|| -> Result<(u64, u64)> {
                let id = (self.sio_in(CHIP_ID_REG)? << 8) | self.sio_in(CHIP_ID_REG + 1)?;
                if chip_name(id).is_none() {
                    return Err(anyhow!("Chip 0x{id:04X} auf Port 0x{:02X} nicht unterstützt", self.reg_port));
                }
                self.pio.call("ioctl_find_bars", &[], 0)?;
                self.sio_out(LDN_SELECT_REG, LDN_ENV_CTRL)?;
                if self.sio_in(ACTIVATE_REG)? & 1 == 0 {
                    return Err(anyhow!("Hardware-Monitor des {} ist deaktiviert", chip_name(id).unwrap_or("?")));
                }
                let base = (self.sio_in(BASE_ADDR_REG)? << 8) | self.sio_in(BASE_ADDR_REG + 1)?;
                if base == 0 || base == 0xFFFF {
                    return Err(anyhow!("Ungültige Basisadresse 0x{base:04X}"));
                }
                Ok((id, base))
            })();
            self.leave();
            (self.chip_id, self.base) = result?;
            if self.rd(ITE_VENDOR_REG)? as u64 != ITE_VENDOR_ID {
                return Err(anyhow!("ITE-Vendor-ID stimmt nicht (Basis 0x{:04X})", self.base));
            }
            self.fan_count = match self.chip_id {
                0x8688 | 0x8689 | 0x8686 | 0x8665 | 0x8628 | 0x8625 | 0x8620 => 6,
                _ => 5,
            };
            Ok(())
        }

        pub fn chip(&self) -> String {
            format!("{} @ 0x{:04X}", chip_name(self.chip_id).unwrap_or("ITE"), self.base)
        }

        /// Übernimmt einen Kanal und setzt ein festes Tastverhältnis (min. `MIN_DUTY_PCT`).
        /// Bei diesen Chips bedeutet Bit 7 im PWM-Control-Register „BIOS-Automatik“.
        pub fn set_manual(&mut self, i: usize, pct: u8) -> Result<()> {
            if i >= self.fan_count || !has_duty_reg(self.chip_id) {
                return Err(anyhow!("Lüfterkanal {} nicht steuerbar", i + 1));
            }
            let pct = pct.clamp(MIN_DUTY_PCT, 100) as u32;
            let _bus = self.pio.mutex.lock()?;
            if self.saved[i].is_none() {
                self.saved[i] = Some((self.rd(FAN_PWM_CTRL[i])?, self.rd(FAN_PWM_DUTY[i])?));
                self.store_originals();
            }
            let (ctrl, _) = self.saved[i].unwrap_or((0, 0));
            self.wr(FAN_PWM_DUTY[i], ((pct * 255 + 50) / 100).min(255) as u8)?;
            self.wr(FAN_PWM_CTRL[i], ctrl & 0x7F)
        }

        /// Gibt den Kanal an die BIOS-Automatik zurück.
        pub fn restore(&mut self, i: usize) -> bool {
            let Some((ctrl, duty)) = self.saved.get(i).copied().flatten() else { return true };
            let written = self.pio.mutex.lock().and_then(|_bus| {
                self.wr(FAN_PWM_CTRL[i], ctrl)?;
                self.wr(FAN_PWM_DUTY[i], duty)
            });
            // Bei belegtem Bus bleibt der Kanal vorgemerkt und wird erneut versucht
            if written.is_ok() {
                self.saved[i] = None;
                self.store_originals();
            }
            written.is_ok()
        }

        pub fn restore_all(&mut self) {
            for i in 0..6 {
                self.restore(i);
            }
        }

        pub fn fan_count(&self) -> usize {
            self.fan_count
        }

        fn read_rpm(&self, i: usize) -> Option<u32> {
            // 16-Bit-Zähler: Ext-Register enthält das High-Byte
            let lo = self.rd(FAN_TACH[i]).ok()? as u32;
            let hi = self.rd(FAN_TACH_EXT[i]).ok()? as u32;
            let v = lo | (hi << 8);
            if v > 0x3F && v < 0xFFFF {
                Some((1_350_000.0 / (v as f64 * 2.0)).round() as u32)
            } else {
                Some(0)
            }
        }

        fn read_duty_pct(&self, i: usize) -> Option<u8> {
            if has_duty_reg(self.chip_id) {
                let d = self.rd(FAN_PWM_DUTY[i]).ok()? as u32;
                Some(((d * 100 + 127) / 255).min(100) as u8)
            } else {
                let c = self.rd(FAN_PWM_CTRL[i]).ok()? as u32;
                Some((((c & 0x7F) * 100 + 63) / 127).min(100) as u8)
            }
        }

        pub fn snapshot(&self) -> Result<SuperIoSnapshot> {
            let fans = (0..self.fan_count)
                .map(|i| FanReading { index: i, rpm: self.read_rpm(i), duty_pct: self.read_duty_pct(i), manual: self.saved[i].is_some() })
                .collect();
            let temps = (0..6)
                .map(|i| match self.rd(TEMP_BASE + i) {
                    Ok(v) if v != 0 && v < 128 => Some(v as f32),
                    _ => None,
                })
                .collect();
            Ok(SuperIoSnapshot { chip: self.chip(), fans, temps })
        }

        /// Rohdump der relevanten Register, nur für die Diagnose.
        pub fn dump(&self) -> String {
            let mut s = format!("Chip {}  Hauptsteuerung(0x13)={:02X}  16bit(0x0C)={:02X}\n", self.chip(), self.rd(FAN_MAIN_CTRL).unwrap_or(0), self.rd(FAN_16BIT_CTRL).unwrap_or(0));
            for i in 0..self.fan_count {
                s += &format!(
                    "Fan{}: tach={:02X}/{:02X} rpm={:?} pwm_ctrl[{:02X}]={:02X} duty[{:02X}]={:02X}\n",
                    i + 1,
                    self.rd(FAN_TACH[i]).unwrap_or(0),
                    self.rd(FAN_TACH_EXT[i]).unwrap_or(0),
                    self.read_rpm(i),
                    FAN_PWM_CTRL[i],
                    self.rd(FAN_PWM_CTRL[i]).unwrap_or(0),
                    FAN_PWM_DUTY[i],
                    self.rd(FAN_PWM_DUTY[i]).unwrap_or(0)
                );
            }
            s
        }
    }
    impl Drop for SuperIo {
        fn drop(&mut self) {
            self.restore_all();
        }
    }
}

#[cfg(target_os = "linux")]
mod imp {
    //! Linux: Lüfter und Temperaturen über die hwmon-Schnittstelle des Kernel-Treibers (it87, nct6775 …).
    //! Lesen geht ohne Root; Schreiben braucht Schreibrechte auf `pwmN` (siehe `scripts/70-lumen.rules`).
    use super::*;
    use std::fs;
    use std::path::{Path, PathBuf};

    /// Untergrenze, damit weder Pumpe noch Lüfter versehentlich stehen bleiben.
    pub const MIN_DUTY_PCT: u8 = 20;
    const MAX_FANS: usize = 8;

    pub struct SuperIo {
        dir: PathBuf,
        name: String,
        fan_count: usize,
        temp_count: usize,
        /// Originalzustand je Kanal (pwm_enable, pwm), gesetzt sobald Lumen einen Kanal übernimmt.
        saved: [Option<(String, String)>; MAX_FANS],
    }

    fn read(p: &Path) -> Option<String> {
        fs::read_to_string(p).ok().map(|s| s.trim().to_string())
    }

    fn is_super_io(name: &str) -> bool {
        name.starts_with("it8") || name.starts_with("nct6") || name.starts_with("nct5") || name.starts_with("w836")
    }

    impl SuperIo {
        pub fn open() -> Result<Self> {
            for e in fs::read_dir("/sys/class/hwmon")?.flatten() {
                let dir = e.path();
                let Some(name) = read(&dir.join("name")).filter(|n| is_super_io(n)) else { continue };
                let fan_count = (1..=MAX_FANS).take_while(|i| dir.join(format!("fan{i}_input")).exists()).count();
                if fan_count == 0 {
                    continue;
                }
                let temp_count = (1..=16).filter(|i| dir.join(format!("temp{i}_input")).exists()).count().min(6);
                return Ok(Self { dir, name, fan_count, temp_count, saved: Default::default() });
            }
            Err(anyhow!("Kein Lüfter-Sensorchip im Kernel gefunden (Modul it87 bzw. nct6775 laden)"))
        }

        pub fn chip(&self) -> String {
            self.name.clone()
        }

        /// Unter Linux ohne Sicherung auf der Festplatte.
        pub fn persist_originals_in(&mut self, _: PathBuf) -> usize {
            0
        }

        pub fn fan_count(&self) -> usize {
            self.fan_count
        }

        fn path(&self, base: &str, i: usize, suffix: &str) -> PathBuf {
            self.dir.join(format!("{base}{}{suffix}", i + 1))
        }

        /// Übernimmt einen Kanal und setzt ein festes Tastverhältnis (min. `MIN_DUTY_PCT`).
        pub fn set_manual(&mut self, i: usize, pct: u8) -> Result<()> {
            let (pwm, enable) = (self.path("pwm", i, ""), self.path("pwm", i, "_enable"));
            if i >= self.fan_count || !pwm.exists() {
                return Err(anyhow!("Lüfterkanal {} nicht steuerbar", i + 1));
            }
            let pct = pct.clamp(MIN_DUTY_PCT, 100) as u32;
            if self.saved[i].is_none() {
                self.saved[i] = Some((read(&enable).unwrap_or_default(), read(&pwm).unwrap_or_default()));
            }
            fs::write(&enable, "1").map_err(|e| anyhow!("{} nicht schreibbar: {e}", enable.display()))?;
            fs::write(&pwm, ((pct * 255 + 50) / 100).min(255).to_string()).map_err(|e| anyhow!("{} nicht schreibbar: {e}", pwm.display()))
        }

        /// Gibt den Kanal an die BIOS-Automatik zurück.
        pub fn restore(&mut self, i: usize) -> bool {
            if let Some((en, duty)) = self.saved.get_mut(i).and_then(|s| s.take()) {
                let _ = fs::write(self.path("pwm", i, ""), duty);
                let _ = fs::write(self.path("pwm", i, "_enable"), en);
            }
            true
        }

        pub fn restore_all(&mut self) {
            for i in 0..MAX_FANS {
                self.restore(i);
            }
        }

        fn read_rpm(&self, i: usize) -> Option<u32> {
            read(&self.path("fan", i, "_input"))?.parse().ok()
        }

        fn read_duty_pct(&self, i: usize) -> Option<u8> {
            let d: u32 = read(&self.path("pwm", i, ""))?.parse().ok()?;
            Some(((d * 100 + 127) / 255).min(100) as u8)
        }

        pub fn snapshot(&self) -> Result<SuperIoSnapshot> {
            let fans = (0..self.fan_count)
                .map(|i| FanReading { index: i, rpm: self.read_rpm(i), duty_pct: self.read_duty_pct(i), manual: self.saved[i].is_some() })
                .collect();
            let temps = (0..self.temp_count)
                .map(|i| {
                    read(&self.path("temp", i, "_input"))
                        .and_then(|v| v.parse::<f32>().ok())
                        .map(|v| v / 1000.0)
                        .filter(|v| *v > 0.0 && *v < 128.0)
                })
                .collect();
            Ok(SuperIoSnapshot { chip: self.chip(), fans, temps })
        }

        /// Rohdump der relevanten Attribute, nur für die Diagnose.
        pub fn dump(&self) -> String {
            let mut s = format!("Chip {} ({})\n", self.name, self.dir.display());
            for i in 0..self.fan_count {
                s += &format!(
                    "Fan{}: rpm={:?} pwm={:?} enable={:?}\n",
                    i + 1,
                    self.read_rpm(i),
                    read(&self.path("pwm", i, "")),
                    read(&self.path("pwm", i, "_enable"))
                );
            }
            s
        }
    }

    impl Drop for SuperIo {
        fn drop(&mut self) {
            self.restore_all();
        }
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
mod imp {
    use super::*;

    pub const MIN_DUTY_PCT: u8 = 20;

    pub struct SuperIo;

    impl SuperIo {
        pub fn open() -> Result<Self> {
            Err(anyhow!("Super-I/O-Zugriff über PawnIO wird nur unter Windows unterstützt"))
        }
        pub fn chip(&self) -> String { String::new() }
        pub fn persist_originals_in(&mut self, _: std::path::PathBuf) -> usize { 0 }
        pub fn fan_count(&self) -> usize { 0 }
        pub fn snapshot(&self) -> Result<SuperIoSnapshot> { Err(anyhow!("nicht unterstützt")) }
        pub fn dump(&self) -> String { String::new() }
        pub fn set_manual(&mut self, _: usize, _: u8) -> Result<()> { Err(anyhow!("nicht unterstützt")) }
        pub fn restore(&mut self, _: usize) -> bool { true }
        pub fn restore_all(&mut self) {}
    }
}

pub use imp::{SuperIo, MIN_DUTY_PCT};
