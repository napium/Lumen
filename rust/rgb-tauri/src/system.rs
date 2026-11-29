use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;

pub struct SystemState {
    pub locked: AtomicBool,
    pub display_off: AtomicBool,
    pub suspended: AtomicBool,
    pub reconnect_epoch: AtomicU32,
}

impl SystemState {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            locked: AtomicBool::new(false),
            display_off: AtomicBool::new(false),
            suspended: AtomicBool::new(false),
            reconnect_epoch: AtomicU32::new(0),
        })
    }

    pub fn is_stealth(&self) -> bool {
        self.locked.load(Ordering::Relaxed)
            || self.display_off.load(Ordering::Relaxed)
            || self.suspended.load(Ordering::Relaxed)
    }
}

#[cfg(windows)]
mod imp {
    use super::*;
    use crate::logger;
    use std::ffi::c_void;

    const WM_POWERBROADCAST: u32 = 0x0218;
    const WM_WTSSESSION_CHANGE: u32 = 0x02B1;
    const PBT_APMSUSPEND: usize = 0x0004;
    const PBT_APMRESUMESUSPEND: usize = 0x0007;
    const PBT_APMRESUMEAUTOMATIC: usize = 0x0012;
    const PBT_POWERSETTINGCHANGE: usize = 0x8013;
    const WTS_SESSION_LOCK: usize = 0x7;
    const WTS_SESSION_UNLOCK: usize = 0x8;
    const NOTIFY_FOR_THIS_SESSION: u32 = 0;
    const TH32CS_SNAPPROCESS: u32 = 0x0000_0002;

    #[repr(C)]
    struct Guid {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }

    // GUID_CONSOLE_DISPLAY_STATE: {6fe69556-704a-47a0-8f24-c28d936fda47}
    const GUID_CONSOLE_DISPLAY_STATE: Guid = Guid {
        data1: 0x6fe6_9556,
        data2: 0x704a,
        data3: 0x47a0,
        data4: [0x8f, 0x24, 0xc2, 0x8d, 0x93, 0x6f, 0xda, 0x47],
    };

    #[repr(C)]
    struct PowerBroadcastSetting {
        power_setting: Guid,
        data_length: u32,
        data: [u8; 4],
    }

    #[repr(C)]
    struct WndClassW {
        style: u32,
        lpfn_wnd_proc: unsafe extern "system" fn(*mut c_void, u32, usize, isize) -> isize,
        cb_cls_extra: i32,
        cb_wnd_extra: i32,
        h_instance: *mut c_void,
        h_icon: *mut c_void,
        h_cursor: *mut c_void,
        hbr_background: *mut c_void,
        lpsz_menu_name: *const u16,
        lpsz_class_name: *const u16,
    }

    #[repr(C)]
    struct Msg {
        hwnd: *mut c_void,
        message: u32,
        w_param: usize,
        l_param: isize,
        time: u32,
        pt_x: i32,
        pt_y: i32,
    }

    #[repr(C)]
    struct SystemTime {
        year: u16,
        month: u16,
        day_of_week: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        ms: u16,
    }

    #[repr(C)]
    struct ProcessEntry32W {
        dw_size: u32,
        cnt_usage: u32,
        th32_process_id: u32,
        th32_default_heap_id: usize,
        th32_module_id: u32,
        cnt_threads: u32,
        th32_parent_process_id: u32,
        pc_pri_class_base: i32,
        dw_flags: u32,
        sz_exe_file: [u16; 260],
    }

