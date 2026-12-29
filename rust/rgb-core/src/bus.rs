//! Systemweite Sperre für SMBus und ISA-Bus, die auch andere Hardware-Tools verwenden
//! (`Global\Access_SMBUS.HTP.Method`, `Global\Access_ISABUS.HTP.Method`).

use anyhow::{anyhow, Result};
use std::ffi::c_void;

extern "system" {
    fn CreateMutexW(attrs: *mut c_void, initial: i32, name: *const u16) -> *mut c_void;
    fn WaitForSingleObject(h: *mut c_void, ms: u32) -> u32;
    fn ReleaseMutex(h: *mut c_void) -> i32;
    fn CloseHandle(h: *mut c_void) -> i32;
}

const WAIT_OBJECT_0: u32 = 0;
const WAIT_ABANDONED: u32 = 0x80;
const LOCK_TIMEOUT_MS: u32 = 2000;
/// HRESULT zu `ERROR_BUSY`: Der Bus führt gerade eine fremde Übertragung aus.
const HR_BUSY: i32 = 0x8007_00AAu32 as i32;
const BUSY_ATTEMPTS: u32 = 10;

pub(crate) struct BusMutex(*mut c_void);

// Ein Mutex-Handle ist nicht an den erzeugenden Thread gebunden, nur der Besitz (siehe `BusGuard`).
unsafe impl Send for BusMutex {}

/// Hält die Sperre bis zum Ende des Blocks. Windows-Mutexe sind rekursiv: Eine Folge zusammengehöriger
/// Zugriffe darf außen sperren, während die einzelnen Zugriffe innen erneut sperren.
pub(crate) struct BusGuard<'a>(&'a BusMutex);

impl BusMutex {
    pub fn new(name: &str) -> Result<Self> {
        let wide: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
        let handle = unsafe { CreateMutexW(std::ptr::null_mut(), 0, wide.as_ptr()) };
        if handle.is_null() {
            return Err(anyhow!("Bus-Sperre {name} nicht verfügbar"));
        }
        Ok(Self(handle))
    }

    /// Ohne Sperre darf nicht auf den Bus zugegriffen werden, daher ein Fehler statt `false`.
    pub fn lock(&self) -> Result<BusGuard<'_>> {
        self.lock_for(LOCK_TIMEOUT_MS)
    }

    fn lock_for(&self, ms: u32) -> Result<BusGuard<'_>> {
        match unsafe { WaitForSingleObject(self.0, ms) } {
            WAIT_OBJECT_0 | WAIT_ABANDONED => Ok(BusGuard(self)),
            _ => Err(anyhow!("Bus belegt: Sperre wird von einem anderen Programm gehalten")),
        }
    }
}

impl Drop for BusMutex {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}

impl Drop for BusGuard<'_> {
    fn drop(&mut self) {
        unsafe { ReleaseMutex((self.0).0) };
    }
}

/// Wiederholt eine PawnIO-Übertragung kurz, solange der Bus „belegt“ meldet (dann lief sie noch nicht).
pub(crate) fn retry_while_busy(mut transfer: impl FnMut() -> Result<i32>) -> Result<i32> {
    let mut hr = transfer()?;
    for _ in 1..BUSY_ATTEMPTS {
        if hr != HR_BUSY {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(3));
        hr = transfer()?;
    }
    Ok(hr)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_access_while_the_bus_is_locked_elsewhere() {
        let name = format!("Local\\lumen-test-{}", std::process::id());
        let mutex = BusMutex::new(&name).unwrap();
        let _held = mutex.lock().unwrap();
        let _nested = mutex.lock().unwrap();
        std::thread::spawn(move || assert!(BusMutex::new(&name).unwrap().lock_for(10).is_err()))
            .join()
            .unwrap();
    }

    #[test]
    fn retries_only_busy_transfers_and_gives_up() {
        let mut results = [HR_BUSY, HR_BUSY, 0].into_iter();
        assert_eq!(retry_while_busy(|| Ok(results.next().unwrap())).unwrap(), 0);
        let mut calls = 0;
        let hr = retry_while_busy(|| {
            calls += 1;
            Ok(HR_BUSY)
        });
        assert_eq!((hr.unwrap(), calls), (HR_BUSY, BUSY_ATTEMPTS));
    }
}
