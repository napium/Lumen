//! Erkennt, ob ein Player (z. B. Spotify.exe) gerade Ton ausgibt (WASAPI-Session-Peakmeter, wie pycaw).

use anyhow::Result;
#[cfg(windows)]
use windows::core::{Interface, PWSTR};
#[cfg(windows)]
use windows::Win32::Foundation::CloseHandle;
#[cfg(windows)]
use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;
#[cfg(windows)]
use windows::Win32::Media::Audio::{eMultimedia, eRender, IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator, MMDeviceEnumerator};
#[cfg(windows)]
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED};
#[cfg(windows)]
use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};

#[cfg(windows)]
fn process_name(pid: u32) -> Option<String> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 520];
        let mut len = buf.len() as u32;
        let r = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len);
        let _ = CloseHandle(h);
        r.ok()?;
        let path = String::from_utf16_lossy(&buf[..len as usize]);
        path.rsplit('\\').next().map(str::to_owned)
    }
}

#[cfg(windows)]
pub fn player_active(name: &str) -> Result<bool> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED); // false, wenn der Thread schon initialisiert ist
        let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let dev = en.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
        let mgr: IAudioSessionManager2 = dev.Activate(CLSCTX_ALL, None)?;
        let sessions = mgr.GetSessionEnumerator()?;
        for i in 0..sessions.GetCount()? {
            let ctl = sessions.GetSession(i)?;
            let pid = ctl.cast::<IAudioSessionControl2>()?.GetProcessId()?;
            if pid == 0 || !process_name(pid).is_some_and(|n| n.eq_ignore_ascii_case(name)) {
                continue;
            }
            if ctl.cast::<IAudioMeterInformation>()?.GetPeakValue()? > 0.001 {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

#[cfg(not(windows))]
pub fn player_active(_name: &str) -> Result<bool> {
    let out = std::process::Command::new("playerctl").arg("status").output();
    Ok(out.is_ok_and(|o| String::from_utf8_lossy(&o.stdout).trim().eq_ignore_ascii_case("Playing")))
}