    #[link(name = "user32")]
    extern "system" {
        fn RegisterClassW(wc: *const WndClassW) -> u16;
        fn CreateWindowExW(
            ex_style: u32, cls: *const u16, title: *const u16, style: u32,
            x: i32, y: i32, w: i32, h: i32, parent: *mut c_void, menu: *mut c_void,
            inst: *mut c_void, param: *mut c_void,
        ) -> *mut c_void;
        fn DefWindowProcW(hwnd: *mut c_void, msg: u32, wp: usize, lp: isize) -> isize;
        fn GetMessageW(msg: *mut Msg, hwnd: *mut c_void, min: u32, max: u32) -> i32;
        fn TranslateMessage(msg: *const Msg) -> i32;
        fn DispatchMessageW(msg: *const Msg) -> isize;
        fn RegisterPowerSettingNotification(h_recipient: *mut c_void, guid: *const Guid, flags: u32) -> *mut c_void;
        fn SetWindowLongPtrW(hwnd: *mut c_void, idx: i32, val: isize) -> isize;
        fn GetWindowLongPtrW(hwnd: *mut c_void, idx: i32) -> isize;
    }

    #[link(name = "wtsapi32")]
    extern "system" {
        fn WTSRegisterSessionNotification(hwnd: *mut c_void, flags: u32) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetModuleHandleW(name: *const u16) -> *mut c_void;
        fn GetLocalTime(st: *mut SystemTime);
        fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> *mut c_void;
        fn Process32FirstW(snap: *mut c_void, pe: *mut ProcessEntry32W) -> i32;
        fn Process32NextW(snap: *mut c_void, pe: *mut ProcessEntry32W) -> i32;
        fn CloseHandle(h: *mut c_void) -> i32;
    }

    unsafe extern "system" fn wnd_proc(hwnd: *mut c_void, msg: u32, wp: usize, lp: isize) -> isize {
        static SEEN_DISPLAY_ON: AtomicBool = AtomicBool::new(false);
        let ptr = GetWindowLongPtrW(hwnd, -21 /* GWLP_USERDATA */) as *const SystemState;
        if !ptr.is_null() {
            let st = &*ptr;
            match msg {
                WM_WTSSESSION_CHANGE => {
                    if wp == WTS_SESSION_LOCK {
                        st.locked.store(true, Ordering::Relaxed);
                        logger::info("Windows-Sitzung gesperrt -> Stealth");
                    } else if wp == WTS_SESSION_UNLOCK {
                        st.locked.store(false, Ordering::Relaxed);
                        st.reconnect_epoch.fetch_add(1, Ordering::Relaxed);
                        logger::info("Windows-Sitzung entsperrt -> Aktiv");
                    }
                }
                WM_POWERBROADCAST => match wp {
                    PBT_APMSUSPEND => {
                        st.suspended.store(true, Ordering::Relaxed);
                        logger::info("System wechselt in Energiesparmodus");
                    }
                    PBT_APMRESUMESUSPEND | PBT_APMRESUMEAUTOMATIC => {
                        st.suspended.store(false, Ordering::Relaxed);
                        st.reconnect_epoch.fetch_add(1, Ordering::Relaxed);
                        logger::info("System aufgewacht -> Treiber werden neu verbunden");
                    }
                    PBT_POWERSETTINGCHANGE if lp != 0 => {
                        let pbs = &*(lp as *const PowerBroadcastSetting);
                        if pbs.power_setting.data1 == GUID_CONSOLE_DISPLAY_STATE.data1 && pbs.data_length >= 1 {
                            let val = pbs.data[0];
                            if val == 1 {
                                SEEN_DISPLAY_ON.store(true, Ordering::Relaxed);
                                if st.display_off.swap(false, Ordering::Relaxed) {
                                    logger::info("Monitor wieder aktiv");
                                }
                            } else if val == 0
                                && SEEN_DISPLAY_ON.load(Ordering::Relaxed)
                                && !st.display_off.swap(true, Ordering::Relaxed)
                            {
                                logger::info("Monitor-Standby erkannt");
                            }
                        }
                    }
                    _ => {}
                },
                _ => {}
            }
        }
        DefWindowProcW(hwnd, msg, wp, lp)
    }

