#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod engine;
mod state;

use engine::{DeviceMeta, Engine, HardwareApplyReport, PreviewPacket, TelemetrySnapshot};
use state::{EffectConfig, HardwareSettings, Profile, ProfileStore};
use std::collections::BTreeMap;
#[cfg(windows)]
use std::os::windows::process::CommandExt;
#[cfg(windows)]
use std::process::Command;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;
use tauri::ipc::Channel;
use tauri::menu::{MenuBuilder, MenuItemBuilder};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};

struct AppHandleState {
    engine: Arc<Engine>,
}

#[tauri::command]
fn get_devices(state: State<'_, AppHandleState>) -> Vec<DeviceMeta> {
    state.engine.devices_snapshot()
}

#[tauri::command]
fn get_store(state: State<'_, AppHandleState>) -> ProfileStore {
    state.engine.store.read().unwrap().clone()
}

#[tauri::command]
fn get_telemetry(state: State<'_, AppHandleState>) -> TelemetrySnapshot {
    state.engine.telemetry()
}

#[tauri::command]
fn set_global_effect(state: State<'_, AppHandleState>, effect: EffectConfig) -> Result<ProfileStore, String> {
    {
        let mut st = state.engine.store.write().unwrap();
        st.active_mut().global = effect;
    }
    state.engine.persist().map_err(|e| e.to_string())?;
    Ok(state.engine.store.read().unwrap().clone())
}

#[tauri::command]
fn set_group_effect(state: State<'_, AppHandleState>, group: String, effect: EffectConfig) -> Result<ProfileStore, String> {
    {
        let mut st = state.engine.store.write().unwrap();
        st.active_mut().groups.insert(group, effect);
    }
    state.engine.persist().map_err(|e| e.to_string())?;
    Ok(state.engine.store.read().unwrap().clone())
}

#[tauri::command]
fn set_device_settings(
    state: State<'_, AppHandleState>,
    device_id: String,
    enabled: Option<bool>,
    brightness: Option<u8>,
    group: Option<String>,
    override_effect: Option<Option<EffectConfig>>,
    canvas_pos: Option<[f32; 2]>,
) -> Result<ProfileStore, String> {
    {
        let mut st = state.engine.store.write().unwrap();
        let dev = st.active_mut().devices.entry(device_id).or_default();
        if let Some(v) = enabled {
            dev.enabled = v;
        }
        if let Some(v) = brightness {
            dev.brightness = v;
        }
        if let Some(v) = group {
            dev.group = v;
        }
        if let Some(v) = override_effect {
            dev.override_effect = v;
        }
        if let Some(v) = canvas_pos {
            dev.canvas_pos = Some(v);
        }
    }
    state.engine.persist().map_err(|e| e.to_string())?;
    Ok(state.engine.store.read().unwrap().clone())
}

#[tauri::command]
fn set_led_colors(
    state: State<'_, AppHandleState>,
    device_id: String,
    indices: Vec<usize>,
    color: Option<String>,
) -> Result<ProfileStore, String> {
    {
        let mut st = state.engine.store.write().unwrap();
        let dev = st.active_mut().devices.entry(device_id).or_default();
        for idx in indices {
            match &color {
                Some(hex) => {
                    dev.led_overrides.insert(idx, hex.clone());
                }
                None => {
                    dev.led_overrides.remove(&idx);
                }
            }
        }
    }
    state.engine.persist().map_err(|e| e.to_string())?;
    Ok(state.engine.store.read().unwrap().clone())
}

#[tauri::command]
fn clear_all_led_overrides(state: State<'_, AppHandleState>, device_id: Option<String>) -> Result<ProfileStore, String> {
    {
        let mut st = state.engine.store.write().unwrap();
        let active = st.active_mut();
        if let Some(id) = device_id {
            if let Some(d) = active.devices.get_mut(&id) {
                d.led_overrides.clear();
            }
        } else {
            for d in active.devices.values_mut() {
                d.led_overrides.clear();
            }
        }
    }
    state.engine.persist().map_err(|e| e.to_string())?;
    Ok(state.engine.store.read().unwrap().clone())
}

