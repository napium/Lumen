#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod api;
mod chroma;
mod cs2gsi;
mod engine;
mod forge;
mod gamesense;
mod logger;
mod minihttp;
mod nanoleaf;
mod openrgb;
mod plugins;
#[cfg(windows)]
mod relocate;
mod remote;
mod saver;
mod secrets;
mod send_filter;
mod smarthome;
mod smarthome_slow;
mod state;
mod system;

use engine::{DeviceMeta, DiagnosticsReport, Engine, HardwareApplyReport, HardwareDeviceResult, HardwareDiscoveryReport, PreviewPacket, TelemetrySnapshot};
use forge::{DiscoveredHid, ForgePlan};
use openrgb::OpenRgbDeviceInfo;
use plugins::PluginInfo;
use rgb_core::AioTelemetry;
use smarthome::HaLightInfo;
use state::{
    export_card_specs, AutomationSettings, BoardFanSettings, CoolingSettings, EffectConfig, HardwareSettings,
    ModuleConfig, NanoleafDeviceConfig, NanoleafSettings, PluginsSettings, Profile, ProfileStore,
    sanitize_anchor, SmartHomeSettings, UpdateSettings, WindowBounds,
};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
#[cfg(windows)]
use std::os::windows::process::CommandExt;
#[cfg(windows)]
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use rgb_core::sync::Mutex;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::ipc::Channel;
use tauri::menu::{CheckMenuItemBuilder, Menu, MenuBuilder, MenuItemBuilder};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri_plugin_updater::UpdaterExt;
use tauri::{AppHandle, Emitter, Listener, LogicalSize, Manager, PhysicalPosition, RunEvent, State, WebviewWindow, Wry, WindowEvent};

struct AppHandleState {
    engine: Arc<Engine>,
    tray: Mutex<Option<TrayIcon>>,
    tray_profiles: Mutex<BTreeMap<String, String>>,
}

#[tauri::command]
fn get_devices(state: State<'_, AppHandleState>) -> Vec<DeviceMeta> {
    let mut list = state.engine.devices_snapshot();
    // Preview-Offsets vor dem Filtern aus den echten Slot-Längen bestimmen
    if let Ok(slots) = state.engine.preview_slots.lock() {
        for d in list.iter_mut() {
            if let Some(si) = d.slot_index {
                let before: usize = slots.iter().take(si).map(|s| s.len()).sum();
                d.rgb_base = before + d.led_offset * 3;
            }
        }
    }
    let mut newly_seen = false;
    {
        let mut st = state.engine.store.write().unwrap();
        list.retain(|d| !st.hidden_devices.contains_key(&d.id));
        for d in list.iter().filter(|d| d.connected) {
            newly_seen |= st.seen_devices.insert(d.id.clone());
        }
        // Nur Geräte anzeigen, die auf dieser Maschine schon einmal verbunden waren
        list.retain(|d| d.connected || st.seen_devices.contains(&d.id));
        for d in list.iter_mut() {
            if let Some(n) = st.device_names.get(&d.id) {
                d.label = n.clone();
            }
        }
    }
    if newly_seen {
        let _ = state.engine.persist();
    }
    list
}

#[tauri::command]
fn set_device_hidden(state: State<'_, AppHandleState>, device_id: String, hidden: bool) -> Result<ProfileStore, String> {
    {
        let label = state
            .engine
            .devices_snapshot()
            .into_iter()
            .find(|d| d.id == device_id)
            .map(|d| d.label)
            .unwrap_or_else(|| device_id.clone());
        let mut st = state.engine.store.write().unwrap();
        if hidden {
            let connected = state.engine.devices_snapshot().iter().any(|d| d.id == device_id && d.connected);
            let shown = st.device_names.get(&device_id).cloned().unwrap_or(label);
            st.seen_devices.remove(&device_id);
            st.device_names.remove(&device_id);
            // Noch verbundene Geräte bleiben bis zum nächsten „Erkennen“ ausgeblendet
            if connected {
                st.hidden_devices.insert(device_id.clone(), shown);
            } else {
                st.hidden_devices.remove(&device_id);
            }
        } else {
            st.hidden_devices.remove(&device_id);
        }
        // Ausgeblendete Geräte werden in allen Profilen abgeschaltet
        for p in st.profiles.iter_mut() {
            p.devices.entry(device_id.clone()).or_default().enabled = !hidden;
        }
    }
    state.engine.persist().map_err(|e| e.to_string())?;
    Ok(state.engine.store.read().unwrap().clone())
}

