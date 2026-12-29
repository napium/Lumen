//! Zugangs-Token werden verschlüsselt gespeichert. Unter Windows per DPAPI, gebunden an das
//! Benutzerkonto: Auf einem anderen PC oder Konto lassen sie sich nicht entschlüsseln.

const PREFIX: &str = "dpapi:";

/// Leere und bereits geschützte Werte bleiben unverändert.
pub fn protect(secret: &str) -> anyhow::Result<String> {
    if secret.is_empty() || is_protected(secret) || !cfg!(windows) {
        return Ok(secret.to_string());
    }
    let data = dpapi::protect(secret.as_bytes())?;
    Ok(PREFIX.chars().chain(data.iter().flat_map(|b| format!("{b:02x}").chars().collect::<Vec<_>>())).collect())
}

pub fn is_protected(value: &str) -> bool {
    value.starts_with(PREFIX)
}

/// `None`, wenn der Wert nicht entschlüsselt werden kann.
pub fn unprotect(value: &str) -> Option<String> {
    let Some(hex) = value.strip_prefix(PREFIX) else {
        return Some(value.to_string());
    };
    let data = hex
        .as_bytes()
        .chunks(2)
        .map(|c| std::str::from_utf8(c).ok().filter(|c| c.len() == 2).and_then(|c| u8::from_str_radix(c, 16).ok()))
        .collect::<Option<Vec<u8>>>()?;
    String::from_utf8(dpapi::unprotect(&data).ok()?).ok()
}

#[cfg(windows)]
mod dpapi {
    use std::ffi::c_void;
    use std::ptr::{null, null_mut};

    const UI_FORBIDDEN: u32 = 0x1;

    #[repr(C)]
    struct Blob {
        len: u32,
        data: *mut u8,
    }

    #[link(name = "crypt32")]
    extern "system" {
        fn CryptProtectData(input: *const Blob, descr: *const u16, entropy: *const Blob, reserved: *const c_void, prompt: *const c_void, flags: u32, out: *mut Blob) -> i32;
        fn CryptUnprotectData(input: *const Blob, descr: *mut *mut u16, entropy: *const Blob, reserved: *const c_void, prompt: *const c_void, flags: u32, out: *mut Blob) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn LocalFree(mem: *mut c_void) -> *mut c_void;
    }

    fn run(data: &[u8], call: impl FnOnce(&Blob, &mut Blob) -> i32) -> anyhow::Result<Vec<u8>> {
        let input = Blob { len: u32::try_from(data.len())?, data: data.as_ptr().cast_mut() };
        let mut out = Blob { len: 0, data: null_mut() };
        if call(&input, &mut out) == 0 {
            anyhow::bail!("Windows-Datenschutz (DPAPI): {}", std::io::Error::last_os_error());
        }
        // Windows hat den Puffer angelegt; er wird nach dem Kopieren freigegeben
        let result = unsafe { std::slice::from_raw_parts(out.data, out.len as usize) }.to_vec();
        unsafe { LocalFree(out.data.cast()) };
        Ok(result)
    }

    pub fn protect(data: &[u8]) -> anyhow::Result<Vec<u8>> {
        run(data, |input, out| unsafe { CryptProtectData(input, null(), null(), null(), null(), UI_FORBIDDEN, out) })
    }

    pub fn unprotect(data: &[u8]) -> anyhow::Result<Vec<u8>> {
        run(data, |input, out| unsafe { CryptUnprotectData(input, null_mut(), null(), null(), null(), UI_FORBIDDEN, out) })
    }
}

#[cfg(not(windows))]
mod dpapi {
    pub fn protect(_: &[u8]) -> anyhow::Result<Vec<u8>> {
        anyhow::bail!("nur unter Windows")
    }

    pub fn unprotect(_: &[u8]) -> anyhow::Result<Vec<u8>> {
        anyhow::bail!("nur unter Windows")
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_passthrough() {
        let sealed = protect("geheim-ä").unwrap();
        assert!(is_protected(&sealed) && !sealed.contains("geheim"));
        assert_eq!(unprotect(&sealed).as_deref(), Some("geheim-ä"));
        assert_eq!(protect(&sealed).unwrap(), sealed);
        assert_eq!(protect("").unwrap(), "");
        assert_eq!(unprotect("alter-klartext").as_deref(), Some("alter-klartext"));
        assert_eq!(unprotect("dpapi:00ff"), None);
    }
}