#[tauri::command]
fn set_audio_settings(
    state: State<'_, AppHandleState>,
    auto_audio: bool,
    player: String,
    stop_delay: f32,
) -> Result<ProfileStore, String> {
    {
        let mut st = state.engine.store.write().unwrap();
        let active = st.active_mut();
        active.auto_audio = auto_audio;
        active.player = player;
        active.stop_delay = stop_delay;
    }
    state.engine.persist().map_err(|e| e.to_string())?;
    Ok(state.engine.store.read().unwrap().clone())
}

#[tauri::command]
fn switch_profile(state: State<'_, AppHandleState>, name: String) -> Result<ProfileStore, String> {
    {
        let mut st = state.engine.store.write().unwrap();
        if !st.profiles.iter().any(|p| p.name == name) {
            return Err(format!("Profil '{name}' nicht gefunden"));
        }
        st.active_profile = name;
    }
    state.engine.persist().map_err(|e| e.to_string())?;
    Ok(state.engine.store.read().unwrap().clone())
}

#[tauri::command]
fn save_profile_as(state: State<'_, AppHandleState>, name: String) -> Result<ProfileStore, String> {
    let name = name.trim().to_string();
    if name.is_empty() {
        return Err("Profilname darf nicht leer sein".into());
    }
    {
        let mut st = state.engine.store.write().unwrap();
        let mut copy: Profile = st.active().clone();
        copy.name = name.clone();
        if let Some(existing) = st.profiles.iter_mut().find(|p| p.name == name) {
            *existing = copy;
        } else {
            st.profiles.push(copy);
        }
        st.active_profile = name;
    }
    state.engine.persist().map_err(|e| e.to_string())?;
    Ok(state.engine.store.read().unwrap().clone())
}

#[tauri::command]
fn set_swatches(state: State<'_, AppHandleState>, swatches: Vec<String>) -> Result<ProfileStore, String> {
    {
        let mut st = state.engine.store.write().unwrap();
        st.active_mut().swatches = swatches;
    }
    state.engine.persist().map_err(|e| e.to_string())?;
    Ok(state.engine.store.read().unwrap().clone())
}

#[tauri::command]
fn reset_canvas_layout(state: State<'_, AppHandleState>) -> Result<ProfileStore, String> {
    {
        let mut st = state.engine.store.write().unwrap();
        for d in st.active_mut().devices.values_mut() {
            d.canvas_pos = None;
        }
    }
    state.engine.persist().map_err(|e| e.to_string())?;
    Ok(state.engine.store.read().unwrap().clone())
}

#[tauri::command]
fn set_hardware_settings(state: State<'_, AppHandleState>, hardware: HardwareSettings) -> Result<ProfileStore, String> {
    {
        let mut st = state.engine.store.write().unwrap();
        st.hardware = hardware;
    }
    state.engine.persist().map_err(|e| e.to_string())?;
    Ok(state.engine.store.read().unwrap().clone())
}

#[tauri::command]
async fn apply_hardware_now(state: State<'_, AppHandleState>) -> Result<HardwareApplyReport, String> {
    let eng = state.engine.clone();
    tauri::async_runtime::spawn_blocking(move || eng.apply_hardware_now())
        .await
        .map_err(|e| e.to_string())
}

#[cfg(windows)]
const TASK_NAME: &str = "RGB Daemon";

#[cfg(windows)]
fn run_ps(script: &str) -> Result<String, String> {
    let out = Command::new("powershell")
        .args(["-NoProfile", "-Command", script])
        .creation_flags(0x0800_0000)
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if err.is_empty() { "PowerShell-Aufruf fehlgeschlagen".into() } else { err });
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