#[tauri::command]
fn set_device_name(state: State<'_, AppHandleState>, device_id: String, name: String) -> Result<ProfileStore, String> {
    {
        let mut st = state.engine.store.write().unwrap();
        let n = name.trim();
        if n.is_empty() {
            st.device_names.remove(&device_id);
        } else {
            st.device_names.insert(device_id, n.chars().take(60).collect());
        }
    }
    state.engine.persist().map_err(|e| e.to_string())?;
    Ok(state.engine.store.read().unwrap().clone())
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
    clear_override: Option<bool>,
    canvas_pos: Option<[f32; 2]>,
    anchor: Option<String>,
    gamma: Option<f32>,
    white_balance: Option<[u8; 3]>,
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
        if clear_override == Some(true) {
            dev.override_effect = None;
        } else if let Some(v) = override_effect {
            dev.override_effect = v;
        }
        if let Some(v) = canvas_pos.filter(|p| p.iter().all(|c| c.is_finite())) {
            dev.canvas_pos = Some(v);
        }
        if let Some(v) = anchor {
            dev.anchor = match v.as_str() {
                "pc" | "screen" | "room" => Some(v),
                _ => None,
            };
        }
        if let Some(v) = gamma {
            if v.is_finite() {
                dev.gamma = v.clamp(0.5, 2.8);
            }
        }
        if let Some(v) = white_balance {
            dev.white_balance = v;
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
fn set_device_order(state: State<'_, AppHandleState>, device_order: Vec<String>) -> Result<ProfileStore, String> {
    {
        let mut st = state.engine.store.write().unwrap();
        st.device_order = device_order;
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
    app: AppHandle,
    state: State<'_, AppHandleState>,
    auto_audio: bool,
    player: String,
    stop_delay: f32,
    audio_mode: Option<String>,
    audio_gain: Option<f32>,
) -> Result<ProfileStore, String> {
    {
        let mut st = state.engine.store.write().unwrap();
        let active = st.active_mut();
        active.auto_audio = auto_audio;
        active.player = player;
        active.stop_delay = stop_delay;
        if let Some(m) = audio_mode {
            active.audio_mode = m;
        }
        if let Some(g) = audio_gain {
            active.audio_gain = g.clamp(0.25, 3.0);
        }
    }
    state.engine.persist().map_err(|e| e.to_string())?;
    sync_tray_menu(&app, &state);
    Ok(state.engine.store.read().unwrap().clone())
}

#[tauri::command]
fn trigger_notify(state: State<'_, AppHandleState>, color: String, duration_ms: Option<u64>) -> Result<(), String> {
    let rgb = rgb_core::parse_color(&color).map_err(|e| e.to_string())?;
    state.engine.trigger_notify_flash(rgb, duration_ms.unwrap_or(650));
    Ok(())
}

#[tauri::command]
fn switch_profile(app: AppHandle, state: State<'_, AppHandleState>, name: String) -> Result<ProfileStore, String> {
    {
        let mut st = state.engine.store.write().unwrap();
        if !st.profiles.iter().any(|p| p.name == name) {
            return Err(format!("Profil '{name}' nicht gefunden"));
        }
        st.switch_profile(&name);
    }
    state.engine.persist().map_err(|e| e.to_string())?;
    sync_tray_menu(&app, &state);
    Ok(state.engine.store.read().unwrap().clone())
}

#[tauri::command]
fn save_profile_as(app: AppHandle, state: State<'_, AppHandleState>, name: String, game_exe: Option<String>) -> Result<ProfileStore, String> {
    let name = name.trim().to_string();
    if name.is_empty() {
        return Err("Profilname darf nicht leer sein".into());
    }
    {
        let mut st = state.engine.store.write().unwrap();
        st.capture_layout();
        let mut copy: Profile = st.active().clone();
        copy.name = name.clone();
        copy.game_exe = game_exe.unwrap_or_default().trim().to_string();
        if let Some(existing) = st.profiles.iter_mut().find(|p| p.name == name) {
            *existing = copy;
        } else {
            st.profiles.push(copy);
        }
        st.activate_profile(&name);
    }
    state.engine.persist().map_err(|e| e.to_string())?;
    sync_tray_menu(&app, &state);
    Ok(state.engine.store.read().unwrap().clone())
}

#[tauri::command]
fn rename_profile(app: AppHandle, state: State<'_, AppHandleState>, old_name: String, new_name: String) -> Result<ProfileStore, String> {
    let new_name = new_name.trim().to_string();
    if new_name.is_empty() {
        return Err("Profilname darf nicht leer sein".into());
    }
    {
        let mut st = state.engine.store.write().unwrap();
        if old_name != new_name && st.profiles.iter().any(|p| p.name == new_name) {
            return Err(format!("Profil '{new_name}' existiert bereits"));
        }
        let prof = st
            .profiles
            .iter_mut()
            .find(|p| p.name == old_name)
            .ok_or_else(|| format!("Profil '{old_name}' nicht gefunden"))?;
        prof.name = new_name.clone();
        if st.default_profile == old_name {
            st.default_profile = new_name.clone();
        }
        if st.active_profile == old_name {
            st.active_profile = new_name;
        }
    }
    state.engine.persist().map_err(|e| e.to_string())?;
    sync_tray_menu(&app, &state);
    Ok(state.engine.store.read().unwrap().clone())
}

#[tauri::command]
fn delete_profile(app: AppHandle, state: State<'_, AppHandleState>, name: String) -> Result<ProfileStore, String> {
    {
        let mut st = state.engine.store.write().unwrap();
        if st.profiles.len() <= 1 {
            return Err("Mindestens ein Profil muss erhalten bleiben".into());
        }
        let pos = st
            .profiles
            .iter()
            .position(|p| p.name == name)
            .ok_or_else(|| format!("Profil '{name}' nicht gefunden"))?;
        st.profiles.remove(pos);
        if st.default_profile == name {
            st.default_profile.clear();
        }
        if st.active_profile == name {
            let first = st.profiles[0].name.clone();
            st.activate_profile(&first);
        }
    }
    state.engine.persist().map_err(|e| e.to_string())?;
    sync_tray_menu(&app, &state);
    Ok(state.engine.store.read().unwrap().clone())
}

#[tauri::command]
fn set_default_profile(state: State<'_, AppHandleState>, name: String) -> Result<ProfileStore, String> {
    {
        let mut st = state.engine.store.write().unwrap();
        if !name.is_empty() && !st.profiles.iter().any(|p| p.name == name) {
            return Err(format!("Profil '{name}' nicht gefunden"));
        }
        st.default_profile = name;
    }
    state.engine.persist().map_err(|e| e.to_string())?;
    Ok(state.engine.store.read().unwrap().clone())
}

#[tauri::command]
fn list_running_processes() -> Vec<String> {
    crate::system::running_processes().into_iter().collect()
}

#[tauri::command]
fn duplicate_profile(app: AppHandle, state: State<'_, AppHandleState>, source_name: String, new_name: String) -> Result<ProfileStore, String> {
    let new_name = new_name.trim().to_string();
    if new_name.is_empty() {
        return Err("Profilname darf nicht leer sein".into());
    }
    {
        let mut st = state.engine.store.write().unwrap();
        if st.profiles.iter().any(|p| p.name == new_name) {
            return Err(format!("Profil '{new_name}' existiert bereits"));
        }
        st.capture_layout();
        let mut copy = st
            .profiles
            .iter()
            .find(|p| p.name == source_name)
            .ok_or_else(|| format!("Profil '{source_name}' nicht gefunden"))?
            .clone();
        copy.name = new_name.clone();
        st.profiles.push(copy);
        st.activate_profile(&new_name);
    }
    state.engine.persist().map_err(|e| e.to_string())?;
    sync_tray_menu(&app, &state);
    Ok(state.engine.store.read().unwrap().clone())
}

#[tauri::command]
fn export_profile_json(state: State<'_, AppHandleState>, name: String) -> Result<String, String> {
    let mut st = state.engine.store.read().unwrap().clone();
    st.capture_layout();
    let prof = st
        .profiles
        .iter()
        .find(|p| p.name == name)
        .ok_or_else(|| format!("Profil '{name}' nicht gefunden"))?;
    serde_json::to_string_pretty(prof).map_err(|e| e.to_string())
}

#[tauri::command]
fn import_profile_json(app: AppHandle, state: State<'_, AppHandleState>, json: String) -> Result<ProfileStore, String> {
    let mut prof: Profile = serde_json::from_str(&json).map_err(|e| format!("Ungültiges Profil-JSON: {e}"))?;
    prof.name = prof.name.trim().to_string();
    if prof.name.is_empty() {
        prof.name = "Importiert".into();
    }
    {
        let mut st = state.engine.store.write().unwrap();
        st.capture_layout();
        let mut name = prof.name.clone();
        if st.profiles.iter().any(|p| p.name == name) {
            name = format!("{} (Import)", prof.name);
            prof.name = name.clone();
        }
        if let Some(existing) = st.profiles.iter_mut().find(|p| p.name == name) {
            *existing = prof;
        } else {
            st.profiles.push(prof);
        }
        st.activate_profile(&name);
    }
    state.engine.persist().map_err(|e| e.to_string())?;
    sync_tray_menu(&app, &state);
    Ok(state.engine.store.read().unwrap().clone())
}

#[tauri::command]
fn rename_group(state: State<'_, AppHandleState>, old_name: String, new_name: String) -> Result<ProfileStore, String> {
    let new_name = new_name.trim().to_string();
    if new_name.is_empty() {
        return Err("Gruppenname darf nicht leer sein".into());
    }
    {
        let mut st = state.engine.store.write().unwrap();
        let active = st.active_mut();
        if old_name != new_name && active.groups.contains_key(&new_name) {
            return Err(format!("Gruppe '{new_name}' existiert bereits"));
        }
        let eff = active
            .groups
            .remove(&old_name)
            .ok_or_else(|| format!("Gruppe '{old_name}' nicht gefunden"))?;
        active.groups.insert(new_name.clone(), eff);
        for d in active.devices.values_mut() {
            if d.group == old_name {
                d.group = new_name.clone();
            }
        }
        for g in &mut active.audio_excluded_groups {
            if g == &old_name {
                *g = new_name.clone();
            }
        }
        for e in &mut st.smarthome.ha_entities {
            if e.group == old_name {
                e.group = new_name.clone();
            }
        }
        for y in &mut st.smarthome.yeelights {
            if y.group == old_name {
                y.group = new_name.clone();
            }
        }
        for w in &mut st.smarthome.wleds {
            if w.group == old_name {
                w.group = new_name.clone();
            }
        }
        for o in &mut st.smarthome.openrgb_nodes {
            if o.group == old_name {
                o.group = new_name.clone();
            }
        }
        for n in &mut st.nanoleaf.devices {
            if n.group == old_name {
                n.group = new_name.clone();
            }
        }
    }
    state.engine.persist().map_err(|e| e.to_string())?;
    Ok(state.engine.store.read().unwrap().clone())
}

#[tauri::command]
fn delete_group(state: State<'_, AppHandleState>, name: String) -> Result<ProfileStore, String> {
    {
        let mut st = state.engine.store.write().unwrap();
        let active = st.active_mut();
        active.groups.remove(&name);
        for d in active.devices.values_mut() {
            if d.group == name {
                d.group.clear();
            }
        }
        active.audio_excluded_groups.retain(|g| g != &name);
        for e in &mut st.smarthome.ha_entities {
            if e.group == name {
                e.group.clear();
            }
        }
        for y in &mut st.smarthome.yeelights {
            if y.group == name {
                y.group.clear();
            }
        }
        for w in &mut st.smarthome.wleds {
            if w.group == name {
                w.group.clear();
            }
        }
        for o in &mut st.smarthome.openrgb_nodes {
            if o.group == name {
                o.group.clear();
            }
        }
        for n in &mut st.nanoleaf.devices {
            if n.group == name {
                n.group.clear();
            }
        }
    }
    state.engine.persist().map_err(|e| e.to_string())?;
    Ok(state.engine.store.read().unwrap().clone())
}

#[tauri::command]
fn set_group_audio_excluded(
    state: State<'_, AppHandleState>,
    group: String,
    excluded: bool,
) -> Result<ProfileStore, String> {
    {
        let mut st = state.engine.store.write().unwrap();
        let active = st.active_mut();
        active.audio_excluded_groups.retain(|g| g != &group);
        if excluded && !group.trim().is_empty() {
            active.audio_excluded_groups.push(group);
        }
    }
    state.engine.persist().map_err(|e| e.to_string())?;
    Ok(state.engine.store.read().unwrap().clone())
}

#[tauri::command]
fn flash_led(state: State<'_, AppHandleState>, device_id: String, led_index: usize) {
    state.engine.trigger_flash(device_id, led_index);
}

#[tauri::command]
fn export_hardware_layout() -> Result<String, String> {
    export_card_specs()
        .map(|p| p.display().to_string())
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn set_modules(state: State<'_, AppHandleState>, modules: ModuleConfig) -> Result<ProfileStore, String> {
    {
        let mut st = state.engine.store.write().unwrap();
        st.modules = modules;
    }
    state.engine.persist().map_err(|e| e.to_string())?;
    Ok(state.engine.store.read().unwrap().clone())
}

#[tauri::command]
fn set_smarthome_settings(state: State<'_, AppHandleState>, mut smarthome: SmartHomeSettings) -> Result<ProfileStore, String> {
    smarthome.ha_entities.iter_mut().for_each(|t| sanitize_anchor(&mut t.anchor));
    smarthome.yeelights.iter_mut().for_each(|t| sanitize_anchor(&mut t.anchor));
    smarthome.wleds.iter_mut().for_each(|t| sanitize_anchor(&mut t.anchor));
    smarthome.openrgb_nodes.iter_mut().for_each(|t| sanitize_anchor(&mut t.anchor));
    {
        let mut st = state.engine.store.write().unwrap();
        st.smarthome = smarthome;
    }
    state.engine.persist().map_err(|e| e.to_string())?;
    Ok(state.engine.store.read().unwrap().clone())
}

#[tauri::command]
async fn discover_ha_lights(url: String, token: String) -> Result<Vec<HaLightInfo>, String> {
    tauri::async_runtime::spawn_blocking(move || smarthome::discover_ha_lights(&url, &token))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
fn set_cooling_settings(state: State<'_, AppHandleState>, cooling: CoolingSettings) -> Result<ProfileStore, String> {
    {
        let mut st = state.engine.store.write().unwrap();
        st.cooling = cooling;
    }
    state.engine.persist().map_err(|e| e.to_string())?;
    Ok(state.engine.store.read().unwrap().clone())
}

#[tauri::command]
async fn apply_cooling_now(state: State<'_, AppHandleState>) -> Result<(), String> {
    let eng = state.engine.clone();
    tauri::async_runtime::spawn_blocking(move || eng.apply_cooling_now())
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
fn get_board_fans(state: State<'_, AppHandleState>) -> Option<rgb_core::superio::SuperIoSnapshot> {
    state.engine.board_fans.read().unwrap().clone()
}

#[tauri::command]
fn set_board_fans(state: State<'_, AppHandleState>, mut board_fans: BoardFanSettings) -> Result<ProfileStore, String> {
    board_fans.fans.truncate(8);
    for f in &mut board_fans.fans {
        f.fixed_duty = f.fixed_duty.clamp(rgb_core::superio::MIN_DUTY_PCT, 100);
        f.points.truncate(8);
    }
    {
        let mut st = state.engine.store.write().unwrap();
        st.board_fans = board_fans;
    }
    state.engine.persist().map_err(|e| e.to_string())?;
    Ok(state.engine.store.read().unwrap().clone())
}

#[tauri::command]
fn get_aio_telemetry(state: State<'_, AppHandleState>) -> Option<AioTelemetry> {
    state.engine.aio_telemetry.read().unwrap().clone()
}

#[tauri::command]
fn set_nanoleaf_settings(state: State<'_, AppHandleState>, mut nanoleaf: NanoleafSettings) -> Result<ProfileStore, String> {
    nanoleaf.devices.iter_mut().for_each(|d| sanitize_anchor(&mut d.anchor));
    {
        let mut st = state.engine.store.write().unwrap();
        st.nanoleaf = nanoleaf;
    }
    state.engine.persist().map_err(|e| e.to_string())?;
    Ok(state.engine.store.read().unwrap().clone())
}

#[tauri::command]
async fn pair_nanoleaf_device(ip: String, token: Option<String>) -> Result<NanoleafDeviceConfig, String> {
    tauri::async_runtime::spawn_blocking(move || nanoleaf::pair_and_load(&ip, token.as_deref()))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
fn set_plugins_settings(state: State<'_, AppHandleState>, plugins: PluginsSettings) -> Result<ProfileStore, String> {
    {
        let mut st = state.engine.store.write().unwrap();
        // Bestätigungen ändert nur `set_plugin_approval`; die Oberfläche schickt hier evtl. einen alten Stand
        let approved = std::mem::take(&mut st.plugins.approved);
        st.plugins = PluginsSettings { approved, ..plugins };
    }
    state.engine.persist().map_err(|e| e.to_string())?;
    Ok(state.engine.store.read().unwrap().clone())
}

/// Mit `hash` wird genau dieser Stand der Datei freigegeben, ohne wird die Freigabe entzogen.
#[tauri::command]
fn set_plugin_approval(state: State<'_, AppHandleState>, file: String, hash: Option<String>) -> Result<ProfileStore, String> {
    {
        let mut st = state.engine.store.write().unwrap();
        match hash {
            Some(hash) => st.plugins.approved.insert(file, hash),
            None => st.plugins.approved.remove(&file),
        };
    }
    state.engine.persist().map_err(|e| e.to_string())?;
    Ok(state.engine.store.read().unwrap().clone())
}

#[tauri::command]
async fn probe_openrgb_devices(host: String, port: u16) -> Result<Vec<OpenRgbDeviceInfo>, String> {
    tauri::async_runtime::spawn_blocking(move || openrgb::probe_devices(&host, port))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn list_plugins_cmd(state: State<'_, AppHandleState>) -> Result<Vec<PluginInfo>, String> {
    let approved = state.engine.store.read().unwrap().plugins.approved.clone();
    tauri::async_runtime::spawn_blocking(move || plugins::list_plugins(&approved))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn create_sample_plugins_cmd() -> Result<String, String> {
    plugins::create_sample_plugins()
}

#[tauri::command]
fn open_plugins_folder() -> Result<(), String> {
    let dir = plugins::plugins_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    #[cfg(windows)]
    {
        Command::new("explorer").arg(&dir).spawn().map_err(|e| e.to_string())?;
    }
    #[cfg(target_os = "linux")]
    {
        std::process::Command::new("xdg-open").arg(&dir).spawn().map_err(|e| e.to_string())?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open").arg(&dir).spawn().map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
fn forge_scan_local() -> Result<Vec<DiscoveredHid>, String> {
    forge::scan_local_hid()
}

#[tauri::command]
fn forge_generate(
    app_name: String,
    scan_json: Option<String>,
    fan_leds_per_fan: usize,
    fan_count: usize,
) -> Result<ForgePlan, String> {
    forge::generate_plan(&app_name, scan_json.as_deref(), fan_leds_per_fan, fan_count)
}

#[tauri::command]
fn forge_export(plan: ForgePlan) -> Result<String, String> {
    forge::export_bundle(&plan)
}

#[derive(serde::Serialize)]
struct UpdateCheckInfo {
    current: String,
    latest: String,
    has_update: bool,
    url: String,
}

fn parse_semver(tag: &str) -> Option<(u32, u32, u32)> {
    let clean = tag.trim().trim_start_matches('v').split('-').next()?;
    let mut it = clean.split('.');
    let maj = it.next()?.parse().ok()?;
    let min = it.next().unwrap_or("0").parse().ok()?;
    let pat = it.next().unwrap_or("0").parse().ok()?;
    Some((maj, min, pat))
}

#[tauri::command]
async fn check_for_update() -> Result<UpdateCheckInfo, String> {
    let current = env!("CARGO_PKG_VERSION").to_string();
    tauri::async_runtime::spawn_blocking(move || {
        let resp = ureq::get("https://api.github.com/repos/napium/Lumen/releases/latest")
            .timeout(Duration::from_secs(4))
            .set("User-Agent", "Lumen")
            .set("Accept", "application/vnd.github+json")
            .call()
            .map_err(|e| format!("Update-Prüfung fehlgeschlagen: {e}"))?;
        let val: serde_json::Value = resp.into_json().map_err(|e| e.to_string())?;
        let tag = val.get("tag_name").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let url = val
            .get("html_url")
            .and_then(|v| v.as_str())
            .unwrap_or("https://github.com/napium/Lumen/releases/latest")
            .to_string();
        let cur_v = parse_semver(&current).unwrap_or((0, 0, 0));
        let lat_v = parse_semver(&tag).unwrap_or((0, 0, 0));
        Ok(UpdateCheckInfo {
            current,
            latest: tag,
            has_update: lat_v > cur_v,
            url,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn get_load_notice(state: State<'_, AppHandleState>) -> Option<String> {
    state.engine.load_notice.clone()
}

#[tauri::command]
fn get_smarthome_notice(state: State<'_, AppHandleState>) -> Option<String> {
    state.engine.smarthome_notice.lock().unwrap().clone()
}

#[tauri::command]
fn get_app_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

#[tauri::command]
async fn install_update(app: AppHandle, state: State<'_, AppHandleState>) -> Result<String, String> {
    // Unter Windows beendet der Updater den Prozess selbst; vorher sauber herunterfahren (Lüfter!)
    let stopped = Arc::new(AtomicBool::new(false));
    let (engine, app_exit, stopped_hook) = (state.engine.clone(), app.clone(), stopped.clone());
    let updater = app
        .updater_builder()
        .on_before_exit(move || {
            stopped_hook.store(true, Ordering::Relaxed);
            let _ = engine.persist();
            engine.shutdown();
            app_exit.cleanup_before_exit();
        })
        .build()
        .map_err(|e| e.to_string())?;
    let update = updater
        .check()
        .await
        .map_err(|e| format!("Update-Prüfung fehlgeschlagen: {e}"))?
        .ok_or_else(|| "Kein Update verfügbar".to_string())?;
    let mut downloaded: u64 = 0;
    let app_progress = app.clone();
    let installed = update
        .download_and_install(
            move |chunk, total| {
                downloaded += chunk as u64;
                let _ = app_progress.emit("update-progress", (downloaded, total));
            },
            || {},
        )
        .await;
    if let Err(e) = installed {
        // Der Installer ließ sich erst nach dem Herunterfahren nicht starten
        if stopped.load(Ordering::Relaxed) {
            app.restart();
        }
        return Err(format!("Update-Installation fehlgeschlagen: {e}"));
    }
    let _ = state.engine.persist();
    state.engine.shutdown();
    app.restart();
}

const PROJECT_URL: &str = "https://github.com/napium/Lumen";

/// Die Oberfläche darf nur die eigene Projektseite öffnen. Der Zeichenvorrat ist eng,
/// weil die Adresse als Argument an ein anderes Programm geht.
fn is_allowed_external_url(url: &str) -> bool {
    let Some(rest) = url.strip_prefix(PROJECT_URL) else {
        return false;
    };
    (rest.is_empty() || rest.starts_with('/'))
        && !rest.contains("..")
        && rest.chars().all(|c| c.is_ascii_alphanumeric() || "/-._".contains(c))
}

#[tauri::command]
fn open_external_url(url: String) -> Result<(), String> {
    let u = url.trim();
    if !is_allowed_external_url(u) {
        return Err("Diese Adresse darf nicht geöffnet werden".into());
    }
    #[cfg(windows)]
    {
        // Über den Explorer startet der Browser mit normalen Benutzerrechten, nicht als Admin
        let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
        Command::new(std::path::Path::new(&root).join("explorer.exe"))
            .arg(u)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(target_os = "linux")]
    {
        std::process::Command::new("xdg-open").arg(u).spawn().map_err(|e| e.to_string())?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open").arg(u).spawn().map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
fn get_diagnostics(state: State<'_, AppHandleState>) -> DiagnosticsReport {
    state.engine.diagnostics()
}

#[tauri::command]
fn open_log_folder() -> Result<(), String> {
    let p = logger::log_path();
    let dir = p.parent().unwrap_or(p.as_path());
    #[cfg(windows)]
    {
        Command::new("explorer")
            .arg(dir)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(target_os = "linux")]
    {
        std::process::Command::new("xdg-open")
            .arg(dir)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(dir)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    Ok(())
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
            d.anchor = None;
        }
        st.chassis_scale = None;
        st.chassis_pos = None;
        st.screen_box = None;
        st.chassis_box = None;
    }
    state.engine.persist().map_err(|e| e.to_string())?;
    Ok(state.engine.store.read().unwrap().clone())
}

#[tauri::command]
fn set_screen_box(state: State<'_, AppHandleState>, screen_box: Option<[f32; 4]>) -> Result<ProfileStore, String> {
    {
        let mut st = state.engine.store.write().unwrap();
        st.screen_box = screen_box
            .filter(|arr| arr.iter().all(|v| v.is_finite()))
            .map(|[cx, cy, w, h]| {
                [
                    cx.clamp(0.08, 0.92),
                    cy.clamp(0.08, 0.92),
                    w.clamp(0.16, 0.88),
                    h.clamp(0.10, 0.78),
                ]
            });
    }
    state.engine.persist().map_err(|e| e.to_string())?;
    Ok(state.engine.store.read().unwrap().clone())
}

#[tauri::command]
fn set_chassis_box(state: State<'_, AppHandleState>, chassis_box: Option<[f32; 4]>) -> Result<ProfileStore, String> {
    {
        let mut st = state.engine.store.write().unwrap();
        st.chassis_box = chassis_box
            .filter(|b| b.iter().all(|v| v.is_finite()))
            .map(|[x, y, w, h]| [x.clamp(0.0, 1.0), y.clamp(0.0, 1.0), w.clamp(0.1, 1.0), h.clamp(0.1, 1.0)]);
    }
    state.engine.persist().map_err(|e| e.to_string())?;
    Ok(state.engine.store.read().unwrap().clone())
}

#[tauri::command]
fn set_chassis_scale(state: State<'_, AppHandleState>, scale: Option<f32>) -> Result<ProfileStore, String> {
    {
        let mut st = state.engine.store.write().unwrap();
        st.chassis_scale = scale.filter(|s| s.is_finite()).map(|s| s.clamp(0.40, 1.00));
    }
    state.engine.persist().map_err(|e| e.to_string())?;
    Ok(state.engine.store.read().unwrap().clone())
}

#[tauri::command]
fn set_chassis_pos(state: State<'_, AppHandleState>, pos: Option<[f32; 2]>) -> Result<ProfileStore, String> {
    {
        let mut st = state.engine.store.write().unwrap();
        st.chassis_pos = pos
            .filter(|[x, y]| x.is_finite() && y.is_finite())
            .map(|[x, y]| [x.clamp(0.08, 0.92), y.clamp(0.08, 0.92)]);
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
fn set_automation_settings(state: State<'_, AppHandleState>, automation: AutomationSettings) -> Result<ProfileStore, String> {
    {
        let mut st = state.engine.store.write().unwrap();
        st.automation = automation;
    }
    state.engine.persist().map_err(|e| e.to_string())?;
    Ok(state.engine.store.read().unwrap().clone())
}

#[tauri::command]
fn set_update_settings(state: State<'_, AppHandleState>, updates: UpdateSettings) -> Result<ProfileStore, String> {
    {
        let mut st = state.engine.store.write().unwrap();
        st.updates = UpdateSettings {
            interval_days: updates.interval_days.clamp(1, 365),
            ..updates
        };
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

/// Entfernt nicht verbundene Geräte aus „gesehen“ (bei `purge`) und blendet unbekannte Controller im Bericht aus
fn filter_discovery(eng: &Engine, report: &mut HardwareDiscoveryReport, purge: bool) {
    let all = eng.devices_snapshot();
    let mut st = eng.store.write().unwrap();
    for d in all.iter().filter(|d| d.connected) {
        if st.hidden_devices.remove(&d.id).is_some() {
            for p in st.profiles.iter_mut() {
                p.devices.entry(d.id.clone()).or_default().enabled = true;
            }
        }
        st.seen_devices.insert(d.id.clone());
    }
    if purge {
        for d in all.iter().filter(|d| !d.connected) {
            st.seen_devices.remove(&d.id);
        }
    }
    report.supported.retain(|c| {
        c.connected || all.iter().any(|d| d.hw_id == c.hw_id && st.seen_devices.contains(&d.id))
    });
}

#[tauri::command]
async fn scan_hardware(state: State<'_, AppHandleState>, purge: Option<bool>) -> Result<HardwareDiscoveryReport, String> {
    let eng = state.engine.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut report = eng.rescan_hardware();
        filter_discovery(&eng, &mut report, purge.unwrap_or(false));
        let _ = eng.persist();
        report
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn reset_and_scan_hardware(state: State<'_, AppHandleState>) -> Result<HardwareDiscoveryReport, String> {
    let eng = state.engine.clone();
    tauri::async_runtime::spawn_blocking(move || {
        {
            let all = eng.devices_snapshot();
            let mut st = eng.store.write().unwrap();
            st.device_names.clear();
            st.hidden_devices.clear();
            for d in &all {
                st.hidden_devices.insert(d.id.clone(), d.label.clone());
            }
            for p in st.profiles.iter_mut() {
                for d in &all {
                    p.devices.entry(d.id.clone()).or_default().enabled = false;
                }
            }
        }
        let mut report = eng.rescan_hardware();
        {
            let found: Vec<DeviceMeta> = eng.devices_snapshot().into_iter().filter(|d| d.connected).collect();
            let mut st = eng.store.write().unwrap();
            st.seen_devices.clear();
            for d in &found {
                st.seen_devices.insert(d.id.clone());
                st.hidden_devices.remove(&d.id);
                for p in st.profiles.iter_mut() {
                    p.devices.entry(d.id.clone()).or_default().enabled = true;
                }
            }
        }
        filter_discovery(&eng, &mut report, true);
        eng.persist().map_err(|e| e.to_string())?;
        Ok(report)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn test_hardware(state: State<'_, AppHandleState>, hw_ids: Vec<String>) -> Result<Vec<HardwareDeviceResult>, String> {
    let eng = state.engine.clone();
    tauri::async_runtime::spawn_blocking(move || eng.test_hardware_ids(&hw_ids))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn set_ram_order(state: State<'_, AppHandleState>, order: Vec<usize>) -> Result<ProfileStore, String> {
    {
        let mut st = state.engine.store.write().unwrap();
        st.hardware.ram_order = order;
    }
    state.engine.persist().map_err(|e| e.to_string())?;
    Ok(state.engine.store.read().unwrap().clone())
}

#[tauri::command]
fn set_fans_leds(state: State<'_, AppHandleState>, leds: usize) -> Result<ProfileStore, String> {
    let clamped = leds.clamp(6, 204);
    {
        let mut st = state.engine.store.write().unwrap();
        st.hardware.fans_leds = clamped;
    }
    state.engine.apply_fans_led_layout(clamped);
    state.engine.persist().map_err(|e| e.to_string())?;
    Ok(state.engine.store.read().unwrap().clone())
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
fn query_autostart_sync() -> bool {
    Command::new("schtasks")
        .args(["/Query", "/TN", TASK_NAME, "/FO", "LIST"])
        .creation_flags(0x0800_0000)
        .output()
        .is_ok_and(|o| {
            if !o.status.success() {
                return false;
            }
            let out = String::from_utf8_lossy(&o.stdout);
            !out.lines().any(|l| {
                let low = l.to_ascii_lowercase();
                (low.contains("status") || low.contains("zustand")) && low.contains("deaktiv") || low.contains("disabled")
            })
        })
}

#[cfg(windows)]
#[tauri::command]
async fn get_autostart() -> bool {
    tauri::async_runtime::spawn_blocking(query_autostart_sync)
        .await
        .unwrap_or(false)
}

#[cfg(windows)]
#[tauri::command]
fn set_autostart(enabled: bool) -> Result<bool, String> {
    if enabled {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let exe_str = exe.display().to_string().replace('\'', "''");
        // Installiert darf der Admin-Prozess nicht in einem beschreibbaren Ordner arbeiten
        let work_dir = rgb_core::config::config_path()
            .parent()
            .filter(|p| !p.as_os_str().is_empty() && rgb_core::config::installed_data_dir().is_none())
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
    Ok(query_autostart_sync())
}

#[cfg(target_os = "linux")]
fn linux_desktop_path() -> Option<std::path::PathBuf> {
    std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config/autostart/lumen.desktop"))
}

#[cfg(target_os = "linux")]
#[tauri::command]
async fn get_autostart() -> bool {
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
            "[Desktop Entry]\nType=Application\nName=Lumen\nExec=\"{exe}\" --minimized\nX-GNOME-Autostart-enabled=true\n"
        );
        std::fs::write(&path, entry).map_err(|e| e.to_string())?;
    } else if path.exists() {
        std::fs::remove_file(&path).map_err(|e| e.to_string())?;
    }
    Ok(path.exists())
}

#[cfg(target_os = "macos")]
fn macos_plist_path() -> Option<std::path::PathBuf> {
    std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join("Library/LaunchAgents/de.rene.lumen.plist"))
}

#[cfg(target_os = "macos")]
#[tauri::command]
async fn get_autostart() -> bool {
    macos_plist_path().is_some_and(|p| p.exists())
}

#[cfg(target_os = "macos")]
#[tauri::command]
fn set_autostart(enabled: bool) -> Result<bool, String> {
    let path = macos_plist_path().ok_or_else(|| "HOME nicht gesetzt".to_string())?;
    if enabled {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default();
        let exe_xml = exe
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
            .replace('\'', "&apos;");
        let plist = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
             <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
             <plist version=\"1.0\"><dict>\n\
             <key>Label</key><string>de.rene.lumen</string>\n\
             <key>ProgramArguments</key><array><string>{exe_xml}</string><string>--minimized</string></array>\n\
             <key>RunAtLoad</key><true/>\n\
             </dict></plist>\n"
        );
        std::fs::write(&path, plist).map_err(|e| e.to_string())?;
    } else if path.exists() {
        std::fs::remove_file(&path).map_err(|e| e.to_string())?;
    }
    Ok(path.exists())
}

#[cfg(all(not(windows), not(target_os = "linux"), not(target_os = "macos")))]
#[tauri::command]
async fn get_autostart() -> bool { false }

#[cfg(all(not(windows), not(target_os = "linux"), not(target_os = "macos")))]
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
                    std::thread::sleep(Duration::from_millis(50));
                } else {
                    // Streaming pausieren, solange Fenster versteckt/minimiert ist
                    std::thread::sleep(Duration::from_millis(200));
                }
            }
        })
        .ok();
}

fn apply_window_bounds(win: &WebviewWindow, bounds: &WindowBounds) {
    let monitors = win.available_monitors().unwrap_or_default();
    let target_mon = bounds
        .x
        .zip(bounds.y)
        .and_then(|(x, y)| {
            monitors.iter().find(|m| {
                let p = m.position();
                let s = m.size();
                x + 40 >= p.x && x < p.x + s.width as i32 && y + 40 >= p.y && y < p.y + s.height as i32
            })
        })
        .cloned()
        .or_else(|| win.current_monitor().ok().flatten())
        .or_else(|| win.primary_monitor().ok().flatten());

    if let Some(mon) = target_mon {
        let sf = mon.scale_factor().max(1.0);
        let m_pos = mon.position();
        let m_size = mon.size();
        let mon_log_w = m_size.width as f64 / sf;
        let mon_log_h = m_size.height as f64 / sf;

        // Platz für Taskleiste / Fensterrand berücksichtigen
        let max_w = (mon_log_w - 16.0).max(520.0);
        let max_h = (mon_log_h - 48.0).max(400.0);
        let min_w = 920.0_f64.min(max_w);
        let min_h = 580.0_f64.min(max_h);
        let _ = win.set_min_size(Some(LogicalSize::new(min_w, min_h)));

        let target_w = (bounds.width as f64).clamp(min_w, max_w);
        let target_h = (bounds.height as f64).clamp(min_h, max_h);
        let _ = win.set_size(LogicalSize::new(target_w, target_h));

        if let (Some(sx), Some(sy)) = (bounds.x, bounds.y) {
            let phys_w = (target_w * sf) as i32;
            let phys_h = (target_h * sf) as i32;
            let max_x = (m_pos.x + m_size.width as i32 - phys_w).max(m_pos.x);
            let max_y = (m_pos.y + m_size.height as i32 - phys_h).max(m_pos.y);
            let cx = sx.clamp(m_pos.x, max_x);
            let cy = sy.clamp(m_pos.y, max_y);
            let _ = win.set_position(PhysicalPosition::new(cx, cy));
        }
        if bounds.maximized {
            let _ = win.maximize();
        }
    } else {
        let _ = win.set_size(LogicalSize::new(bounds.width.max(920) as f64, bounds.height.max(580) as f64));
    }
}

/// Das Verstecken des Fensters reicht WebView2 nicht: ohne eigenes Ausblenden zeichnet die
/// Oberfläche unsichtbar weiter und `document.hidden` bleibt false.
fn set_ui_visible(app: &AppHandle, eng: &Engine, visible: bool) {
    eng.ui_visible.store(visible, Ordering::Relaxed);
    #[cfg(windows)]
    if let Some(win) = app.get_webview_window("main") {
        let _ = if visible { win.as_ref().show() } else { win.as_ref().hide() };
    }
    #[cfg(not(windows))]
    let _ = app;
}

fn show_main_window(app: &AppHandle, eng: &Engine) {
    set_ui_visible(app, eng, true);
    if let Some(win) = app.get_webview_window("main") {
        let bounds = eng.store.read().unwrap().window.clone();
        apply_window_bounds(&win, &bounds);
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
    }
}

fn create_tray_menu(app: &AppHandle, eng: &Engine) -> tauri::Result<(Menu<Wry>, BTreeMap<String, String>)> {
    let (profiles, active_name, auto_audio) = {
        let st = eng.store.read().unwrap();
        let names: Vec<String> = st.profiles.iter().map(|p| p.name.clone()).collect();
        (names, st.active_profile.clone(), st.active().auto_audio)
    };
    let mut id_map: BTreeMap<String, String> = BTreeMap::new();

    let mut menu_builder = MenuBuilder::new(app);
    let open_item = MenuItemBuilder::with_id("open", "Öffnen").build(app)?;
    let audio_item = CheckMenuItemBuilder::with_id("toggle_audio", "Auto-Audio")
        .checked(auto_audio)
        .build(app)?;
    let off_item = MenuItemBuilder::with_id("all_off", "Alle LEDs aus (Stealth)").build(app)?;
    menu_builder = menu_builder
        .item(&open_item)
        .item(&audio_item)
        .item(&off_item)
        .separator();

    for (i, pname) in profiles.iter().enumerate() {
        let mid = format!("profile:{i}");
        id_map.insert(mid.clone(), pname.clone());
        let item = CheckMenuItemBuilder::with_id(mid, pname)
            .checked(*pname == active_name)
            .build(app)?;
        menu_builder = menu_builder.item(&item);
    }

    let quit_item = MenuItemBuilder::with_id("quit", "Beenden").build(app)?;
    let menu = menu_builder.separator().item(&quit_item).build()?;
    Ok((menu, id_map))
}

fn sync_tray_menu(app: &AppHandle, state: &AppHandleState) {
    if let Ok((menu, id_map)) = create_tray_menu(app, &state.engine) {
        if let Ok(mut map) = state.tray_profiles.lock() {
            *map = id_map;
        }
        if let Ok(tray) = state.tray.lock() {
            if let Some(t) = tray.as_ref() {
                let _ = t.set_menu(Some(menu));
            }
        }
    }
}

fn build_tray(app: &AppHandle, eng: Arc<Engine>) -> tauri::Result<()> {
    let (menu, id_map) = create_tray_menu(app, &eng)?;
    {
        let state = app.state::<AppHandleState>();
        *state.tray_profiles.lock().unwrap() = id_map;
    }

    let mut builder = TrayIconBuilder::new()
        .menu(&menu)
        .tooltip("Lumen");

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    let eng_menu = eng.clone();
    let eng_click = eng;
    let tray = builder
        .on_menu_event(move |app, ev| {
            let id = ev.id().as_ref();
            if id == "open" {
                show_main_window(app, &eng_menu);
            } else if id == "quit" {
                logger::info("Lumen wird über Tray beendet");
                let _ = eng_menu.persist();
                eng_menu.shutdown();
                app.exit(0);
            } else if id == "toggle_audio" {
                {
                    let mut st = eng_menu.store.write().unwrap();
                    let cur = st.active().auto_audio;
                    st.active_mut().auto_audio = !cur;
                }
                let _ = eng_menu.persist();
                let st_app = app.state::<AppHandleState>();
                sync_tray_menu(app, &st_app);
                let _ = app.emit("store-updated", ());
            } else if id == "all_off" {
                {
                    let mut st = eng_menu.store.write().unwrap();
                    if st.profiles.iter().any(|p| p.name == "Stealth / Aus") {
                        st.switch_profile("Stealth / Aus");
                    } else {
                        st.active_mut().global.effect = "off".into();
                        st.active_mut().auto_audio = false;
                    }
                }
                let _ = eng_menu.persist();
                let st_app = app.state::<AppHandleState>();
                sync_tray_menu(app, &st_app);
                let _ = app.emit("store-updated", ());
            } else if id.starts_with("profile:") {
                let pname = {
                    let st_app = app.state::<AppHandleState>();
                    let guard = st_app.tray_profiles.lock().unwrap();
                    guard.get(id).cloned()
                };
                if let Some(pname) = pname {
                    {
                        let mut st = eng_menu.store.write().unwrap();
                        st.switch_profile(&pname);
                    }
                    let _ = eng_menu.persist();
                    let st_app = app.state::<AppHandleState>();
                    sync_tray_menu(app, &st_app);
                    let _ = app.emit("store-updated", ());
                }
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

    let state = app.state::<AppHandleState>();
    *state.tray.lock().unwrap() = Some(tray);
    Ok(())
}

const LOCK_FILE_NAME: &str = "lumen.instance";

fn instance_lock_path() -> std::path::PathBuf {
    std::env::temp_dir().join(LOCK_FILE_NAME)
}

/// Systemweit eindeutige Sperre je Anmeldesitzung. Sie gilt ab dem ersten Moment, auch während
/// die erste Instanz noch die Hardware öffnet und nicht antwortet.
#[cfg(windows)]
mod instance {
    use std::ffi::c_void;

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateMutexW(attrs: *mut c_void, initial: i32, name: *const u16) -> *mut c_void;
        fn WaitForSingleObject(handle: *mut c_void, ms: u32) -> u32;
        fn GetLastError() -> u32;
    }

    const ERROR_ACCESS_DENIED: u32 = 5;
    const WAIT_TIMEOUT: u32 = 0x102;

    /// Wartet bis zu `ms` auf die Sperre; `false`, wenn eine andere Instanz sie hält. Die Sperre
    /// bleibt bis zum Prozessende beim aufrufenden Thread.
    pub fn acquire(name: &str, ms: u32) -> bool {
        let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
        let handle = unsafe { CreateMutexW(std::ptr::null_mut(), 0, wide.as_ptr()) };
        if handle.is_null() {
            // Die andere Instanz läuft mit Adminrechten, diese hier nicht
            return unsafe { GetLastError() } != ERROR_ACCESS_DENIED;
        }
        unsafe { WaitForSingleObject(handle, ms) != WAIT_TIMEOUT }
    }
}

#[cfg(not(windows))]
mod instance {
    pub fn acquire(_: &str, _: u32) -> bool {
        true
    }
}

const INSTANCE_MUTEX: &str = "Local\\Lumen.SingleInstance";

/// Weckt eine laufende Instanz; `true`, wenn sie geantwortet hat.
fn wake_running_instance(start_minimized: bool) -> bool {
    let Ok(port_str) = std::fs::read_to_string(instance_lock_path()) else { return false };
    let Ok(port) = port_str.trim().parse::<u16>() else { return false };
    let Ok(mut stream) = TcpStream::connect_timeout(
        &std::net::SocketAddr::from(([127, 0, 0, 1], port)),
        Duration::from_millis(250),
    ) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(Duration::from_millis(300)));
    let cmd = if start_minimized { b"PING\n" } else { b"SHOW\n" };
    let mut buf = [0u8; 4];
    stream.write_all(cmd).is_ok() && stream.read(&mut buf).is_ok_and(|n| n > 0)
}

/// Prüft auf laufende Instanz (weckt deren Fenster) oder startet lokalen Wake-Listener.
fn ensure_single_instance(start_minimized: bool) -> Option<TcpListener> {
    let free = instance::acquire(INSTANCE_MUTEX, 0);
    if wake_running_instance(start_minimized) {
        return None;
    }
    // Keine Antwort: Die andere startet noch oder beendet sich gerade. Im zweiten Fall
    // wird die Sperre frei und diese Instanz übernimmt.
    if !free && !instance::acquire(INSTANCE_MUTEX, 10_000) {
        return None;
    }
    let listener = TcpListener::bind("127.0.0.1:0").ok()?;
    if let Ok(addr) = listener.local_addr() {
        let _ = std::fs::write(instance_lock_path(), addr.port().to_string());
    }
    Some(listener)
}

fn main() {
    #[cfg(windows)]
    relocate::run();
    logger::init();
    // Abstürze einzelner Threads ins Log schreiben; die App läuft dann meist weiter
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let thread = std::thread::current();
        logger::error(&format!("Absturz in Thread '{}': {info}", thread.name().unwrap_or("?")));
        default_hook(info);
    }));
    let start_minimized = std::env::args().any(|a| a == "--minimized");
    let listener = match ensure_single_instance(start_minimized) {
        Some(l) => l,
        None => {
            logger::info("Zweite Instanz erkannt – bestehendes Fenster aktiviert");
            return;
        }
    };

    let engine = Engine::start();
    if start_minimized {
        engine.ui_visible.store(false, Ordering::Relaxed);
    }
    let eng_setup = engine.clone();
    let eng_events = engine.clone();
    let eng_wake = engine.clone();
    let eng_win_save = engine.clone();
    let eng_exit = engine.clone();
    let win_ready = Arc::new(AtomicBool::new(false));
    let win_ready_setup = win_ready.clone();
    let win_save_seq = Arc::new(AtomicU64::new(0));
    let win_save_seq_ev = win_save_seq.clone();

    tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(AppHandleState {
            engine,
            tray: Mutex::new(None),
            tray_profiles: Mutex::new(BTreeMap::new()),
        })
        .setup(move |app| {
            eng_setup.set_app_handle(app.handle().clone());
            api::start_server(eng_setup.clone(), app.handle().clone());
            minihttp::start(&chroma::SERVICE, eng_setup.clone());
            minihttp::start(&gamesense::SERVICE, eng_setup.clone());
            minihttp::start(&cs2gsi::SERVICE, eng_setup.clone());
            remote::start_server(eng_setup.clone(), app.handle().clone());
            smarthome::start_worker(eng_setup.clone());
            nanoleaf::start_worker(eng_setup.clone());
            openrgb::start_worker(eng_setup.clone());
            plugins::start_worker(eng_setup.clone());
            build_tray(app.handle(), eng_setup.clone())?;
            // Profilwechsel per Regel, API oder Smartphone auch im Tray-Menü zeigen. Über den
            // Haupt-Thread eingereiht, weil der Auslöser noch Sperren halten kann.
            let tray_app = app.handle().clone();
            app.listen_any("store-updated", move |_| {
                let app = tray_app.clone();
                let _ = tray_app.run_on_main_thread(move || sync_tray_menu(&app, &app.state::<AppHandleState>()));
            });
            if let Some(win) = app.get_webview_window("main") {
                let bounds = eng_setup.store.read().unwrap().window.clone();
                apply_window_bounds(&win, &bounds);
                if start_minimized {
                    let _ = win.hide();
                    set_ui_visible(app.handle(), &eng_setup, false);
                }
            }
            win_ready_setup.store(true, Ordering::Relaxed);

            // Debounced Speicher-Thread für Fenstergröße & Position
            let seq_watch = win_save_seq.clone();
            std::thread::Builder::new()
                .name("rgb-win-bounds".into())
                .spawn(move || {
                    let mut saved_seq = 0u64;
                    let mut pending_since: Option<(u64, Instant)> = None;
                    while !eng_win_save.stop.load(Ordering::Relaxed) {
                        let cur = seq_watch.load(Ordering::Relaxed);
                        if cur != saved_seq {
                            match pending_since {
                                Some((s, _)) if s != cur => pending_since = Some((cur, Instant::now())),
                                None => pending_since = Some((cur, Instant::now())),
                                Some((s, ts)) if ts.elapsed() >= Duration::from_millis(400) => {
                                    let _ = eng_win_save.persist();
                                    saved_seq = s;
                                    pending_since = None;
                                }
                                _ => {}
                            }
                        }
                        std::thread::sleep(Duration::from_millis(120));
                    }
                })
                .ok();

            let wake_handle = app.handle().clone();
            std::thread::Builder::new()
                .name("rgb-single-instance".into())
                .spawn(move || {
                    for mut stream in listener.incoming().flatten() {
                        let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
                        let _ = stream.set_write_timeout(Some(Duration::from_millis(500)));
                        let mut buf = [0u8; 32];
                        let n = stream.read(&mut buf).unwrap_or(0);
                        let msg = String::from_utf8_lossy(&buf[..n]);
                        let _ = stream.write_all(b"OK");
                        if msg.contains("SHOW") {
                            show_main_window(&wake_handle, &eng_wake);
                        }
                    }
                })
                .ok();
            Ok(())
        })
        .on_window_event(move |window, event| {
            match event {
                WindowEvent::CloseRequested { api, .. } => {
                    api.prevent_close();
                    let _ = window.hide();
                    set_ui_visible(window.app_handle(), &eng_events, false);
                }
                WindowEvent::Resized(phys_size) => {
                    let is_min = window.is_minimized().unwrap_or(false);
                    set_ui_visible(window.app_handle(), &eng_events, !is_min);
                    if win_ready.load(Ordering::Relaxed) && !is_min && phys_size.width > 0 && phys_size.height > 0 {
                        let is_max = window.is_maximized().unwrap_or(false);
                        let sf = window.scale_factor().unwrap_or(1.0).max(1.0);
                        let log = phys_size.to_logical::<f64>(sf);
                        if let Ok(mut st) = eng_events.store.write() {
                            st.window.maximized = is_max;
                            if !is_max {
                                st.window.width = log.width.round().max(520.0) as u32;
                                st.window.height = log.height.round().max(400.0) as u32;
                            }
                        }
                        win_save_seq_ev.fetch_add(1, Ordering::Relaxed);
                    }
                }
                WindowEvent::Moved(phys_pos) => {
                    let is_min = window.is_minimized().unwrap_or(false);
                    let is_max = window.is_maximized().unwrap_or(false);
                    if win_ready.load(Ordering::Relaxed) && !is_min && !is_max && phys_pos.x > -10000 && phys_pos.y > -10000 {
                        if let Ok(mut st) = eng_events.store.write() {
                            st.window.x = Some(phys_pos.x);
                            st.window.y = Some(phys_pos.y);
                        }
                        win_save_seq_ev.fetch_add(1, Ordering::Relaxed);
                    }
                }
                _ => {}
            }
        })
        .invoke_handler(tauri::generate_handler![
            remote::get_remote_info,
            remote::set_remote_settings,
            remote::start_remote_pairing,
            remote::revoke_remote_device,
            get_devices,
            set_device_name,
            set_device_hidden,
            get_store,
            get_telemetry,
            set_global_effect,
            set_group_effect,
            set_device_settings,
            set_device_order,
            set_led_colors,
            clear_all_led_overrides,
            set_audio_settings,
            switch_profile,
            save_profile_as,
            list_running_processes,
            rename_profile,
            delete_profile,
            duplicate_profile,
            set_default_profile,
            export_profile_json,
            import_profile_json,
            rename_group,
            delete_group,
            set_group_audio_excluded,
            flash_led,
            trigger_notify,
            export_hardware_layout,
            get_diagnostics,
            open_log_folder,
            set_swatches,
            reset_canvas_layout,
            set_chassis_box,
            set_chassis_scale,
            set_chassis_pos,
            set_screen_box,
            set_hardware_settings,
            set_automation_settings,
            set_update_settings,
            set_modules,
            set_smarthome_settings,
            discover_ha_lights,
            set_cooling_settings,
            apply_cooling_now,
            get_aio_telemetry,
            get_board_fans,
            set_board_fans,
            set_nanoleaf_settings,
            pair_nanoleaf_device,
            set_plugins_settings,
            set_plugin_approval,
            probe_openrgb_devices,
            list_plugins_cmd,
            create_sample_plugins_cmd,
            open_plugins_folder,
            forge_scan_local,
            forge_generate,
            forge_export,
            apply_hardware_now,
            scan_hardware,
            reset_and_scan_hardware,
            test_hardware,
            set_fans_leds,
            set_ram_order,
            get_app_version,
            get_load_notice,
            get_smarthome_notice,
            get_autostart,
            set_autostart,
            start_preview_stream,
            check_for_update,
            install_update,
            open_external_url,
        ])
        .build(tauri::generate_context!())
        .expect("Fehler beim Starten von Tauri")
        .run(move |_app, event| {
            if let RunEvent::Exit = event {
                let _ = eng_exit.persist();
                eng_exit.shutdown();
            }
        });
}

#[cfg(test)]
mod tests {
    use super::is_allowed_external_url;

    #[cfg(windows)]
    #[test]
    fn instance_lock_is_exclusive() {
        let name = format!("Local\\Lumen.Test.{}", std::process::id());
        assert!(super::instance::acquire(&name, 0));
        let other = name.clone();
        assert!(!std::thread::spawn(move || super::instance::acquire(&other, 0)).join().unwrap());
    }

    #[test]
    fn only_project_pages_may_be_opened() {
        assert!(is_allowed_external_url("https://github.com/napium/Lumen"));
        assert!(is_allowed_external_url("https://github.com/napium/Lumen/releases/tag/v0.7.5"));
        for bad in [
            "http://github.com/napium/Lumen",
            "https://github.com/napium/Lumen-fake",
            "https://github.com/napium/Lumen/../../evil",
            "https://github.com/napium/Lumen/&calc",
            "https://example.com/",
            "file:///C:/Windows/System32/calc.exe",
        ] {
            assert!(!is_allowed_external_url(bad), "{bad}");
        }
    }
}