    pub fn start_power_monitor(sys: Arc<SystemState>) {
        std::thread::Builder::new()
            .name("rgb-power-monitor".into())
            .spawn(move || unsafe {
                let cls: Vec<u16> = "SpectraSyncPowerMsg\0".encode_utf16().collect();
                let hinst = GetModuleHandleW(std::ptr::null());
                let wc = WndClassW {
                    style: 0,
                    lpfn_wnd_proc: wnd_proc,
                    cb_cls_extra: 0,
                    cb_wnd_extra: 0,
                    h_instance: hinst,
                    h_icon: std::ptr::null_mut(),
                    h_cursor: std::ptr::null_mut(),
                    hbr_background: std::ptr::null_mut(),
                    lpsz_menu_name: std::ptr::null(),
                    lpsz_class_name: cls.as_ptr(),
                };
                RegisterClassW(&wc);
                let hwnd = CreateWindowExW(
                    0,
                    cls.as_ptr(),
                    cls.as_ptr(),
                    0,
                    0, 0, 0, 0,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    hinst,
                    std::ptr::null_mut(),
                );
                if hwnd.is_null() {
                    return;
                }
                let raw_sys = Arc::into_raw(sys);
                SetWindowLongPtrW(hwnd, -21, raw_sys as isize);
                WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION);
                RegisterPowerSettingNotification(hwnd, &GUID_CONSOLE_DISPLAY_STATE, 0);

                let mut m: Msg = std::mem::zeroed();
                while GetMessageW(&mut m, hwnd, 0, 0) > 0 {
                    TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
            })
            .ok();
    }

    pub fn running_processes() -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        unsafe {
            let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snap.is_null() || snap == -1isize as *mut c_void {
                return out;
            }
            let mut pe: ProcessEntry32W = std::mem::zeroed();
            pe.dw_size = std::mem::size_of::<ProcessEntry32W>() as u32;
            if Process32FirstW(snap, &mut pe) != 0 {
                loop {
                    let end = pe.sz_exe_file.iter().position(|&c| c == 0).unwrap_or(pe.sz_exe_file.len());
                    let name = String::from_utf16_lossy(&pe.sz_exe_file[..end]).to_ascii_lowercase();
                    if !name.is_empty() {
                        out.insert(name);
                    }
                    if Process32NextW(snap, &mut pe) == 0 {
                        break;
                    }
                }
            }
            CloseHandle(snap);
        }
        out
    }

    pub fn local_minutes_of_day() -> u16 {
        unsafe {
            let mut st: SystemTime = std::mem::zeroed();
            GetLocalTime(&mut st);
            st.hour * 60 + st.minute
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;

    pub fn start_power_monitor(_sys: Arc<SystemState>) {}

    pub fn running_processes() -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        #[cfg(target_os = "linux")]
        if let Ok(entries) = std::fs::read_dir("/proc") {
            for e in entries.flatten() {
                if let Ok(comm) = std::fs::read_to_string(e.path().join("comm")) {
                    let s = comm.trim().to_ascii_lowercase();
                    if !s.is_empty() {
                        out.insert(s);
                    }
                }
            }
        }
        #[cfg(target_os = "macos")]
        if let Ok(o) = std::process::Command::new("ps").args(["-eo", "comm="]).output() {
            for line in String::from_utf8_lossy(&o.stdout).lines() {
                if let Some(name) = line.trim().rsplit('/').next() {
                    let s = name.to_ascii_lowercase();
                    if !s.is_empty() {
                        out.insert(s);
                    }
                }
            }
        }
        out
    }

    pub fn local_minutes_of_day() -> u16 {
        let out = std::process::Command::new("date").arg("+%H:%M").output();
        if let Ok(o) = out {
            let s = String::from_utf8_lossy(&o.stdout);
            let mut parts = s.trim().split(':');
            if let (Some(h), Some(m)) = (parts.next().and_then(|v| v.parse::<u16>().ok()), parts.next().and_then(|v| v.parse::<u16>().ok())) {
                return h * 60 + m;
            }
        }
        720
    }
}

pub use imp::{local_minutes_of_day, running_processes, start_power_monitor};