#[cfg(windows)]
#[tauri::command]
fn get_autostart() -> bool {
    let script = format!(
        "$t = Get-ScheduledTask -TaskName '{TASK_NAME}' -ErrorAction SilentlyContinue; if ($t -and $t.Settings.Enabled) {{ 'true' }} else {{ 'false' }}"
    );
    run_ps(&script).is_ok_and(|s| s.eq_ignore_ascii_case("true"))
}

#[cfg(windows)]
#[tauri::command]
fn set_autostart(enabled: bool) -> Result<bool, String> {
    if enabled {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let exe_str = exe.display().to_string().replace('\'', "''");
        let work_dir = rgb_core::config::config_path()
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .map(|p| p.to_path_buf())
            .or_else(|| exe.parent().map(|p| p.to_path_buf()))
            .unwrap_or_default();
        let dir_str = work_dir.display().to_string().replace('\'', "''");
        let script = format!(
            "$t = Get-ScheduledTask -TaskName '{TASK_NAME}' -ErrorAction SilentlyContinue; \
             $a = New-ScheduledTaskAction -Execute '{exe_str}' -Argument '--minimized' -WorkingDirectory '{dir_str}'; \
             if ($t) {{ \
               Set-ScheduledTask -TaskName '{TASK_NAME}' -Action $a | Out-Null; \
               Enable-ScheduledTask -TaskName '{TASK_NAME}' | Out-Null \
             }} else {{ \
               $tr = New-ScheduledTaskTrigger -AtLogOn; \
               $pr = New-ScheduledTaskPrincipal -UserId $env:USERNAME -LogonType Interactive -RunLevel Highest; \
               Register-ScheduledTask -TaskName '{TASK_NAME}' -Action $a -Trigger $tr -Principal $pr -Force | Out-Null \
             }}"
        );
        run_ps(&script)?;
    } else {
        let script = format!(
            "$t = Get-ScheduledTask -TaskName '{TASK_NAME}' -ErrorAction SilentlyContinue; \
             if ($t) {{ Disable-ScheduledTask -TaskName '{TASK_NAME}' | Out-Null }}"
        );
        run_ps(&script)?;
    }
    Ok(get_autostart())
}

#[cfg(target_os = "linux")]
fn linux_desktop_path() -> Option<std::path::PathBuf> {
    std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config/autostart/spectrasync.desktop"))
}

#[cfg(target_os = "linux")]
#[tauri::command]
fn get_autostart() -> bool {
    linux_desktop_path().is_some_and(|p| p.exists())
}

#[cfg(target_os = "linux")]
#[tauri::command]
fn set_autostart(enabled: bool) -> Result<bool, String> {
    let path = linux_desktop_path().ok_or_else(|| "HOME nicht gesetzt".to_string())?;
    if enabled {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let exe = std::env::var("APPIMAGE")
            .ok()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default());
        let entry = format!(
            "[Desktop Entry]\nType=Application\nName=SpectraSync\nExec=\"{exe}\" --minimized\nX-GNOME-Autostart-enabled=true\n"
        );
        std::fs::write(&path, entry).map_err(|e| e.to_string())?;
    } else if path.exists() {
        std::fs::remove_file(&path).map_err(|e| e.to_string())?;
    }
    Ok(get_autostart())
}

#[cfg(all(not(windows), not(target_os = "linux")))]
#[tauri::command]
fn get_autostart() -> bool { false }

#[cfg(all(not(windows), not(target_os = "linux")))]
#[tauri::command]
fn set_autostart(_enabled: bool) -> Result<bool, String> { Ok(false) }

#[tauri::command]
fn start_preview_stream(state: State<'_, AppHandleState>, channel: Channel<PreviewPacket>) {
    let eng = state.engine.clone();
    std::thread::Builder::new()
        .name("rgb-preview-stream".into())
        .spawn(move || {
            while !eng.stop.load(Ordering::Relaxed) {
                if eng.ui_visible.load(Ordering::Relaxed) {
                    let pkt = eng.preview_packet();
                    if channel.send(pkt).is_err() {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(33));
                } else {
                    // Streaming pausieren, solange Fenster versteckt/minimiert ist
                    std::thread::sleep(Duration::from_millis(200));
                }
            }
        })
        .ok();
}

fn show_main_window(app: &AppHandle, eng: &Engine) {
    eng.ui_visible.store(true, Ordering::Relaxed);
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
    }
}

fn build_tray(app: &AppHandle, eng: Arc<Engine>) -> tauri::Result<()> {
    let profiles: Vec<String> = eng.store.read().unwrap().profiles.iter().map(|p| p.name.clone()).collect();
    let mut id_map: BTreeMap<String, String> = BTreeMap::new();

    let mut menu_builder = MenuBuilder::new(app);
    let open_item = MenuItemBuilder::with_id("open", "Öffnen").build(app)?;
    menu_builder = menu_builder.item(&open_item).separator();

    for (i, pname) in profiles.iter().enumerate() {
        let mid = format!("profile:{i}");
        id_map.insert(mid.clone(), pname.clone());
        let item = MenuItemBuilder::with_id(mid, format!("Profil: {pname}")).build(app)?;
        menu_builder = menu_builder.item(&item);
    }

    let quit_item = MenuItemBuilder::with_id("quit", "Beenden").build(app)?;
    let menu = menu_builder.separator().item(&quit_item).build()?;

    let mut builder = TrayIconBuilder::new()
        .menu(&menu)
        .tooltip("SpectraSync");

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    let eng_menu = eng.clone();
    let eng_click = eng;
    builder
        .on_menu_event(move |app, ev| {
            let id = ev.id().as_ref();
            if id == "open" {
                show_main_window(app, &eng_menu);
            } else if id == "quit" {
                eng_menu.shutdown();
                app.exit(0);
            } else if let Some(pname) = id_map.get(id) {
                {
                    let mut st = eng_menu.store.write().unwrap();
                    st.active_profile = pname.clone();
                }
                let _ = eng_menu.persist();
                let _ = app.emit("store-updated", ());
            }
        })
        .on_tray_icon_event(move |tray, ev| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            }
            | TrayIconEvent::DoubleClick {
                button: MouseButton::Left,
                ..
            } = ev
            {
                show_main_window(tray.app_handle(), &eng_click);
            }
        })
        .build(app)?;
    Ok(())
}

fn main() {
    let start_minimized = std::env::args().any(|a| a == "--minimized");
    let engine = Engine::start();
    if start_minimized {
        engine.ui_visible.store(false, Ordering::Relaxed);
    }
    let eng_setup = engine.clone();
    let eng_events = engine.clone();

    tauri::Builder::default()
        .manage(AppHandleState { engine })
        .setup(move |app| {
            build_tray(app.handle(), eng_setup.clone())?;
            if start_minimized {
                if let Some(win) = app.get_webview_window("main") {
                    let _ = win.hide();
                }
            }
            Ok(())
        })
        .on_window_event(move |window, event| {
            match event {
                WindowEvent::CloseRequested { api, .. } => {
                    api.prevent_close();
                    let _ = window.hide();
                    eng_events.ui_visible.store(false, Ordering::Relaxed);
                }
                WindowEvent::Resized(_) => {
                    if let Ok(min) = window.is_minimized() {
                        eng_events.ui_visible.store(!min, Ordering::Relaxed);
                    }
                }
                _ => {}
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_devices,
            get_store,
            get_telemetry,
            set_global_effect,
            set_group_effect,
            set_device_settings,
            set_led_colors,
            clear_all_led_overrides,
            set_audio_settings,
            switch_profile,
            save_profile_as,
            set_swatches,
            reset_canvas_layout,
            set_hardware_settings,
            apply_hardware_now,
            get_autostart,
            set_autostart,
            start_preview_stream,
        ])
        .run(tauri::generate_context!())
        .expect("Fehler beim Starten von Tauri");
}
