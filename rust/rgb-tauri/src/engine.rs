use crate::logger;
use crate::state::{device_anchor, device_effect_pos, load_card_specs, load_store, map_pos_to_screen, save_store, AutoRule, CoolingSettings, DeviceConfig, EffectConfig, HardwareCardSpec, ProfileStore};
use crate::system::{local_minutes_of_day, running_processes, start_power_monitor, SystemState};
use rgb_core::board::Board;
use rgb_core::discovery::{enumerate_unknown_rgb_hid, UnknownHidDevice};
use rgb_core::dualsense::DualSense;
use rgb_core::effects::{self, Boxed};
use rgb_core::gpu::Gpu;
use rgb_core::h150i::H150i;
use rgb_core::metrics::METRICS;
use rgb_core::nodecore::NodeCore;
use rgb_core::ram::Ram;
use rgb_core::vialrgb::VialRgb;
use rgb_core::{parse_color, player, scale, AioCoolingProfile, AioFanMode, AioPumpMode, AioTelemetry, Device, HardwareInfo, Rgb};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::f32::consts::PI;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use rgb_core::sync::{wait_timeout, Mutex, RwLock};
use std::sync::{Arc, Condvar};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

#[derive(Serialize, Clone)]
pub struct DeviceMeta {
    pub id: String,
    pub hw_id: String,
    pub label: String,
    pub connected: bool,
    pub led_count: usize,
    pub rate_hz: f32,
    /// Lokale LED-Koordinaten (0..1) innerhalb der Geräte-Kachel auf dem Canvas.
    pub local_leds: Vec<[f32; 2]>,
    pub default_canvas_pos: [f32; 2],
    pub slot_index: Option<usize>,
    pub led_offset: usize,
    /// Byte-Offset der ersten LED im Preview-RGB-Array (unabhängig von ausgeblendeten Geräten)
    pub rgb_base: usize,
}

#[derive(Serialize, Clone, Default)]
pub struct HwDiag {
    pub hw_id: String,
    pub connected: bool,
    pub write_latency_ms: f32,
    pub last_error: Option<String>,
    pub frames: u64,
    pub reconnects: u32,
}

#[derive(Serialize, Clone)]
pub struct DiagnosticsReport {
    pub log_path: String,
    pub logs: Vec<String>,
    pub hardware: Vec<HwDiag>,
}

#[derive(Serialize, Clone)]
pub struct PreviewPacket {
    /// Flaches RGB-Array: pro verbundenem Gerät `led_count * 3` Bytes in Reihenfolge von `slot_index`.
    pub rgb: Vec<u8>,
    pub connected_hw: Vec<String>,
    pub fps: f32,
    pub audio_active: bool,
    pub cpu: f32,
    pub gpu: f32,
    pub ram: f32,
    pub liquid: f32,
    pub bands: Vec<f32>,
    pub active_rule: Option<String>,
    pub temp_warning: bool,
    pub stealth_active: bool,
    pub room_colors: HashMap<String, Vec<[u8; 3]>>,
    pub screen_grid: Vec<u8>,
}

#[derive(Serialize, Clone)]
pub struct TelemetrySnapshot {
    pub fps: f32,
    pub connected_count: usize,
    pub total_count: usize,
    pub audio_active: bool,
    pub cpu: f32,
    pub gpu: f32,
    pub ram: f32,
    pub liquid: f32,
}

#[derive(Serialize, Clone)]
pub struct HardwareDeviceResult {
    pub hw_id: String,
    pub ok: bool,
    pub error: Option<String>,
}

#[derive(Serialize, Clone)]
pub struct HardwareApplyReport {
    pub results: Vec<HardwareDeviceResult>,
}

#[derive(Serialize, Clone)]
pub struct DiscoveredController {
    pub hw_id: String,
    pub label: String,
    pub connected: bool,
    pub newly_connected: bool,
    pub tested_ok: Option<bool>,
    pub test_error: Option<String>,
    pub product_name: String,
    pub protocol: String,
    pub bus_info: String,
    pub led_count: usize,
    pub last_error: Option<String>,
}

#[derive(Serialize, Clone)]
pub struct HardwareDiscoveryReport {
    pub supported: Vec<DiscoveredController>,
    pub unknown_usb: Vec<UnknownHidDevice>,
    pub fans_leds: usize,
    pub auto_test_new_hardware: bool,
}

const ALL_HW_IDS: &[&str] = &["board", "gpu", "fans", "ram", "aio", "pad", "macropad", "mouse"];

fn hw_family_label(hw_id: &str) -> &'static str {
    match hw_id {
        "board" => "Mainboard (Gigabyte ITE)",
        "gpu" => "GPU (Gigabyte RGB Fusion 2)",
        "fans" => "Lüfter (Corsair Lighting Node)",
        "ram" => "RAM (Corsair SMBus)",
        "aio" => "AIO-Pumpe (Corsair CoolIT)",
        "pad" => "Controller (Sony DualSense)",
        "macropad" => "Tastatur / Makropad (VialRGB)",
        "mouse" => "Maus (Logitech Lightspeed)",
        _ => "Gerät",
    }
}

fn open_single_device(hw_id: &str, fans_leds: usize) -> anyhow::Result<Box<dyn Device>> {
    match hw_id {
        "fans" => Ok(Box::new(NodeCore::open_with_leds(fans_leds)?)),
        "aio" => Ok(Box::new(H150i::open()?)),
        "board" => Ok(Box::new(Board::open()?)),
        "ram" => Ok(Box::new(Ram::open()?)),
        "gpu" => Ok(Box::new(Gpu::open()?)),
        "pad" => Ok(Box::new(DualSense::open()?)),
        "macropad" => Ok(Box::new(VialRgb::open_any()?)),
        "mouse" => Ok(Box::new(rgb_core::logitech::LogiMouse::open()?)),
        _ => Err(anyhow::anyhow!("Unbekannte Hardware-ID: {hw_id}")),
    }
}

fn vial_local_layout(d: &VialRgb) -> Vec<[f32; 2]> {
    macropad_layout_for(d)
}

fn macropad_layout_for(d: &dyn Device) -> Vec<[f32; 2]> {
    if d.led_count() >= 12 {
        macropad_1337_layout(d.led_count())
    } else {
        d.led_positions().into_iter().map(|(x, y)| [x.clamp(0.08, 0.92), (1.0 - y).clamp(0.12, 0.88)]).collect()
    }
}

/// 0xCB 1337: 8 Switch-LEDs im 3x3-Raster (Drehknopf oben rechts ohne LED) plus 4 Bodenplatten-LEDs zwischen den Keycaps.
fn macropad_1337_layout(count: usize) -> Vec<[f32; 2]> {
    let mut out = vec![[0.5, 0.5]; count];
    let slots: [(usize, [f32; 2]); 12] = [
        (3, [0.20, 0.28]),
        (1, [0.50, 0.28]),
        (8, [0.20, 0.52]),
        (6, [0.50, 0.52]),
        (4, [0.80, 0.52]),
        (11, [0.20, 0.74]),
        (10, [0.50, 0.74]),
        (9, [0.80, 0.74]),
        (2, [0.35, 0.40]),
        (0, [0.65, 0.40]),
        (7, [0.35, 0.63]),
        (5, [0.65, 0.63]),
    ];
    for (i, pos) in slots {
        out[i] = pos;
    }
    out
}

/// Lokale 2D-Koordinaten innerhalb der Geräte-Kachel (0..1) für eine anschauliche Canvas-Darstellung.
fn local_layout(id: &str, count: usize) -> Vec<[f32; 2]> {
    match id {
        "board" if count >= 7 => vec![
            [0.22, 0.25], // io
            [0.48, 0.16], // cpu_led
            [0.74, 0.68], // pch
            [0.34, 0.56], // pcie
            [0.24, 0.84], // led_c1
            [0.52, 0.86], // d_led1
            [0.72, 0.20], // d_led2
        ],
        "fans_rear" => {
            let n = count.max(1);
            (0..n)
                .map(|i| {
                    let a = 2.0 * PI * i as f32 / n as f32 - PI / 4.0;
                    [0.5 + 0.32 * a.cos(), 0.5 + 0.32 * a.sin()]
                })
                .collect()
        }
        "fans_top" => {
            let per = (count / 2).max(1);
            (0..count)
                .map(|i| {
                    let cx = if i < per { 0.744 } else { 0.256 };
                    let a = 2.0 * PI * (i % per) as f32 / per as f32 - PI / 4.0;
                    [cx + 0.1561 * a.cos(), 0.50 + 0.32 * a.sin()]
                })
                .collect()
        }
        "fans_front" => {
            let per = (count / 3).max(1);
            (0..count)
                .map(|i| {
                    let cy = match i / per {
                        0 => 0.8306,
                        1 => 0.50,
                        _ => 0.1694,
                    };
                    let a = 2.0 * PI * (i % per) as f32 / per as f32 - PI / 4.0;
                    [0.50 + 0.32 * a.cos(), cy + 0.1032 * a.sin()]
                })
                .collect()
        }
        "aio" => (0..count)
            .map(|i| {
                let a = 2.0 * PI * i as f32 / count.max(1) as f32;
                [0.5 + 0.34 * a.cos(), 0.5 + 0.34 * a.sin()]
            })
            .collect(),
        "ram" => {
            let sticks = (count / 10).max(1);
            let denom = (sticks - 1).max(1) as f32;
            (0..count)
                .map(|i| {
                    let stick = i / 10;
                    let led = i % 10;
                    let x = if sticks == 1 { 0.5 } else { 0.20 + 0.60 * (stick as f32 / denom) };
                    let y = 0.88 - 0.76 * (led as f32 / 9.0);
                    [x, y]
                })
                .collect()
        }
        "gpu" => (0..count)
            .map(|i| [0.14 + 0.72 * (i as f32 / (count.saturating_sub(1).max(1)) as f32), 0.5])
            .collect(),
        "macropad" if count >= 12 => macropad_1337_layout(count),
        _ => vec![[0.5, 0.5]; count.max(1)],
    }
}

fn to_aio_cooling(cfg: &CoolingSettings) -> AioCoolingProfile {
    let pump_mode = match cfg.pump_mode.as_str() {
        "quiet" => AioPumpMode::Quiet,
        "extreme" => AioPumpMode::Extreme,
        _ => AioPumpMode::Balanced,
    };
    let map_fan = |f: &crate::state::FanChannelCurve| -> AioFanMode {
        if f.mode == "fixed" {
            AioFanMode::Fixed(f.fixed_duty.min(100))
        } else {
            AioFanMode::Curve(f.points.iter().map(|p| (p[0], p[1])).collect())
        }
    };
    AioCoolingProfile {
        pump_mode,
        fans: [map_fan(&cfg.fans[0]), map_fan(&cfg.fans[1]), map_fan(&cfg.fans[2])],
    }
}

fn parse_time_range(s: &str) -> Option<(u16, u16)> {
    let mut parts = s.split('-');
    let parse_hm = |p: &str| -> Option<u16> {
        let mut hm = p.trim().split(':');
        let h = hm.next()?.parse::<u16>().ok()?;
        let m = hm.next()?.parse::<u16>().ok()?;
        (h < 24 && m < 60).then_some(h * 60 + m)
    };
    Some((parse_hm(parts.next()?)?, parse_hm(parts.next()?)?))
}

fn lerp_rgb(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let u = t.clamp(0.0, 1.0);
    let s = u * u * (3.0 - 2.0 * u);
    let mix = |x: u8, y: u8| ((x as f32) + ((y as f32) - (x as f32)) * s).round().clamp(0.0, 255.0) as u8;
    (mix(a.0, b.0), mix(a.1, b.1), mix(a.2, b.2))
}

fn blend_rgb(base: Rgb, over: Rgb, mode: &str, opacity: f32) -> Rgb {
    let op = opacity.clamp(0.0, 1.0);
    match mode {
        "add" => (
            (base.0 as f32 + over.0 as f32 * op).min(255.0) as u8,
            (base.1 as f32 + over.1 as f32 * op).min(255.0) as u8,
            (base.2 as f32 + over.2 as f32 * op).min(255.0) as u8,
        ),
        "mask" => {
            let m = |b: u8, o: u8| {
                let k = (o as f32 / 255.0) * op + (1.0 - op);
                (b as f32 * k).clamp(0.0, 255.0) as u8
            };
            (m(base.0, over.0), m(base.1, over.1), m(base.2, over.2))
        }
        "normal" | "alpha" | _ => lerp_rgb(base, over, op),
    }
}

fn calibrate_rgb(c: Rgb, gamma: f32, wb: [u8; 3]) -> Rgb {
    let g = gamma.clamp(0.5, 2.8);
    let adj = |v: u8, w: u8| {
        let lin = (v as f32 / 255.0).powf(g);
        (lin * (w as f32)).round().clamp(0.0, 255.0) as u8
    };
    if (g - 1.0).abs() < 0.01 && wb == [255, 255, 255] {
        return c;
    }
    (adj(c.0, wb[0]), adj(c.1, wb[1]), adj(c.2, wb[2]))
}

/// Effekt-Koordinaten zu einer Canvas-Position. Ambilight rechnet auf den Monitor um,
/// alle anderen Effekte nutzen den Raum mit nach oben zeigender Y-Achse.
fn effect_xy(effect: &str, canvas: [f32; 2], screen_box: Option<[f32; 4]>) -> (f32, f32) {
    if effect == "ambilight" {
        map_pos_to_screen(canvas, screen_box)
    } else {
        (canvas[0].clamp(0.0, 1.0), (1.0 - canvas[1]).clamp(0.0, 1.0))
    }
}

const CROSSFADE_MS: u64 = 380;
/// SDK-Sitzungen ohne Lebenszeichen verfallen nach dieser Zeit (wie bei Chroma und GameSense).
const EXTERNAL_TIMEOUT: Duration = Duration::from_secs(15);

pub struct Engine {
    pub store: RwLock<ProfileStore>,
    pub devices_meta: RwLock<Vec<DeviceMeta>>,
    pub card_specs: RwLock<Vec<HardwareCardSpec>>,
    pub connected_hw: RwLock<BTreeSet<String>>,
    pub hw_info: RwLock<HashMap<String, HardwareInfo>>,
    pub audio_active: AtomicBool,
    pub stealth_active: AtomicBool,
    pub temp_warning_active: AtomicBool,
    pub ui_visible: AtomicBool,
    pub stop: AtomicBool,
    pub preview_slots: Mutex<Vec<Vec<u8>>>,
    pub room_preview: Mutex<HashMap<String, Vec<[u8; 3]>>>,
    /// Vom Smart-Home-Worker berechnete Farben der übernommenen OpenRGB-Geräte (Schlüssel -> LEDs)
    pub openrgb_frames: Mutex<HashMap<String, Vec<Rgb>>>,
    pub fps_x10: AtomicU32,
    pub diag: Mutex<BTreeMap<String, HwDiag>>,
    pub hover_flash: RwLock<Option<(String, usize, Instant)>>,
    pub notify_flash: RwLock<Option<(Rgb, Instant, f32)>>,
    /// Farben der SDK-Emulatoren (Chroma, GameSense) je Quelle samt letztem Lebenszeichen
    pub external_output: RwLock<HashMap<&'static str, (Rgb, Instant)>>,
    pub external_blink: RwLock<BTreeSet<&'static str>>,
    pub sys_state: Arc<SystemState>,
    pub active_rule: RwLock<Option<String>>,
    pub manual_profile: RwLock<Option<String>>,
    app_handle: Mutex<Option<AppHandle>>,
    hw_apply_seq: AtomicU64,
    hw_apply_state: Mutex<(u64, HashMap<String, Result<(), String>>)>,
    hw_apply_cond: Condvar,
    probe_seq: AtomicU64,
    probe_state: Mutex<(u64, BTreeSet<String>)>,
    probe_cond: Condvar,
    test_seq: AtomicU64,
    test_requests: Mutex<HashMap<String, u64>>,
    test_results: Mutex<HashMap<String, (u64, Result<(), String>)>>,
    test_cond: Condvar,
    pub aio_telemetry: RwLock<Option<AioTelemetry>>,
    pub board_fans: RwLock<Option<rgb_core::superio::SuperIoSnapshot>>,
    /// Hinweis, falls die Profildatei beim Start wiederhergestellt werden musste.
    pub load_notice: Option<String>,
    /// Aktuelles Problem mit Home Assistant, das der Benutzer beheben muss
    pub smarthome_notice: Mutex<Option<String>>,
    cooling_seq: AtomicU64,
    cooling_result: Mutex<(u64, Result<(), String>)>,
    cooling_cond: Condvar,
    handles: Mutex<Vec<JoinHandle<()>>>,
}

impl Engine {
    pub fn start() -> Arc<Self> {
        let (store, load_notice) = load_store();
        if let Some(notice) = &load_notice {
            logger::warn(notice);
        }
        let fans_leds = store.hardware.fans_leds.clamp(1, 204);
        let card_specs = load_card_specs();
        let sys_state = SystemState::new();
        start_power_monitor(sys_state.clone());

        // Alle festen Hardware-Slots immer anlegen (für Hotplug & Auto-Reconnect)
        let fixed_specs: &[(&str, usize, f32)] = &[
            ("fans", fans_leds, 30.0),
            ("aio", 16, 20.0),
            ("board", 7, 8.0),
            ("ram", 40, 30.0),
            ("gpu", 5, 4.0),
        ];

        let mut meta = Vec::new();
        let mut active_devs: Vec<(String, usize, usize, f32, Option<Box<dyn Device>>)> = Vec::new();
        let mut initial_slots = Vec::new();
        let mut hw_slots: HashMap<String, (usize, usize, f32)> = HashMap::new();
        let mut connected_hw = BTreeSet::new();
        let mut hw_info_map: HashMap<String, HardwareInfo> = HashMap::new();
        let mut init_errors: HashMap<String, String> = HashMap::new();

        for &(hw_id, def_count, def_rate) in fixed_specs {
            let slot = initial_slots.len();
            let dev_opt = match open_single_device(hw_id, fans_leds) {
                Ok(d) => {
                    connected_hw.insert(hw_id.to_string());
                    hw_info_map.insert(hw_id.to_string(), d.info());
                    Some(d)
                }
                Err(e) => {
                    init_errors.insert(hw_id.to_string(), e.to_string());
                    None
                }
            };
            let (count, rate) = match &dev_opt {
                Some(d) => (d.led_count(), d.rate()),
                None => (def_count, def_rate),
            };
            initial_slots.push(vec![0u8; count * 3]);
            hw_slots.insert(hw_id.to_string(), (slot, count, rate));
            active_devs.push((hw_id.to_string(), slot, count, rate, dev_opt));
        }

        // Hotplug-Geräte bekommen immer einen eigenen Preview-Slot
        let pad_slot = initial_slots.len();
        initial_slots.push(vec![0u8; 3]);
        let initial_pad = match DualSense::open() {
            Ok(d) => {
                connected_hw.insert("pad".into());
                hw_info_map.insert("pad".into(), d.info());
                Some(d)
            }
            Err(e) => {
                init_errors.insert("pad".into(), e.to_string());
                None
            }
        };
        hw_slots.insert("pad".into(), (pad_slot, 1, 30.0));

        let macro_slot = initial_slots.len();
        let initial_macro = match VialRgb::open_any() {
            Ok(d) => {
                connected_hw.insert("macropad".into());
                hw_info_map.insert("macropad".into(), d.info());
                Some(d)
            }
            Err(e) => {
                init_errors.insert("macropad".into(), e.to_string());
                None
            }
        };
        let macro_count = initial_macro.as_ref().map(|d| d.led_count()).unwrap_or(12);
        initial_slots.push(vec![0u8; macro_count * 3]);
        hw_slots.insert("macropad".into(), (macro_slot, macro_count, 25.0));

        let mouse_slot = initial_slots.len();
        initial_slots.push(vec![0u8; 3]);
        let initial_mouse = match rgb_core::logitech::LogiMouse::open() {
            Ok(d) => {
                connected_hw.insert("mouse".into());
                hw_info_map.insert("mouse".into(), d.info());
                Some(d)
            }
            Err(e) => {
                init_errors.insert("mouse".into(), e.to_string());
                None
            }
        };
        hw_slots.insert("mouse".into(), (mouse_slot, 1, 20.0));

        let mut diag_map = BTreeMap::new();
        for spec in &card_specs {
            let slot_info = hw_slots.get(spec.hw_id.as_str()).copied();
            let is_conn = connected_hw.contains(&spec.hw_id);
            diag_map.entry(spec.hw_id.clone()).or_insert_with(|| HwDiag {
                hw_id: spec.hw_id.clone(),
                connected: is_conn,
                last_error: init_errors.get(&spec.hw_id).cloned(),
                ..Default::default()
            });
            meta.push(DeviceMeta {
                id: spec.id.clone(),
                hw_id: spec.hw_id.clone(),
                label: spec.label.clone(),
                connected: is_conn,
                led_count: spec.default_leds,
                rate_hz: slot_info.map(|s| s.2).unwrap_or(spec.default_rate),
                local_leds: local_layout(&spec.id, spec.default_leds),
                default_canvas_pos: spec.default_pos,
                slot_index: slot_info.map(|s| s.0),
                led_offset: spec.led_offset,
                rgb_base: 0,
            });
        }
        logger::info(&format!(
            "Hardware initialisiert: {} verbunden ({})",
            connected_hw.len(),
            connected_hw.iter().cloned().collect::<Vec<_>>().join(", ")
        ));

        let engine = Arc::new(Self {
            store: RwLock::new(store),
            devices_meta: RwLock::new(meta),
            card_specs: RwLock::new(card_specs.clone()),
            connected_hw: RwLock::new(connected_hw),
            hw_info: RwLock::new(hw_info_map),
            audio_active: AtomicBool::new(false),
            stealth_active: AtomicBool::new(false),
            temp_warning_active: AtomicBool::new(false),
            ui_visible: AtomicBool::new(true),
            stop: AtomicBool::new(false),
            preview_slots: Mutex::new(initial_slots),
            room_preview: Mutex::new(HashMap::new()),
            openrgb_frames: Mutex::new(HashMap::new()),
            fps_x10: AtomicU32::new(0),
            diag: Mutex::new(diag_map),
            hover_flash: RwLock::new(None),
            notify_flash: RwLock::new(None),
            external_output: RwLock::new(HashMap::new()),
            external_blink: RwLock::new(BTreeSet::new()),
            sys_state,
            active_rule: RwLock::new(None),
            manual_profile: RwLock::new(None),
            app_handle: Mutex::new(None),
            hw_apply_seq: AtomicU64::new(0),
            hw_apply_state: Mutex::new((0, HashMap::new())),
            hw_apply_cond: Condvar::new(),
            probe_seq: AtomicU64::new(0),
            probe_state: Mutex::new((0, BTreeSet::new())),
            probe_cond: Condvar::new(),
            test_seq: AtomicU64::new(0),
            test_requests: Mutex::new(HashMap::new()),
            test_results: Mutex::new(HashMap::new()),
            test_cond: Condvar::new(),
            aio_telemetry: RwLock::new(None),
            board_fans: RwLock::new(None),
            load_notice,
            smarthome_notice: Mutex::new(None),
            cooling_seq: AtomicU64::new(0),
            cooling_result: Mutex::new((0, Ok(()))),
            cooling_cond: Condvar::new(),
            handles: Mutex::new(Vec::new()),
        });

        // Dynamische LED-Anzahlen & Layouts für geöffnete Geräte beim Start abgleichen
        for (hw_id, slot, _, _, dev_opt) in &active_devs {
            if let Some(d) = dev_opt {
                engine.sync_device_meta(hw_id, *slot, d.as_ref());
            }
        }
        if let Some(d) = &initial_pad {
            engine.sync_device_meta("pad", pad_slot, d);
        }
        if let Some(d) = &initial_macro {
            engine.sync_device_meta("macropad", macro_slot, d);
        }
        if let Some(d) = &initial_mouse {
            engine.sync_device_meta("mouse", mouse_slot, d);
        }
        engine.apply_fans_led_layout(fans_leds);

        let mut handles = Vec::new();
        let t0 = Instant::now();

        // Mainboard-Lüfter (Super-I/O): Messwerte lesen und optional Kurven anwenden
        {
            let eng = engine.clone();
            if let Ok(h) = std::thread::Builder::new().name("rgb-boardfans".into()).spawn(move || board_fan_worker(eng)) {
                handles.push(h);
            }
        }

        // Überwachungs-Thread: Auto-Audio, Power/Lock-Stealth, Regel-Engine & METRICS-Bedarf
        {
            let eng = engine.clone();
            if let Ok(h) = std::thread::Builder::new().name("rgb-supervisor".into()).spawn(move || {
                let mut last_sound: Option<Instant> = None;
                let mut active_needs: BTreeSet<String> = BTreeSet::new();
                let mut last_rule_eval = Instant::now() - Duration::from_secs(5);
                let mut last_metrics_start = Instant::now();
                while !eng.stop.load(Ordering::Relaxed) {
                    let (auto_audio, audio_gain, player_name, stop_delay, lock_stealth, temp_warn, rules, needed) = {
                        let st = eng.store.read().unwrap();
                        let p = st.active();
                        let mut needs = BTreeSet::new();
                        // System-Telemetrie (CPU/RAM) immer aktiv halten, GPU solange sie jemand braucht
                        needs.insert("sys".to_string());
                        let phone_active = st.remote.enabled && st.remote.devices.iter().any(|d| now_unix().saturating_sub(d.last_seen_unix) < 10);
                        if eng.ui_visible.load(Ordering::Relaxed) || phone_active || fans_need_gpu(&st.board_fans) {
                            needs.insert("gpu".to_string());
                        }
                        if p.auto_audio {
                            for n in effects::needs(&p.audio_mode) {
                                needs.insert((*n).to_string());
                            }
                        }
                        let mut add_eff = |e: &EffectConfig| {
                            for n in effects::needs(&e.effect) {
                                needs.insert((*n).to_string());
                            }
                            if let Some(ov) = &e.overlay {
                                if ov.enabled {
                                    for n in effects::needs(&ov.effect) {
                                        needs.insert((*n).to_string());
                                    }
                                }
                            }
                        };
                        add_eff(&p.global);
                        for g in p.groups.values() {
                            add_eff(g);
                        }
                        for d in p.devices.values() {
                            if let Some(ov) = &d.override_effect {
                                add_eff(ov);
                            }
                        }
                        (
                            p.auto_audio,
                            p.audio_gain,
                            p.player.clone(),
                            p.stop_delay,
                            st.automation.lock_stealth,
                            st.automation.temp_warning_c,
                            st.automation.rules.clone(),
                            needs,
                        )
                    };
                    METRICS.set_audio_gain(audio_gain);

                    let stealth = lock_stealth && eng.sys_state.is_stealth();
                    eng.stealth_active.store(stealth, Ordering::Relaxed);
                    eng.temp_warning_active.store(temp_warn > 0.0 && METRICS.liquid() >= temp_warn, Ordering::Relaxed);

                    if last_rule_eval.elapsed() >= Duration::from_secs(2) {
                        last_rule_eval = Instant::now();
                        eng.evaluate_rules(&rules);
                    }

                    if !stealth && auto_audio {
                        if let Ok(true) = player::player_active(&player_name) {
                            last_sound = Some(Instant::now());
                        }
                    } else {
                        last_sound = None;
                    }
                    // Ohne Audio-Capture (z. B. macOS) würde der Audio-Effekt alle Geräte nur abdunkeln
                    let music = !stealth
                        && auto_audio
                        && METRICS.audio_available()
                        && last_sound.is_some_and(|t| t.elapsed() < Duration::from_secs_f32(stop_delay.max(0.5)));
                    eng.audio_active.store(music, Ordering::Relaxed);

                    // Eine abgebrochene GPU-Messung mit Abstand neu starten
                    let gpu_lost = needed.contains("gpu") && !METRICS.gpu_running() && last_metrics_start.elapsed() >= Duration::from_secs(10);
                    if needed != active_needs || gpu_lost {
                        let refs: Vec<&str> = needed.iter().map(String::as_str).collect();
                        METRICS.restart_keeping_gpu(&refs);
                        active_needs = needed;
                        last_metrics_start = Instant::now();
                    }
                    std::thread::sleep(Duration::from_millis(300));
                }
                METRICS.stop();
            }) {
                handles.push(h);
            }
        }

        // Pro Hardware-Controller ein dedizierter Worker mit Auto-Reconnect
        let fps_owner_slot = active_devs.first().map(|(_, s, _, _, _)| *s);
        for (hw_id, slot, def_count, def_rate, initial_dev) in active_devs {
            let eng = engine.clone();

            if let Ok(h) = std::thread::Builder::new().name(format!("rgb-{hw_id}")).spawn(move || {
                let mut dev_opt = initial_dev;
                let mut hw_positions = dev_opt
                    .as_ref()
                    .map(|d| d.led_positions())
                    .unwrap_or_else(|| vec![(0.5, 0.5); def_count]);
                let period = Duration::from_secs_f32(1.0 / def_rate.max(1.0));
                let mut cached_fx: HashMap<String, (String, Option<Boxed>)> = HashMap::new();
                let mut cached_ov: HashMap<String, (String, Option<Boxed>)> = HashMap::new();
                let mut prev_colors = vec![(0u8, 0u8, 0u8); hw_positions.len()];
                let mut seg_transition_keys: HashMap<String, String> = HashMap::new();
                let mut fade_from: Option<(Instant, Vec<Rgb>)> = None;
                let mut frame_count: u32 = 0;
                let mut fps_window = Instant::now();
                let mut seen_hw_seq = eng.hw_apply_seq.load(Ordering::Relaxed);
                let mut seen_cooling_seq = eng.cooling_seq.load(Ordering::Relaxed);
                let mut cooling_init_done = false;
                let mut seen_probe_seq = eng.probe_seq.load(Ordering::Relaxed);
                let mut seen_epoch = eng.sys_state.reconnect_epoch.load(Ordering::Relaxed);
                let mut last_probe = Instant::now() - Duration::from_secs(5);
                let mut consec_errors = 0u32;
                let mut last_written: Vec<Rgb> = Vec::new();
                let mut last_write_at = Instant::now();
                let mut applied_ram_order: Option<Vec<usize>> = None;

                while !eng.stop.load(Ordering::Relaxed) {
                    let cur_epoch = eng.sys_state.reconnect_epoch.load(Ordering::Relaxed);
                    if cur_epoch != seen_epoch {
                        seen_epoch = cur_epoch;
                        if let Some(mut old) = dev_opt.take() {
                            let _ = old.close();
                        }
                        eng.set_hw_connected(&hw_id, false);
                        last_probe = Instant::now() - Duration::from_secs(5);
                    }

                    let req_probe = eng.probe_seq.load(Ordering::Relaxed);
                    let force_probe = req_probe != seen_probe_seq;
                    if force_probe {
                        seen_probe_seq = req_probe;
                    }

                    if dev_opt.is_none() {
                        let req_seq = eng.hw_apply_seq.load(Ordering::Relaxed);
                        if req_seq != seen_hw_seq {
                            seen_hw_seq = req_seq;
                            eng.record_hw_apply(req_seq, &hw_id, Err(anyhow::anyhow!("{hw_id} nicht verbunden")));
                        }
                        if force_probe || last_probe.elapsed() >= Duration::from_millis(2000) {
                            last_probe = Instant::now();
                            let desired_fans = eng.store.read().unwrap().hardware.fans_leds.clamp(1, 204);
                            match open_single_device(&hw_id, desired_fans) {
                                Ok(d) => {
                                    hw_positions = d.led_positions();
                                    prev_colors.resize(hw_positions.len(), (0, 0, 0));
                                    fade_from = None;
                                    eng.sync_device_meta(&hw_id, slot, d.as_ref());
                                    dev_opt = Some(d);
                                    consec_errors = 0;
                                    eng.set_hw_connected(&hw_id, true);
                                }
                                Err(e) => {
                                    if force_probe {
                                        eng.set_hw_error(&hw_id, e.to_string());
                                    }
                                }
                            }
                        }
                        if force_probe {
                            eng.record_probe_done(req_probe, &hw_id);
                        }
                        if dev_opt.is_none() {
                            std::thread::sleep(Duration::from_millis(120));
                            continue;
                        }
                    } else if force_probe {
                        eng.record_probe_done(req_probe, &hw_id);
                    }

                    if hw_id == "fans" {
                        let desired_fans = eng.store.read().unwrap().hardware.fans_leds.clamp(1, 204);
                        if let Some(ref mut d) = dev_opt {
                            if d.led_count() != desired_fans && d.set_led_count(desired_fans).is_ok() {
                                hw_positions = d.led_positions();
                                prev_colors.resize(hw_positions.len(), (0, 0, 0));
                                fade_from = None;
                                eng.sync_device_meta("fans", slot, d.as_ref());
                                eng.apply_fans_led_layout(desired_fans);
                            }
                        }
                    }

                    if hw_id == "ram" {
                        let want = eng.store.read().unwrap().hardware.ram_order.clone();
                        if let Some(ref mut d) = dev_opt {
                            if applied_ram_order.as_ref() != Some(&want) {
                                d.set_order(&want);
                                applied_ram_order = Some(want);
                            }
                        } else {
                            applied_ram_order = None;
                        }
                    }

                    if let Some(t_seq) = eng.take_test_request(&hw_id) {
                        if let Some(ref mut d) = dev_opt {
                            let res = run_device_test(d.as_mut(), &eng, slot);
                            eng.record_test_result(&hw_id, t_seq, res);
                        }
                    }

                    let req_seq = eng.hw_apply_seq.load(Ordering::Relaxed);
                    if req_seq != seen_hw_seq {
                        seen_hw_seq = req_seq;
                        if let Some(ref mut d) = dev_opt {
                            let hw_cfg = eng.store.read().unwrap().hardware.resolve(&hw_id).to_core();
                            let res = d.apply_hardware(&hw_cfg, true);
                            eng.record_hw_apply(req_seq, &hw_id, res);
                        }
                    }

                    if hw_id == "aio" {
                        let req_cool = eng.cooling_seq.load(Ordering::Relaxed);
                        let (apply_on_start, cooling_enabled, cooling_cfg) = {
                            let st = eng.store.read().unwrap();
                            (st.cooling.apply_on_start, st.modules.h150i_cooling, st.cooling.clone())
                        };
                        let should_apply_start = !cooling_init_done && cooling_enabled && apply_on_start && dev_opt.is_some();
                        if req_cool != seen_cooling_seq || should_apply_start {
                            cooling_init_done = true;
                            if req_cool != seen_cooling_seq {
                                seen_cooling_seq = req_cool;
                            }
                            if let Some(ref mut d) = dev_opt {
                                let res = if cooling_enabled {
                                    d.apply_cooling(&to_aio_cooling(&cooling_cfg))
                                } else {
                                    Err(anyhow::anyhow!("H150i-Cooling-Modul ist deaktiviert"))
                                };
                                if req_cool > 0 {
                                    eng.record_cooling_result(req_cool, res);
                                }
                            } else if req_cool > 0 {
                                eng.record_cooling_result(req_cool, Err(anyhow::anyhow!("AIO nicht verbunden")));
                            }
                        }
                    }

                    let frame_start = Instant::now();
                    let audio_on = eng.audio_active.load(Ordering::Relaxed);
                    let stealth_on = eng.stealth_active.load(Ordering::Relaxed);
                    let temp_warn_on = eng.temp_warning_active.load(Ordering::Relaxed);
                    let total_leds = hw_positions.len();
                    let mut colors = vec![(0u8, 0u8, 0u8); total_leds];
                    let t = t0.elapsed().as_secs_f32();
                    let mut any_mode_changed = false;
                    let flash_hit = eng.active_flash();
                    let notify_hit = eng.active_notify();
                    let ext_hit = eng.active_external();
                    let segments = eng.segments_for_hw(&hw_id);

                    for (spec, local) in &segments {
                        let (prof_name, dev_cfg, eff_cfg, screen_box): (String, DeviceConfig, EffectConfig, Option<[f32; 4]>) = {
                            let st = eng.store.read().unwrap();
                            let prof = st.active();
                            let d_cfg = prof.devices.get(&spec.id).cloned().unwrap_or_default();
                            let mut eff = if let Some(ov) = &d_cfg.override_effect {
                                ov.clone()
                            } else if !d_cfg.group.is_empty() {
                                prof.groups.get(&d_cfg.group).cloned().unwrap_or_else(|| prof.global.clone())
                            } else {
                                prof.global.clone()
                            };
                            let group_audio_ok = d_cfg.group.is_empty() || !prof.audio_excluded_groups.contains(&d_cfg.group);
                            if audio_on && d_cfg.enabled && group_audio_ok {
                                eff.effect = prof.audio_mode.clone();
                                eff.brightness = prof.global.brightness;
                                eff.overlay = None;
                            }
                            (prof.name.clone(), d_cfg, eff, st.screen_box)
                        };

                        let t_key = format!("{prof_name}|{audio_on}|{stealth_on}|{}|{}", eff_cfg.effect, dev_cfg.enabled);
                        if seg_transition_keys.get(&spec.id).is_some_and(|k| k != &t_key) {
                            any_mode_changed = true;
                        }
                        seg_transition_keys.insert(spec.id.clone(), t_key);

                        let key = format!("{}|{}|{}|{}", eff_cfg.effect, eff_cfg.color, eff_cfg.speed, eff_cfg.gradient_stops.join(","));
                        let need_rebuild = cached_fx.get(&spec.id).is_none_or(|(k, _)| k != &key);
                        if need_rebuild {
                            let color = if eff_cfg.color.is_empty() {
                                None
                            } else {
                                parse_color(&eff_cfg.color).ok()
                            };
                            let stops: Vec<Rgb> = eff_cfg.gradient_stops.iter().filter_map(|s| parse_color(s).ok()).collect();
                            let fx = effects::make_with_stops(&eff_cfg.effect, color, &stops, eff_cfg.speed, &METRICS);
                            cached_fx.insert(spec.id.clone(), (key, fx));
                        }
                        let fx_opt = cached_fx.get(&spec.id).and_then(|(_, f)| f.as_ref());

                        // Optionaler Overlay-Layer (Compositor)
                        let ov_opt = if let Some(ov) = eff_cfg.overlay.as_ref().filter(|o| o.enabled) {
                            let okey = format!("{}|{}|{}", ov.effect, ov.color, ov.speed);
                            if cached_ov.get(&spec.id).is_none_or(|(k, _)| k != &okey) {
                                let ocol = if ov.color.is_empty() { None } else { parse_color(&ov.color).ok() };
                                let ofx = effects::make(&ov.effect, ocol, ov.speed, &METRICS);
                                cached_ov.insert(spec.id.clone(), (okey, ofx));
                            }
                            cached_ov.get(&spec.id).and_then(|(_, f)| f.as_ref()).map(|f| (ov, f))
                        } else {
                            None
                        };

                        let eff_br = ((eff_cfg.brightness as u16 * dev_cfg.brightness as u16) / 255) as u8;
                        let cpos = device_effect_pos(
                            device_anchor(&dev_cfg, &spec.id, &spec.hw_id),
                            dev_cfg.canvas_pos.unwrap_or(spec.default_pos),
                            screen_box,
                        );

                        for local_i in 0..spec.default_leds {
                            let hw_i = spec.led_offset + local_i;
                            if hw_i >= total_leds {
                                break;
                            }
                            let rgb: Rgb = if flash_hit.as_ref().is_some_and(|(fid, fi)| fid == &spec.id && *fi == local_i) {
                                (255, 255, 255)
                            } else if stealth_on || !dev_cfg.enabled {
                                (0, 0, 0)
                            } else if let Some(c) = ext_hit {
                                scale(c, eff_br)
                            } else if let Some(hex) = dev_cfg.led_overrides.get(&local_i) {
                                let base = parse_color(hex).unwrap_or((0, 0, 0));
                                scale(base, eff_br)
                            } else if let Some(fx) = fx_opt {
                                let exact_tetris = (eff_cfg.effect == "tetris" && hw_id == "ram")
                                    || (eff_cfg.effect == "tetris_fans" && hw_id == "fans");
                                // Position im Raum (Canvas), daraus die Effekt-Koordinaten
                                let loc = local.get(local_i).copied().unwrap_or([0.5, 0.5]);
                                let canvas = [
                                    (cpos[0] + (loc[0] - 0.5) * spec.canvas_span[0]).clamp(0.0, 1.0),
                                    (cpos[1] + (loc[1] - 0.5) * spec.canvas_span[1]).clamp(0.0, 1.0),
                                ];
                                let (x, y) = if exact_tetris {
                                    hw_positions[hw_i]
                                } else {
                                    effect_xy(&eff_cfg.effect, canvas, screen_box)
                                };
                                let (rx, ry) = if exact_tetris {
                                    (x, y)
                                } else {
                                    match eff_cfg.direction.as_str() {
                                        "backward" => (1.0 - x, y),
                                        "vertical" => (y, x),
                                        _ => (x, y),
                                    }
                                };
                                let mut base_c = fx(t, rx, ry, &hw_id);
                                if let Some((ov_cfg, ov_fx)) = ov_opt {
                                    let (x, y) = if exact_tetris { (x, y) } else { effect_xy(&ov_cfg.effect, canvas, screen_box) };
                                    let (ox, oy) = match ov_cfg.direction.as_str() {
                                        "backward" => (1.0 - x, y),
                                        "vertical" => (y, x),
                                        _ => (x, y),
                                    };
                                    let over_c = ov_fx(t, ox, oy, &hw_id);
                                    base_c = blend_rgb(base_c, over_c, &ov_cfg.blend_mode, ov_cfg.opacity);
                                }
                                scale(base_c, eff_br)
                            } else {
                                (0, 0, 0)
                            };
                            let mut final_c = calibrate_rgb(rgb, dev_cfg.gamma, dev_cfg.white_balance);
                            if temp_warn_on && (hw_id == "fans" || hw_id == "aio") && !stealth_on {
                                let pulse = 0.5 + 0.5 * (t * 6.0).sin();
                                final_c = lerp_rgb(final_c, (255, 24, 16), 0.35 + 0.45 * pulse);
                            }
                            if let Some((ncol, nstrength)) = notify_hit {
                                final_c = lerp_rgb(final_c, ncol, nstrength);
                            }
                            colors[hw_i] = final_c;
                        }
                    }

                    if any_mode_changed {
                        fade_from = Some((Instant::now(), prev_colors.clone()));
                    }
                    if let Some((started, ref from)) = fade_from {
                        let frac = started.elapsed().as_secs_f32() / (CROSSFADE_MS as f32 / 1000.0);
                        if frac < 1.0 && from.len() == total_leds {
                            for i in 0..total_leds {
                                colors[i] = lerp_rgb(from[i], colors[i], frac);
                            }
                        } else {
                            fade_from = None;
                        }
                    }
                    prev_colors = colors.clone();

                    let mut raw_bytes = Vec::with_capacity(total_leds * 3);
                    for &rgb in &colors {
                        raw_bytes.extend_from_slice(&[rgb.0, rgb.1, rgb.2]);
                    }

                    if let Ok(mut slots) = eng.preview_slots.lock() {
                        if let Some(s) = slots.get_mut(slot) {
                            *s = raw_bytes;
                        }
                    }

                    let wr_start = Instant::now();
                    let unchanged = last_written == colors && wr_start.duration_since(last_write_at) < Duration::from_millis(1000);
                    if let Some(ref mut d) = dev_opt.as_mut().filter(|_| !unchanged) {
                        last_write_at = wr_start;
                        last_written.clone_from(&colors);
                        if let Err(e) = d.show_colors(&colors) {
                            let msg = e.to_string();
                            logger::warn(&format!("{hw_id}: {msg}"));
                            eng.record_hw_frame(&hw_id, wr_start.elapsed().as_secs_f32() * 1000.0, Some(msg));
                            consec_errors += 1;
                            if consec_errors >= 5 {
                                dev_opt = None;
                                eng.set_hw_connected(&hw_id, false);
                                last_probe = Instant::now();
                            } else {
                                std::thread::sleep(Duration::from_millis(300));
                            }
                        } else {
                            consec_errors = 0;
                            eng.record_hw_frame(&hw_id, wr_start.elapsed().as_secs_f32() * 1000.0, None);
                            if hw_id == "aio" {
                                if let Ok(Some(tel)) = d.cooling_status() {
                                    *eng.aio_telemetry.write().unwrap() = Some(tel);
                                }
                            }
                        }
                    }

                    if Some(slot) == fps_owner_slot {
                        frame_count += 1;
                        let dt = fps_window.elapsed().as_secs_f32();
                        if dt >= 0.5 {
                            eng.fps_x10.store(((frame_count as f32 / dt) * 10.0) as u32, Ordering::Relaxed);
                            frame_count = 0;
                            fps_window = Instant::now();
                        }
                    }

                    std::thread::sleep(period.saturating_sub(frame_start.elapsed()));
                }

                if let Some(mut d) = dev_opt {
                    let (apply_on_exit, hw_cfg) = {
                        let st = eng.store.read().unwrap();
                        (st.hardware.apply_on_exit, st.hardware.resolve(&hw_id).to_core())
                    };
                    if apply_on_exit {
                        if let Err(e) = d.apply_hardware(&hw_cfg, false) {
                            eprintln!("[-] {hw_id} Hardware-Exit: {e}");
                            let _ = d.close();
                        }
                    } else {
                        let _ = d.close();
                    }
                }
            }) {
                handles.push(h);
            }
        }

        // Dedizierter Hotplug-Worker für den DualSense-Controller ("pad")
        {
            let eng = engine.clone();
            let spec = card_specs
                .iter()
                .find(|s| s.id == "pad")
                .cloned()
                .unwrap_or_else(|| HardwareCardSpec { id: "pad".into(), hw_id: "pad".into(), default_pos: [0.16, 0.78], ..Default::default() });
            if let Ok(h) = std::thread::Builder::new().name("rgb-pad".into()).spawn(move || {
                let mut pad_dev = initial_pad;
                let mut last_probe = Instant::now() - Duration::from_secs(5);
                let mut cached_key = String::new();
                let mut cached_fx: Option<Boxed> = None;
                let mut prev_rgb = (0u8, 0u8, 0u8);
                let mut last_tkey = String::new();
                let mut fade_from: Option<(Instant, Rgb)> = None;
                let period = Duration::from_secs_f32(1.0 / 30.0);
                let mut seen_hw_seq = eng.hw_apply_seq.load(Ordering::Relaxed);
                let mut seen_probe_seq = eng.probe_seq.load(Ordering::Relaxed);

                while !eng.stop.load(Ordering::Relaxed) {
                    let frame_start = Instant::now();
                    let req_probe = eng.probe_seq.load(Ordering::Relaxed);
                    let force_probe = req_probe != seen_probe_seq;
                    if force_probe {
                        seen_probe_seq = req_probe;
                    }
                    if pad_dev.is_none() {
                        let req_seq = eng.hw_apply_seq.load(Ordering::Relaxed);
                        if req_seq != seen_hw_seq {
                            seen_hw_seq = req_seq;
                            eng.record_hw_apply(req_seq, "pad", Err(anyhow::anyhow!("DualSense nicht verbunden")));
                        }
                        if force_probe || last_probe.elapsed() >= Duration::from_millis(15000) {
                            last_probe = Instant::now();
                            match DualSense::open() {
                                Ok(d) => {
                                    if d.set_color((0, 0, 0)).is_ok() {
                                        eng.sync_device_meta("pad", pad_slot, &d);
                                        pad_dev = Some(d);
                                        eng.set_hw_connected("pad", true);
                                    }
                                }
                                Err(e) => {
                                    if force_probe {
                                        eng.set_hw_error("pad", e.to_string());
                                    }
                                }
                            }
                        }
                        if force_probe {
                            eng.record_probe_done(req_probe, "pad");
                        }
                        if pad_dev.is_none() {
                            std::thread::sleep(Duration::from_millis(120));
                            continue;
                        }
                    } else if force_probe {
                        eng.record_probe_done(req_probe, "pad");
                    }

                    if let Some(t_seq) = eng.take_test_request("pad") {
                        if let Some(ref mut d) = pad_dev {
                            let res = run_device_test(d, &eng, pad_slot);
                            eng.record_test_result("pad", t_seq, res);
                        }
                    }

                    let req_seq = eng.hw_apply_seq.load(Ordering::Relaxed);
                    if req_seq != seen_hw_seq {
                        seen_hw_seq = req_seq;
                        if let Some(ref mut d) = pad_dev {
                            let hw_cfg = eng.store.read().unwrap().hardware.resolve("pad").to_core();
                            let res = d.apply_hardware(&hw_cfg, true);
                            eng.record_hw_apply(req_seq, "pad", res);
                        }
                    }

                    let audio_on = eng.audio_active.load(Ordering::Relaxed);
                    let stealth_on = eng.stealth_active.load(Ordering::Relaxed);
                    let notify_hit = eng.active_notify();
                    let ext_hit = eng.active_external();
                    let (prof_name, dev_cfg, eff_cfg, screen_box): (String, DeviceConfig, EffectConfig, Option<[f32; 4]>) = {
                        let st = eng.store.read().unwrap();
                        let prof = st.active();
                        let d_cfg = prof.devices.get("pad").cloned().unwrap_or_default();
                        let mut eff = if let Some(ov) = &d_cfg.override_effect {
                            ov.clone()
                        } else if !d_cfg.group.is_empty() {
                            prof.groups.get(&d_cfg.group).cloned().unwrap_or_else(|| prof.global.clone())
                        } else {
                            prof.global.clone()
                        };
                        let group_audio_ok = d_cfg.group.is_empty() || !prof.audio_excluded_groups.contains(&d_cfg.group);
                        if audio_on && d_cfg.enabled && group_audio_ok {
                            eff.effect = prof.audio_mode.clone();
                            eff.brightness = prof.global.brightness;
                        }
                        (prof.name.clone(), d_cfg, eff, st.screen_box)
                    };

                    let tkey = format!("{prof_name}|{audio_on}|{stealth_on}|{}|{}", eff_cfg.effect, dev_cfg.enabled);
                    if !last_tkey.is_empty() && last_tkey != tkey {
                        fade_from = Some((Instant::now(), prev_rgb));
                    }
                    last_tkey = tkey;

                    let key = format!("{}|{}|{}|{}", eff_cfg.effect, eff_cfg.color, eff_cfg.speed, eff_cfg.gradient_stops.join(","));
                    if key != cached_key || cached_fx.is_none() {
                        let color = if eff_cfg.color.is_empty() { None } else { parse_color(&eff_cfg.color).ok() };
                        let stops: Vec<Rgb> = eff_cfg.gradient_stops.iter().filter_map(|s| parse_color(s).ok()).collect();
                        cached_fx = effects::make_with_stops(&eff_cfg.effect, color, &stops, eff_cfg.speed, &METRICS);
                        cached_key = key;
                    }

                    let eff_br = ((eff_cfg.brightness as u16 * dev_cfg.brightness as u16) / 255) as u8;
                    let cpos = device_effect_pos(
                        device_anchor(&dev_cfg, &spec.id, &spec.hw_id),
                        dev_cfg.canvas_pos.unwrap_or(spec.default_pos),
                        screen_box,
                    );
                    let t = t0.elapsed().as_secs_f32();
                    let flash_hit = eng.active_flash();
                    let mut rgb: Rgb = if flash_hit.as_ref().is_some_and(|(fid, fi)| fid == "pad" && *fi == 0) {
                        (255, 255, 255)
                    } else if stealth_on || !dev_cfg.enabled {
                        (0, 0, 0)
                    } else if let Some(c) = ext_hit {
                        scale(c, eff_br)
                    } else if let Some(hex) = dev_cfg.led_overrides.get(&0) {
                        scale(parse_color(hex).unwrap_or((0, 0, 0)), eff_br)
                    } else if let Some(fx) = &cached_fx {
                        let (x, y) = if eff_cfg.effect == "ambilight" {
                            map_pos_to_screen(cpos, screen_box)
                        } else {
                            (cpos[0].clamp(0.0, 1.0), (1.0 - cpos[1]).clamp(0.0, 1.0))
                        };
                        let (rx, ry) = match eff_cfg.direction.as_str() {
                            "backward" => (1.0 - x, y),
                            "vertical" => (y, x),
                            _ => (x, y),
                        };
                        scale(fx(t, rx, ry, "pad"), eff_br)
                    } else {
                        (0, 0, 0)
                    };
                    rgb = calibrate_rgb(rgb, dev_cfg.gamma, dev_cfg.white_balance);
                    if let Some((ncol, nstrength)) = notify_hit {
                        rgb = lerp_rgb(rgb, ncol, nstrength);
                    }

                    if let Some((started, from)) = fade_from {
                        let frac = started.elapsed().as_secs_f32() / (CROSSFADE_MS as f32 / 1000.0);
                        if frac < 1.0 {
                            rgb = lerp_rgb(from, rgb, frac);
                        } else {
                            fade_from = None;
                        }
                    }
                    prev_rgb = rgb;

                    if let Ok(mut slots) = eng.preview_slots.lock() {
                        if let Some(s) = slots.get_mut(pad_slot) {
                            *s = vec![rgb.0, rgb.1, rgb.2];
                        }
                    }

                    if let Some(ref mut d) = pad_dev {
                        if d.show_colors(&[rgb]).is_err() {
                            pad_dev = None;
                            eng.set_hw_connected("pad", false);
                            last_probe = Instant::now();
                            if let Ok(mut slots) = eng.preview_slots.lock() {
                                if let Some(s) = slots.get_mut(pad_slot) {
                                    *s = vec![0, 0, 0];
                                }
                            }
                        }
                    }

                    std::thread::sleep(period.saturating_sub(frame_start.elapsed()));
                }
                if let Some(mut d) = pad_dev {
                    let (apply_on_exit, hw_cfg) = {
                        let st = eng.store.read().unwrap();
                        (st.hardware.apply_on_exit, st.hardware.resolve("pad").to_core())
                    };
                    if apply_on_exit {
                        let _ = d.apply_hardware(&hw_cfg, false);
                    } else {
                        let _ = d.close();
                    }
                }
            }) {
                handles.push(h);
            }
        }

        // Dedizierter Hotplug-Worker für Logitech-Lightspeed-Mäuse ("mouse", 1 LED)
        {
            let eng = engine.clone();
            let spec = card_specs
                .iter()
                .find(|s| s.id == "mouse")
                .cloned()
                .unwrap_or_else(|| HardwareCardSpec { id: "mouse".into(), hw_id: "mouse".into(), default_pos: [0.30, 0.82], ..Default::default() });
            if let Ok(h) = std::thread::Builder::new().name("rgb-mouse".into()).spawn(move || {
                let mut dev = initial_mouse;
                let mut last_probe = Instant::now() - Duration::from_secs(5);
                let mut cached_key = String::new();
                let mut cached_fx: Option<Boxed> = None;
                let mut prev_rgb = (0u8, 0u8, 0u8);
                let mut last_tkey = String::new();
                let mut fade_from: Option<(Instant, Rgb)> = None;
                let period = Duration::from_secs_f32(1.0 / 20.0);
                let mut seen_hw_seq = eng.hw_apply_seq.load(Ordering::Relaxed);
                let mut seen_probe_seq = eng.probe_seq.load(Ordering::Relaxed);

                while !eng.stop.load(Ordering::Relaxed) {
                    let frame_start = Instant::now();
                    let req_probe = eng.probe_seq.load(Ordering::Relaxed);
                    let force_probe = req_probe != seen_probe_seq;
                    if force_probe {
                        seen_probe_seq = req_probe;
                    }
                    if dev.is_none() {
                        let req_seq = eng.hw_apply_seq.load(Ordering::Relaxed);
                        if req_seq != seen_hw_seq {
                            seen_hw_seq = req_seq;
                            eng.record_hw_apply(req_seq, "mouse", Err(anyhow::anyhow!("Maus nicht verbunden")));
                        }
                        if force_probe || last_probe.elapsed() >= Duration::from_millis(15000) {
                            last_probe = Instant::now();
                            match rgb_core::logitech::LogiMouse::open() {
                                Ok(d) => {
                                    if d.set_color((0, 0, 0)).is_ok() {
                                        eng.sync_device_meta("mouse", mouse_slot, &d);
                                        dev = Some(d);
                                        eng.set_hw_connected("mouse", true);
                                    }
                                }
                                Err(e) => {
                                    if force_probe {
                                        eng.set_hw_error("mouse", e.to_string());
                                    }
                                }
                            }
                        }
                        if force_probe {
                            eng.record_probe_done(req_probe, "mouse");
                        }
                        if dev.is_none() {
                            std::thread::sleep(Duration::from_millis(120));
                            continue;
                        }
                    } else if force_probe {
                        eng.record_probe_done(req_probe, "mouse");
                    }

                    if let Some(t_seq) = eng.take_test_request("mouse") {
                        if let Some(ref mut d) = dev {
                            let res = run_device_test(d, &eng, mouse_slot);
                            eng.record_test_result("mouse", t_seq, res);
                        }
                    }

                    let req_seq = eng.hw_apply_seq.load(Ordering::Relaxed);
                    if req_seq != seen_hw_seq {
                        seen_hw_seq = req_seq;
                        if let Some(ref mut d) = dev {
                            let hw_cfg = eng.store.read().unwrap().hardware.resolve("mouse").to_core();
                            let res = d.apply_hardware(&hw_cfg, true);
                            eng.record_hw_apply(req_seq, "mouse", res);
                        }
                    }

                    let audio_on = eng.audio_active.load(Ordering::Relaxed);
                    let stealth_on = eng.stealth_active.load(Ordering::Relaxed);
                    let notify_hit = eng.active_notify();
                    let ext_hit = eng.active_external();
                    let (prof_name, dev_cfg, eff_cfg, screen_box): (String, DeviceConfig, EffectConfig, Option<[f32; 4]>) = {
                        let st = eng.store.read().unwrap();
                        let prof = st.active();
                        let d_cfg = prof.devices.get("mouse").cloned().unwrap_or_default();
                        let mut eff = if let Some(ov) = &d_cfg.override_effect {
                            ov.clone()
                        } else if !d_cfg.group.is_empty() {
                            prof.groups.get(&d_cfg.group).cloned().unwrap_or_else(|| prof.global.clone())
                        } else {
                            prof.global.clone()
                        };
                        let group_audio_ok = d_cfg.group.is_empty() || !prof.audio_excluded_groups.contains(&d_cfg.group);
                        if audio_on && d_cfg.enabled && group_audio_ok {
                            eff.effect = prof.audio_mode.clone();
                            eff.brightness = prof.global.brightness;
                        }
                        (prof.name.clone(), d_cfg, eff, st.screen_box)
                    };

                    let tkey = format!("{prof_name}|{audio_on}|{stealth_on}|{}|{}", eff_cfg.effect, dev_cfg.enabled);
                    if !last_tkey.is_empty() && last_tkey != tkey {
                        fade_from = Some((Instant::now(), prev_rgb));
                    }
                    last_tkey = tkey;

                    let key = format!("{}|{}|{}|{}", eff_cfg.effect, eff_cfg.color, eff_cfg.speed, eff_cfg.gradient_stops.join(","));
                    if key != cached_key || cached_fx.is_none() {
                        let color = if eff_cfg.color.is_empty() { None } else { parse_color(&eff_cfg.color).ok() };
                        let stops: Vec<Rgb> = eff_cfg.gradient_stops.iter().filter_map(|s| parse_color(s).ok()).collect();
                        cached_fx = effects::make_with_stops(&eff_cfg.effect, color, &stops, eff_cfg.speed, &METRICS);
                        cached_key = key;
                    }

                    let eff_br = ((eff_cfg.brightness as u16 * dev_cfg.brightness as u16) / 255) as u8;
                    let cpos = device_effect_pos(
                        device_anchor(&dev_cfg, &spec.id, &spec.hw_id),
                        dev_cfg.canvas_pos.unwrap_or(spec.default_pos),
                        screen_box,
                    );
                    let t = t0.elapsed().as_secs_f32();
                    let flash_hit = eng.active_flash();
                    let mut rgb: Rgb = if flash_hit.as_ref().is_some_and(|(fid, fi)| fid == "mouse" && *fi == 0) {
                        (255, 255, 255)
                    } else if stealth_on || !dev_cfg.enabled {
                        (0, 0, 0)
                    } else if let Some(c) = ext_hit {
                        scale(c, eff_br)
                    } else if let Some(hex) = dev_cfg.led_overrides.get(&0) {
                        scale(parse_color(hex).unwrap_or((0, 0, 0)), eff_br)
                    } else if let Some(fx) = &cached_fx {
                        let (x, y) = if eff_cfg.effect == "ambilight" {
                            map_pos_to_screen(cpos, screen_box)
                        } else {
                            (cpos[0].clamp(0.0, 1.0), (1.0 - cpos[1]).clamp(0.0, 1.0))
                        };
                        let (rx, ry) = match eff_cfg.direction.as_str() {
                            "backward" => (1.0 - x, y),
                            "vertical" => (y, x),
                            _ => (x, y),
                        };
                        scale(fx(t, rx, ry, "mouse"), eff_br)
                    } else {
                        (0, 0, 0)
                    };
                    rgb = calibrate_rgb(rgb, dev_cfg.gamma, dev_cfg.white_balance);
                    if let Some((ncol, nstrength)) = notify_hit {
                        rgb = lerp_rgb(rgb, ncol, nstrength);
                    }
                    if let Some((started, from)) = fade_from {
                        let frac = started.elapsed().as_secs_f32() / (CROSSFADE_MS as f32 / 1000.0);
                        if frac < 1.0 {
                            rgb = lerp_rgb(from, rgb, frac);
                        } else {
                            fade_from = None;
                        }
                    }
                    prev_rgb = rgb;

                    if let Ok(mut slots) = eng.preview_slots.lock() {
                        if let Some(s) = slots.get_mut(mouse_slot) {
                            *s = vec![rgb.0, rgb.1, rgb.2];
                        }
                    }

                    if let Some(ref mut d) = dev {
                        if d.show_colors(&[rgb]).is_err() {
                            dev = None;
                            eng.set_hw_connected("mouse", false);
                            last_probe = Instant::now();
                            if let Ok(mut slots) = eng.preview_slots.lock() {
                                if let Some(s) = slots.get_mut(mouse_slot) {
                                    *s = vec![0, 0, 0];
                                }
                            }
                        }
                    }

                    std::thread::sleep(period.saturating_sub(frame_start.elapsed()));
                }
                if let Some(mut d) = dev {
                    let (apply_on_exit, hw_cfg) = {
                        let st = eng.store.read().unwrap();
                        (st.hardware.apply_on_exit, st.hardware.resolve("mouse").to_core())
                    };
                    if apply_on_exit {
                        let _ = d.apply_hardware(&hw_cfg, false);
                    } else {
                        let _ = d.close();
                    }
                }
            }) {
                handles.push(h);
            }
        }

        // Dedizierter Hotplug-Worker für VialRGB-Tastaturen / Makropads ("macropad")
        {
            let eng = engine.clone();
            let spec = card_specs
                .iter()
                .find(|s| s.id == "macropad")
                .cloned()
                .unwrap_or_else(|| HardwareCardSpec { id: "macropad".into(), hw_id: "macropad".into(), default_leds: 12, default_pos: [0.80, 0.78], canvas_span: [0.14, 0.12], ..Default::default() });
            if let Ok(h) = std::thread::Builder::new().name("rgb-macropad".into()).spawn(move || {
                let mut macro_dev = initial_macro;
                let mut last_probe = Instant::now() - Duration::from_secs(5);
                let mut cached_key = String::new();
                let mut cached_fx: Option<Boxed> = None;
                let mut macro_leds = macro_dev.as_ref().map(|d| d.led_count()).unwrap_or(12);
                let mut local = macro_dev
                    .as_ref()
                    .map(|d| vial_local_layout(d))
                    .unwrap_or_else(|| local_layout("macropad", 12));
                let mut prev_colors = vec![(0u8, 0u8, 0u8); macro_leds];
                let mut last_tkey = String::new();
                let mut fade_from: Option<(Instant, Vec<Rgb>)> = None;
                let period = Duration::from_secs_f32(1.0 / 25.0);
                let mut seen_hw_seq = eng.hw_apply_seq.load(Ordering::Relaxed);
                let mut seen_probe_seq = eng.probe_seq.load(Ordering::Relaxed);
                let mut mp_last: Vec<Rgb> = Vec::new();
                let mut mp_at = Instant::now();

                while !eng.stop.load(Ordering::Relaxed) {
                    let frame_start = Instant::now();
                    let req_probe = eng.probe_seq.load(Ordering::Relaxed);
                    let force_probe = req_probe != seen_probe_seq;
                    if force_probe {
                        seen_probe_seq = req_probe;
                    }
                    if macro_dev.is_none() {
                        let req_seq = eng.hw_apply_seq.load(Ordering::Relaxed);
                        if req_seq != seen_hw_seq {
                            seen_hw_seq = req_seq;
                            eng.record_hw_apply(req_seq, "macropad", Err(anyhow::anyhow!("Kein VialRGB-Gerät verbunden")));
                        }
                        if force_probe || last_probe.elapsed() >= Duration::from_millis(4000) {
                            last_probe = Instant::now();
                            match VialRgb::open_any() {
                                Ok(d) => {
                                    macro_leds = d.led_count();
                                    local = vial_local_layout(&d);
                                    prev_colors = vec![(0u8, 0u8, 0u8); macro_leds];
                                    fade_from = None;
                                    eng.sync_device_meta("macropad", macro_slot, &d);
                                    macro_dev = Some(d);
                                    eng.set_hw_connected("macropad", true);
                                }
                                Err(e) => {
                                    if force_probe {
                                        eng.set_hw_error("macropad", e.to_string());
                                    }
                                }
                            }
                        }
                        if force_probe {
                            eng.record_probe_done(req_probe, "macropad");
                        }
                        if macro_dev.is_none() {
                            std::thread::sleep(Duration::from_millis(120));
                            continue;
                        }
                    } else if force_probe {
                        eng.record_probe_done(req_probe, "macropad");
                    }

                    if let Some(t_seq) = eng.take_test_request("macropad") {
                        if let Some(ref mut d) = macro_dev {
                            let res = run_device_test(d, &eng, macro_slot);
                            eng.record_test_result("macropad", t_seq, res);
                        }
                    }

                    let req_seq = eng.hw_apply_seq.load(Ordering::Relaxed);
                    if req_seq != seen_hw_seq {
                        seen_hw_seq = req_seq;
                        if let Some(ref mut d) = macro_dev {
                            let hw_cfg = eng.store.read().unwrap().hardware.resolve("macropad").to_core();
                            let res = d.apply_hardware(&hw_cfg, true);
                            eng.record_hw_apply(req_seq, "macropad", res);
                        }
                    }

                    let audio_on = eng.audio_active.load(Ordering::Relaxed);
                    let stealth_on = eng.stealth_active.load(Ordering::Relaxed);
                    let notify_hit = eng.active_notify();
                    let ext_hit = eng.active_external();
                    let (prof_name, dev_cfg, eff_cfg, screen_box): (String, DeviceConfig, EffectConfig, Option<[f32; 4]>) = {
                        let st = eng.store.read().unwrap();
                        let prof = st.active();
                        let d_cfg = prof.devices.get("macropad").cloned().unwrap_or_default();
                        let mut eff = if let Some(ov) = &d_cfg.override_effect {
                            ov.clone()
                        } else if !d_cfg.group.is_empty() {
                            prof.groups.get(&d_cfg.group).cloned().unwrap_or_else(|| prof.global.clone())
                        } else {
                            prof.global.clone()
                        };
                        let group_audio_ok = d_cfg.group.is_empty() || !prof.audio_excluded_groups.contains(&d_cfg.group);
                        if audio_on && d_cfg.enabled && group_audio_ok {
                            eff.effect = prof.audio_mode.clone();
                            eff.brightness = prof.global.brightness;
                        }
                        (prof.name.clone(), d_cfg, eff, st.screen_box)
                    };

                    let tkey = format!("{prof_name}|{audio_on}|{stealth_on}|{}|{}", eff_cfg.effect, dev_cfg.enabled);
                    if !last_tkey.is_empty() && last_tkey != tkey {
                        fade_from = Some((Instant::now(), prev_colors.clone()));
                    }
                    last_tkey = tkey;

                    let key = format!("{}|{}|{}|{}", eff_cfg.effect, eff_cfg.color, eff_cfg.speed, eff_cfg.gradient_stops.join(","));
                    if key != cached_key || cached_fx.is_none() {
                        let color = if eff_cfg.color.is_empty() { None } else { parse_color(&eff_cfg.color).ok() };
                        let stops: Vec<Rgb> = eff_cfg.gradient_stops.iter().filter_map(|s| parse_color(s).ok()).collect();
                        cached_fx = effects::make_with_stops(&eff_cfg.effect, color, &stops, eff_cfg.speed, &METRICS);
                        cached_key = key;
                    }

                    let eff_br = ((eff_cfg.brightness as u16 * dev_cfg.brightness as u16) / 255) as u8;
                    let cpos = device_effect_pos(
                        device_anchor(&dev_cfg, &spec.id, &spec.hw_id),
                        dev_cfg.canvas_pos.unwrap_or(spec.default_pos),
                        screen_box,
                    );
                    let t = t0.elapsed().as_secs_f32();
                    let mut colors = Vec::with_capacity(macro_leds);
                    let mut raw = Vec::with_capacity(macro_leds * 3);
                    let flash_hit = eng.active_flash();

                    for i in 0..macro_leds {
                        let mut rgb: Rgb = if flash_hit.as_ref().is_some_and(|(fid, fi)| fid == "macropad" && *fi == i) {
                            (255, 255, 255)
                        } else if stealth_on || !dev_cfg.enabled {
                            (0, 0, 0)
                        } else if let Some(c) = ext_hit {
                            scale(c, eff_br)
                        } else if let Some(hex) = dev_cfg.led_overrides.get(&i) {
                            scale(parse_color(hex).unwrap_or((0, 0, 0)), eff_br)
                        } else if let Some(fx) = &cached_fx {
                            let loc = local.get(i).copied().unwrap_or([0.5, 0.5]);
                            let raw_x = (cpos[0] + (loc[0] - 0.5) * spec.canvas_span[0]).clamp(0.0, 1.0);
                            let raw_y_c = (cpos[1] + (loc[1] - 0.5) * spec.canvas_span[1]).clamp(0.0, 1.0);
                            let (x, y) = if eff_cfg.effect == "ambilight" {
                                map_pos_to_screen([raw_x, raw_y_c], screen_box)
                            } else {
                                (raw_x, (1.0 - raw_y_c).clamp(0.0, 1.0))
                            };
                            let (rx, ry) = match eff_cfg.direction.as_str() {
                                "backward" => (1.0 - x, y),
                                "vertical" => (y, x),
                                _ => (x, y),
                            };
                            scale(fx(t, rx, ry, "macropad"), eff_br)
                        } else {
                            (0, 0, 0)
                        };
                        rgb = calibrate_rgb(rgb, dev_cfg.gamma, dev_cfg.white_balance);
                        if let Some((ncol, nstrength)) = notify_hit {
                            rgb = lerp_rgb(rgb, ncol, nstrength);
                        }
                        colors.push(rgb);
                    }

                    if let Some((started, ref from)) = fade_from {
                        let frac = started.elapsed().as_secs_f32() / (CROSSFADE_MS as f32 / 1000.0);
                        if frac < 1.0 && from.len() == colors.len() {
                            for i in 0..colors.len() {
                                colors[i] = lerp_rgb(from[i], colors[i], frac);
                            }
                        } else {
                            fade_from = None;
                        }
                    }
                    prev_colors = colors.clone();
                    for &rgb in &colors {
                        raw.extend_from_slice(&[rgb.0, rgb.1, rgb.2]);
                    }

                    if let Ok(mut slots) = eng.preview_slots.lock() {
                        if let Some(s) = slots.get_mut(macro_slot) {
                            *s = raw;
                        }
                    }

                    let mp_due = mp_last != colors && mp_at.elapsed() >= Duration::from_millis(80) || mp_at.elapsed() >= Duration::from_millis(1000);
                    if let Some(ref mut d) = macro_dev.as_mut().filter(|_| mp_due) {
                        mp_at = Instant::now();
                        mp_last.clone_from(&colors);
                        if let Err(e) = d.show_colors(&colors) {
                            logger::warn(&format!("macropad: {e}"));
                            macro_dev = None;
                            eng.set_hw_connected("macropad", false);
                            last_probe = Instant::now();
                            if let Ok(mut slots) = eng.preview_slots.lock() {
                                if let Some(s) = slots.get_mut(macro_slot) {
                                    *s = vec![0u8; macro_leds * 3];
                                }
                            }
                        }
                    }

                    std::thread::sleep(period.saturating_sub(frame_start.elapsed()));
                }
                if let Some(mut d) = macro_dev {
                    let (apply_on_exit, hw_cfg) = {
                        let st = eng.store.read().unwrap();
                        (st.hardware.apply_on_exit, st.hardware.resolve("macropad").to_core())
                    };
                    if apply_on_exit {
                        let _ = d.apply_hardware(&hw_cfg, false);
                    } else {
                        let _ = d.close();
                    }
                }
            }) {
                handles.push(h);
            }
        }

        *engine.handles.lock().unwrap() = handles;
        engine
    }

    pub fn set_hw_connected(&self, hw_id: &str, connected: bool) {
        if let Ok(mut set) = self.connected_hw.write() {
            let prev = set.contains(hw_id);
            if connected {
                set.insert(hw_id.to_string());
                if !prev {
                    logger::info(&format!("{hw_id} verbunden"));
                }
            } else {
                set.remove(hw_id);
                if prev {
                    logger::warn(&format!("{hw_id} getrennt"));
                }
            }
        }
        if let Ok(mut diag) = self.diag.lock() {
            if let Some(d) = diag.get_mut(hw_id) {
                if connected && !d.connected {
                    d.reconnects += 1;
                }
                d.connected = connected;
            }
        }
    }

    pub fn record_hw_frame(&self, hw_id: &str, latency_ms: f32, err: Option<String>) {
        if let Ok(mut diag) = self.diag.lock() {
            if let Some(d) = diag.get_mut(hw_id) {
                d.frames += 1;
                d.write_latency_ms = latency_ms;
                if err.is_some() {
                    d.last_error = err;
                }
            }
        }
    }

    pub fn trigger_flash(&self, device_id: String, led_index: usize) {
        if let Ok(mut f) = self.hover_flash.write() {
            *f = Some((device_id, led_index, Instant::now() + Duration::from_millis(350)));
        }
    }

    pub fn active_flash(&self) -> Option<(String, usize)> {
        if let Ok(f) = self.hover_flash.read() {
            if let Some((ref id, idx, until)) = *f {
                if Instant::now() < until {
                    return Some((id.clone(), idx));
                }
            }
        }
        None
    }

    pub fn trigger_notify_flash(&self, color: Rgb, duration_ms: u64) {
        let dur = duration_ms.clamp(120, 4000) as f32 / 1000.0;
        if let Ok(mut n) = self.notify_flash.write() {
            *n = Some((color, Instant::now(), dur));
        }
    }

    pub fn active_notify(&self) -> Option<(Rgb, f32)> {
        if let Ok(n) = self.notify_flash.read() {
            if let Some((col, started, dur)) = *n {
                let el = started.elapsed().as_secs_f32();
                if el < dur {
                    // Schneller Peak, sanftes Ausblenden
                    let strength = (1.0 - el / dur).powf(1.5);
                    return Some((col, strength));
                }
            }
        }
        None
    }

    pub fn set_external(&self, source: &'static str, color: Option<Rgb>) {
        if let Ok(mut m) = self.external_output.write() {
            match color {
                Some(col) => {
                    m.insert(source, (col, Instant::now()));
                }
                None => {
                    m.remove(source);
                }
            }
        }
    }

    pub fn external_heartbeat(&self, source: &'static str) {
        if let Ok(mut m) = self.external_output.write() {
            if let Some((_, seen)) = m.get_mut(source) {
                *seen = Instant::now();
            }
        }
    }

    /// Jüngste Farbe einer SDK-Quelle, solange deren Sitzung nicht abgelaufen ist
    pub fn active_external(&self) -> Option<Rgb> {
        let m = self.external_output.read().ok()?;
        let (src, (col, _)) = m
            .iter()
            .filter(|(_, (_, seen))| seen.elapsed() < EXTERNAL_TIMEOUT)
            .max_by_key(|(_, (_, seen))| *seen)?;
        if self.external_blink.read().ok()?.contains(src) {
            let ms = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_millis());
            // In der Aus-Phase scheint der normale Effekt durch
            if (ms / 350) % 2 == 1 {
                return None;
            }
        }
        Some(*col)
    }

    /// Lässt die Farbe einer externen Quelle blinken statt dauerhaft leuchten
    pub fn set_external_blink(&self, source: &'static str, blink: bool) {
        if let Ok(mut s) = self.external_blink.write() {
            if blink {
                s.insert(source);
            } else {
                s.remove(source);
            }
        }
    }

    pub fn set_smarthome_notice(&self, notice: Option<String>) {
        *self.smarthome_notice.lock().unwrap() = notice.clone();
        if let (Some(text), Some(app)) = (notice, self.app_handle.lock().unwrap().as_ref()) {
            let _ = app.emit("lumen-notice", text);
        }
    }

    pub fn set_app_handle(&self, app: AppHandle) {
        if let Ok(mut h) = self.app_handle.lock() {
            *h = Some(app);
        }
    }

    pub fn evaluate_rules(&self, rules: &[AutoRule]) {
        // Profile mit "Automatisch starten bei" wirken wie Prozess-Regeln (nach den manuellen Regeln)
        let mut all_rules = rules.to_vec();
        for p in self.store.read().unwrap().profiles.iter().filter(|p| !p.game_exe.trim().is_empty()) {
            all_rules.push(AutoRule {
                id: format!("game-{}", p.name),
                enabled: true,
                name: format!("Spiel: {}", p.name),
                kind: "process".into(),
                match_value: p.game_exe.clone(),
                profile_name: p.name.clone(),
            });
        }
        let rules = all_rules.as_slice();
        if rules.iter().all(|r| !r.enabled) {
            if let Some(prev) = self.manual_profile.write().unwrap().take() {
                *self.active_rule.write().unwrap() = None;
                let mut st = self.store.write().unwrap();
                if st.profiles.iter().any(|p| p.name == prev) {
                    st.switch_profile(&prev);
                }
                drop(st);
                if let Some(app) = self.app_handle.lock().unwrap().as_ref() {
                    let _ = app.emit("store-updated", ());
                }
            }
            return;
        }

        let procs = if rules.iter().any(|r| r.enabled && r.kind == "process") {
            running_processes()
        } else {
            BTreeSet::new()
        };
        let mins = local_minutes_of_day();
        let liq = METRICS.liquid();

        let matched = rules.iter().find(|r| {
            if !r.enabled {
                return false;
            }
            match r.kind.as_str() {
                "process" => r
                    .match_value
                    .split([',', ';'])
                    .map(|s| s.trim().to_ascii_lowercase())
                    .filter(|s| !s.is_empty())
                    .any(|p| procs.contains(&p)),
                "temp" => r.match_value.trim().replace(',', ".").parse::<f32>().is_ok_and(|th| liq >= th),
                "time" => parse_time_range(&r.match_value).is_some_and(|(a, b)| {
                    if a <= b {
                        mins >= a && mins < b
                    } else {
                        mins >= a || mins < b
                    }
                }),
                _ => false,
            }
        });

        let mut changed = false;
        if let Some(rule) = matched {
            let cur_rule = self.active_rule.read().unwrap().clone();
            if cur_rule.as_deref() != Some(&rule.name) {
                let mut st = self.store.write().unwrap();
                if st.profiles.iter().any(|p| p.name == rule.profile_name) {
                    if self.manual_profile.read().unwrap().is_none() {
                        *self.manual_profile.write().unwrap() = Some(st.active_profile.clone());
                    }
                    if st.active_profile != rule.profile_name {
                        st.switch_profile(&rule.profile_name);
                        changed = true;
                    }
                    *self.active_rule.write().unwrap() = Some(rule.name.clone());
                    logger::info(&format!("Regel '{}' aktiv -> Profil '{}'", rule.name, rule.profile_name));
                }
            }
        } else if self.active_rule.read().unwrap().is_some() {
            *self.active_rule.write().unwrap() = None;
            if let Some(prev) = self.manual_profile.write().unwrap().take() {
                let mut st = self.store.write().unwrap();
                if st.profiles.iter().any(|p| p.name == prev) && st.active_profile != prev {
                    st.switch_profile(&prev);
                    changed = true;
                    logger::info("Keine Regel mehr aktiv -> vorheriges Profil wiederhergestellt");
                }
            }
        }

        if changed {
            if let Some(app) = self.app_handle.lock().unwrap().as_ref() {
                let _ = app.emit("store-updated", ());
            }
        }
    }

    pub fn diagnostics(&self) -> DiagnosticsReport {
        let hardware = self
            .diag
            .lock()
            .map(|m| m.values().cloned().collect())
            .unwrap_or_default();
        DiagnosticsReport {
            log_path: logger::log_path().display().to_string(),
            logs: logger::recent_lines(),
            hardware,
        }
    }

    pub fn set_hw_error(&self, hw_id: &str, err: String) {
        if let Ok(mut diag) = self.diag.lock() {
            if let Some(d) = diag.get_mut(hw_id) {
                d.last_error = Some(err);
            }
        }
    }

    pub fn sync_device_meta(&self, hw_id: &str, slot: usize, dev: &dyn Device) {
        let info = dev.info();
        let count = dev.led_count();
        if let Ok(mut map) = self.hw_info.write() {
            map.insert(hw_id.to_string(), info.clone());
        }
        if let Ok(mut diag) = self.diag.lock() {
            if let Some(d) = diag.get_mut(hw_id) {
                d.last_error = None;
            }
        }
        if let Ok(mut slots) = self.preview_slots.lock() {
            if let Some(s) = slots.get_mut(slot) {
                if s.len() != count * 3 {
                    *s = vec![0u8; count * 3];
                }
            }
        }
        if hw_id == "ram" {
            if let Ok(mut specs) = self.card_specs.write() {
                for s in specs.iter_mut().filter(|s| s.hw_id == "ram") {
                    s.default_leds = count;
                }
            }
            if let Ok(mut meta) = self.devices_meta.write() {
                for m in meta.iter_mut().filter(|m| m.hw_id == "ram") {
                    m.led_count = count;
                    m.local_leds = local_layout("ram", count);
                    m.label = info.product_name.clone();
                }
            }
        } else if hw_id == "macropad" {
            let locs: Vec<[f32; 2]> = macropad_layout_for(dev);
            if let Ok(mut specs) = self.card_specs.write() {
                for s in specs.iter_mut().filter(|s| s.hw_id == "macropad") {
                    s.default_leds = count;
                    s.label = info.product_name.clone();
                }
            }
            if let Ok(mut meta) = self.devices_meta.write() {
                for m in meta.iter_mut().filter(|m| m.hw_id == "macropad") {
                    m.led_count = count;
                    m.local_leds = locs.clone();
                    m.label = info.product_name.clone();
                }
            }
        } else if hw_id == "gpu" || hw_id == "aio" {
            if let Ok(mut meta) = self.devices_meta.write() {
                for m in meta.iter_mut().filter(|m| m.hw_id == hw_id) {
                    if !info.product_name.is_empty() {
                        m.label = info.product_name.clone();
                    }
                }
            }
        }
    }

    pub fn apply_fans_led_layout(&self, total_leds: usize) {
        let total = total_leds.clamp(6, 204);
        if !total.is_multiple_of(6) {
            return;
        }
        let per = total / 6;
        let updates = [
            ("fans_front", per * 3, 0usize),
            ("fans_rear", per, per * 3),
            ("fans_top", per * 2, per * 4),
        ];
        if let Ok(mut specs) = self.card_specs.write() {
            for s in specs.iter_mut() {
                if let Some(&(_, cnt, off)) = updates.iter().find(|&&(id, _, _)| id == s.id) {
                    s.default_leds = cnt;
                    s.led_offset = off;
                }
            }
        }
        if let Ok(mut meta) = self.devices_meta.write() {
            for m in meta.iter_mut() {
                if let Some(&(id, cnt, off)) = updates.iter().find(|&&(id, _, _)| id == m.id) {
                    m.led_count = cnt;
                    m.led_offset = off;
                    m.local_leds = local_layout(id, cnt);
                }
            }
        }
    }

    pub fn segments_for_hw(&self, hw_id: &str) -> Vec<(HardwareCardSpec, Vec<[f32; 2]>)> {
        self.card_specs
            .read()
            .unwrap()
            .iter()
            .filter(|s| s.hw_id == hw_id)
            .cloned()
            .map(|s| {
                let loc = local_layout(&s.id, s.default_leds);
                (s, loc)
            })
            .collect()
    }

    pub fn record_probe_done(&self, seq: u64, hw_id: &str) {
        if let Ok(mut st) = self.probe_state.lock() {
            if st.0 != seq {
                st.0 = seq;
                st.1.clear();
            }
            st.1.insert(hw_id.to_string());
            self.probe_cond.notify_all();
        }
    }

    pub fn take_test_request(&self, hw_id: &str) -> Option<u64> {
        let mut reqs = self.test_requests.lock().ok()?;
        reqs.remove(hw_id)
    }

    pub fn record_test_result(&self, hw_id: &str, seq: u64, res: anyhow::Result<()>) {
        if let Ok(mut map) = self.test_results.lock() {
            map.insert(hw_id.to_string(), (seq, res.map_err(|e| e.to_string())));
            self.test_cond.notify_all();
        }
    }

    pub fn test_hardware_ids(&self, hw_ids: &[String]) -> Vec<HardwareDeviceResult> {
        let connected = self.connected_hw.read().unwrap().clone();
        let mut requested = Vec::new();
        let seq = self.test_seq.fetch_add(1, Ordering::SeqCst) + 1;
        {
            let mut reqs = self.test_requests.lock().unwrap();
            for hw_id in hw_ids {
                if connected.contains(hw_id) {
                    reqs.insert(hw_id.clone(), seq);
                    requested.push(hw_id.clone());
                }
            }
        }
        if requested.is_empty() {
            return hw_ids
                .iter()
                .map(|hw_id| HardwareDeviceResult {
                    hw_id: hw_id.clone(),
                    ok: false,
                    error: Some("Gerät nicht verbunden".into()),
                })
                .collect();
        }

        let deadline = Instant::now() + Duration::from_secs(8);
        let mut res_map = self.test_results.lock().unwrap();
        while !requested
            .iter()
            .all(|id| res_map.get(id).is_some_and(|(s, _)| *s == seq))
        {
            let Some(rem) = deadline.checked_duration_since(Instant::now()) else {
                break;
            };
            let (next, wait_res) = wait_timeout(&self.test_cond, res_map, rem);
            res_map = next;
            if wait_res.timed_out() {
                break;
            }
        }

        hw_ids
            .iter()
            .map(|hw_id| {
                if !connected.contains(hw_id) {
                    HardwareDeviceResult {
                        hw_id: hw_id.clone(),
                        ok: false,
                        error: Some("Gerät nicht verbunden".into()),
                    }
                } else if let Some((s, r)) = res_map.get(hw_id) {
                    if *s == seq {
                        match r {
                            Ok(()) => HardwareDeviceResult { hw_id: hw_id.clone(), ok: true, error: None },
                            Err(e) => HardwareDeviceResult { hw_id: hw_id.clone(), ok: false, error: Some(e.clone()) },
                        }
                    } else {
                        HardwareDeviceResult { hw_id: hw_id.clone(), ok: false, error: Some("Zeitüberschreitung".into()) }
                    }
                } else {
                    HardwareDeviceResult { hw_id: hw_id.clone(), ok: false, error: Some("Zeitüberschreitung".into()) }
                }
            })
            .collect()
    }

    pub fn rescan_hardware(&self) -> HardwareDiscoveryReport {
        let prev_connected = self.connected_hw.read().unwrap().clone();
        let seq = self.probe_seq.fetch_add(1, Ordering::SeqCst) + 1;
        let deadline = Instant::now() + Duration::from_millis(3200);
        {
            let mut st = self.probe_state.lock().unwrap();
            while !ALL_HW_IDS.iter().all(|id| st.0 == seq && st.1.contains(*id)) {
                let Some(rem) = deadline.checked_duration_since(Instant::now()) else {
                    break;
                };
                let (next, wait_res) = wait_timeout(&self.probe_cond, st, rem);
                st = next;
                if wait_res.timed_out() {
                    break;
                }
            }
        }

        let now_connected = self.connected_hw.read().unwrap().clone();
        let newly_connected: Vec<String> = now_connected
            .iter()
            .filter(|id| !prev_connected.contains(*id))
            .cloned()
            .collect();

        let (fans_leds, auto_test) = {
            let st = self.store.read().unwrap();
            (st.hardware.fans_leds, st.hardware.auto_test_new_hardware)
        };

        let mut auto_test_map: HashMap<String, HardwareDeviceResult> = HashMap::new();
        if auto_test && !newly_connected.is_empty() {
            for r in self.test_hardware_ids(&newly_connected) {
                auto_test_map.insert(r.hw_id.clone(), r);
            }
        }

        let info_map = self.hw_info.read().unwrap().clone();
        let diag_map = self.diag.lock().unwrap().clone();

        let supported = ALL_HW_IDS
            .iter()
            .map(|&hw_id| {
                let is_conn = now_connected.contains(hw_id);
                let is_new = newly_connected.iter().any(|x| x == hw_id);
                let info = info_map.get(hw_id);
                let diag = diag_map.get(hw_id);
                let trest = auto_test_map.get(hw_id);
                DiscoveredController {
                    hw_id: hw_id.to_string(),
                    label: hw_family_label(hw_id).to_string(),
                    connected: is_conn,
                    newly_connected: is_new,
                    tested_ok: trest.map(|r| r.ok),
                    test_error: trest.and_then(|r| r.error.clone()),
                    product_name: info
                        .map(|i| i.product_name.clone())
                        .unwrap_or_else(|| if is_conn { hw_family_label(hw_id).into() } else { "Nicht erkannt".into() }),
                    protocol: info.map(|i| i.protocol.clone()).unwrap_or_default(),
                    bus_info: info.map(|i| i.bus_info.clone()).unwrap_or_default(),
                    led_count: info.map(|i| i.led_count).unwrap_or(0),
                    last_error: if is_conn { None } else { diag.and_then(|d| d.last_error.clone()) },
                }
            })
            .collect();

        let unknown_usb = enumerate_unknown_rgb_hid(&[]);
        HardwareDiscoveryReport {
            supported,
            unknown_usb,
            fans_leds,
            auto_test_new_hardware: auto_test,
        }
    }

    pub fn devices_snapshot(&self) -> Vec<DeviceMeta> {
        let set = self.connected_hw.read().unwrap();
        self.devices_meta
            .read()
            .unwrap()
            .iter()
            .map(|d| {
                let mut c = d.clone();
                c.connected = set.contains(&d.hw_id);
                c
            })
            .collect()
    }

    pub fn preview_packet(&self) -> PreviewPacket {
        let mut rgb = Vec::new();
        if let Ok(slots) = self.preview_slots.lock() {
            for s in slots.iter() {
                rgb.extend_from_slice(s);
            }
        }
        let connected_hw: Vec<String> = self.connected_hw.read().unwrap().iter().cloned().collect();
        let room_colors = self
            .room_preview
            .lock()
            .map(|m| m.clone())
            .unwrap_or_default();
        PreviewPacket {
            rgb,
            connected_hw,
            fps: self.fps_x10.load(Ordering::Relaxed) as f32 / 10.0,
            audio_active: self.audio_active.load(Ordering::Relaxed),
            cpu: METRICS.cpu(),
            gpu: METRICS.gpu(),
            ram: METRICS.ram(),
            liquid: METRICS.liquid(),
            bands: METRICS.bands().to_vec(),
            active_rule: self.active_rule.read().unwrap().clone(),
            temp_warning: self.temp_warning_active.load(Ordering::Relaxed),
            stealth_active: self.stealth_active.load(Ordering::Relaxed),
            room_colors,
            screen_grid: if METRICS.is_screen_running() { METRICS.screen_grid_flat() } else { Vec::new() },
        }
    }

    pub fn telemetry(&self) -> TelemetrySnapshot {
        let set = self.connected_hw.read().unwrap();
        let meta = self.devices_meta.read().unwrap();
        let mut hw_seen = BTreeSet::new();
        for d in meta.iter() {
            hw_seen.insert(d.hw_id.as_str());
        }
        let connected = hw_seen.iter().filter(|id| set.contains(**id)).count();
        TelemetrySnapshot {
            fps: self.fps_x10.load(Ordering::Relaxed) as f32 / 10.0,
            connected_count: connected,
            total_count: hw_seen.len(),
            audio_active: self.audio_active.load(Ordering::Relaxed),
            cpu: METRICS.cpu(),
            gpu: METRICS.gpu(),
            ram: METRICS.ram(),
            liquid: METRICS.liquid(),
        }
    }

    pub fn persist(&self) -> anyhow::Result<()> {
        let st = self.store.read().unwrap();
        save_store(&st)
    }

    pub fn record_hw_apply(&self, seq: u64, hw_id: &str, res: anyhow::Result<()>) {
        if let Ok(mut st) = self.hw_apply_state.lock() {
            if st.0 != seq {
                st.0 = seq;
                st.1.clear();
            }
            st.1.insert(hw_id.to_string(), res.map_err(|e| e.to_string()));
            self.hw_apply_cond.notify_all();
        }
    }

    pub fn apply_hardware_now(&self) -> HardwareApplyReport {
        let expected: BTreeSet<String> = self.connected_hw.read().unwrap().clone();
        if expected.is_empty() {
            return HardwareApplyReport { results: Vec::new() };
        }
        let seq = self.hw_apply_seq.fetch_add(1, Ordering::SeqCst) + 1;
        let deadline = Instant::now() + Duration::from_secs(10);
        let mut st = self.hw_apply_state.lock().unwrap();
        while !expected.iter().all(|id| st.0 == seq && st.1.contains_key(id)) {
            let Some(rem) = deadline.checked_duration_since(Instant::now()) else {
                break;
            };
            let (next, wait_res) = wait_timeout(&self.hw_apply_cond, st, rem);
            st = next;
            if wait_res.timed_out() {
                break;
            }
        }
        let results = expected
            .into_iter()
            .map(|hw_id| {
                if st.0 == seq {
                    match st.1.get(&hw_id) {
                        Some(Ok(())) => HardwareDeviceResult { hw_id, ok: true, error: None },
                        Some(Err(e)) => HardwareDeviceResult { hw_id, ok: false, error: Some(e.clone()) },
                        None => HardwareDeviceResult { hw_id, ok: false, error: Some("Zeitüberschreitung".into()) },
                    }
                } else {
                    HardwareDeviceResult { hw_id, ok: false, error: Some("Zeitüberschreitung".into()) }
                }
            })
            .collect();
        HardwareApplyReport { results }
    }

    pub fn record_cooling_result(&self, seq: u64, res: anyhow::Result<()>) {
        if let Ok(mut st) = self.cooling_result.lock() {
            *st = (seq, res.map_err(|e| e.to_string()));
            self.cooling_cond.notify_all();
        }
    }

    pub fn apply_cooling_now(&self) -> Result<(), String> {
        if !self.connected_hw.read().unwrap().contains("aio") {
            return Err("Corsair H150i / AIO nicht verbunden".into());
        }
        let seq = self.cooling_seq.fetch_add(1, Ordering::SeqCst) + 1;
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut st = self.cooling_result.lock().unwrap();
        while st.0 != seq {
            let Some(rem) = deadline.checked_duration_since(Instant::now()) else {
                return Err("Zeitüberschreitung beim Übernehmen der Kühlkurve".into());
            };
            let (next, wr) = wait_timeout(&self.cooling_cond, st, rem);
            st = next;
            if wr.timed_out() {
                return Err("Zeitüberschreitung beim Übernehmen der Kühlkurve".into());
            }
        }
        st.1.clone()
    }

    pub fn shutdown(&self) {
        self.stop.store(true, Ordering::Relaxed);
        crate::gamesense::cleanup();
        crate::cs2gsi::cleanup();
        let handles = std::mem::take(&mut *self.handles.lock().unwrap());
        // Alle Threads laufen gleichzeitig aus. Der Lüfter-Thread steht vorne und setzt als
        // Erstes die Lüfter zurück; ein hängendes Gerät darf das Beenden nicht aufhalten.
        join_until(handles, Instant::now() + SHUTDOWN_TIMEOUT);
    }
}

const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(8);

fn join_until(handles: Vec<JoinHandle<()>>, deadline: Instant) {
    for h in handles {
        while !h.is_finished() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
        }
        if h.is_finished() {
            let _ = h.join();
        } else {
            logger::warn(&format!("Beenden: Thread '{}' antwortet nicht", h.thread().name().unwrap_or("?")));
        }
    }
}

fn curve_duty(points: &[[u8; 2]], x: f32) -> u8 {
    let mut p: Vec<[u8; 2]> = points.to_vec();
    p.sort_by_key(|a| a[0]);
    let (Some(first), Some(last)) = (p.first(), p.last()) else { return 100 };
    if x <= first[0] as f32 {
        return first[1];
    }
    if x >= last[0] as f32 {
        return last[1];
    }
    for w in p.windows(2) {
        let (a, b) = (w[0], w[1]);
        if x <= b[0] as f32 {
            let span = (b[0] as f32 - a[0] as f32).max(1.0);
            let t = (x - a[0] as f32) / span;
            return (a[1] as f32 + (b[1] as f32 - a[1] as f32) * t).round().clamp(0.0, 100.0) as u8;
        }
    }
    last[1]
}

/// Messwert in der Einheit der Kurve (°C bzw. Last in %); `cpu`/`gpu` kommen als 0..1.
fn curve_input(source: &str, cpu: f32, gpu: Option<f32>, liquid: f32, temps: &[Option<f32>]) -> Option<f32> {
    match source {
        "liquid" => Some(liquid).filter(|v| *v > 0.0),
        "cpu" => Some(cpu * 100.0),
        "gpu" => gpu.map(|v| v * 100.0),
        s => s.strip_prefix("temp").and_then(|n| n.parse::<usize>().ok()).and_then(|n| temps.get(n).copied().flatten()),
    }
}

/// Eine Lüfterkurve nach GPU-Last braucht die Messung auch bei geschlossenem Fenster.
fn fans_need_gpu(cfg: &crate::state::BoardFanSettings) -> bool {
    cfg.enabled && cfg.fans.iter().any(|f| f.mode == "curve" && f.source == "gpu")
}

fn board_fan_worker(eng: Arc<Engine>) {
    use rgb_core::superio::{SuperIo, MIN_DUTY_PCT};
    std::thread::sleep(Duration::from_secs(3));
    let Ok(mut io) = SuperIo::open() else { return };
    let recovered = io.persist_originals_in(rgb_core::config::config_path().with_file_name("lumen_fans.json"));
    if recovered > 0 {
        crate::logger::warn(&format!("Lüfter: {recovered} Kanal/Kanäle nach unsauberem Ende wiederhergestellt"));
    }
    let mut applied: Vec<Option<u8>> = vec![None; io.fan_count()];
    while !eng.stop.load(Ordering::Relaxed) {
        let cfg = eng.store.read().unwrap().board_fans.clone();
        if cfg.enabled || eng.ui_visible.load(Ordering::Relaxed) {
            if let Ok(snap) = io.snapshot() {
                if cfg.enabled {
                    for i in 0..applied.len() {
                        let fan = cfg.fans.get(i).cloned().unwrap_or_default();
                        let target = match fan.mode.as_str() {
                            "fixed" => Some(fan.fixed_duty),
                            "curve" => {
                                let gpu = METRICS.gpu_running().then(|| METRICS.gpu());
                                let val = curve_input(&fan.source, METRICS.cpu(), gpu, METRICS.liquid(), &snap.temps);
                                // Fehlt der Sensor, lieber volle Drehzahl
                                Some(val.map_or(100, |v| curve_duty(&fan.points, v)))
                            }
                            _ => None,
                        };
                        match target {
                            Some(t) => {
                                let t = t.clamp(MIN_DUTY_PCT, 100);
                                if applied[i] != Some(t) && io.set_manual(i, t).is_ok() {
                                    applied[i] = Some(t);
                                }
                            }
                            None if applied[i].is_some() => {
                                if io.restore(i) {
                                    applied[i] = None;
                                }
                            }
                            None => {}
                        }
                    }
                } else if applied.iter().any(Option::is_some) {
                    for (i, a) in applied.iter_mut().enumerate() {
                        if io.restore(i) {
                            *a = None;
                        }
                    }
                }
                *eng.board_fans.write().unwrap() = io.snapshot().ok().or(Some(snap));
            }
        }
        for _ in 0..10 {
            if eng.stop.load(Ordering::Relaxed) {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    io.restore_all();
}

fn run_device_test(dev: &mut dyn Device, eng: &Engine, slot: usize) -> anyhow::Result<()> {
    let count = dev.led_count().max(1);
    let steps: [Rgb; 4] = [(255, 0, 0), (0, 255, 0), (0, 0, 255), (255, 255, 255)];
    let fast = dev.rate() >= 15.0;
    for rgb in steps {
        let colors = vec![rgb; count];
        let mut raw = Vec::with_capacity(count * 3);
        for _ in 0..count {
            raw.extend_from_slice(&[rgb.0, rgb.1, rgb.2]);
        }
        if let Ok(mut slots) = eng.preview_slots.lock() {
            if let Some(s) = slots.get_mut(slot) {
                *s = raw;
            }
        }
        dev.show_colors(&colors)?;
        if fast {
            for _ in 0..3 {
                std::thread::sleep(Duration::from_millis(100));
                if eng.stop.load(Ordering::Relaxed) {
                    return Ok(());
                }
                dev.show_colors(&colors)?;
            }
        } else {
            std::thread::sleep(Duration::from_millis(350));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_layout_scales_ram_and_fans_counts() {
        let ram_two = local_layout("ram", 20);
        assert_eq!(ram_two.len(), 20);
        assert!((ram_two[0][0] - 0.20).abs() < 1e-4);
        assert!((ram_two[10][0] - 0.80).abs() < 1e-4);

        let ram_one = local_layout("ram", 10);
        assert_eq!(ram_one.len(), 10);
        assert!((ram_one[0][0] - 0.50).abs() < 1e-4);

        let front_ll = local_layout("fans_front", 48);
        assert_eq!(front_ll.len(), 48);
        assert!(front_ll.iter().all(|p| p[0].is_finite() && p[1].is_finite()));
    }

    #[test]
    fn load_curves_use_percent() {
        let points = [[30, 30], [70, 100]];
        for source in ["cpu", "gpu"] {
            let val = curve_input(source, 1.0, Some(1.0), 0.0, &[]).unwrap();
            assert_eq!(curve_duty(&points, val), 100, "{source}");
        }
        assert_eq!(curve_input("gpu", 0.0, None, 0.0, &[]), None);
        assert_eq!(curve_input("temp1", 0.0, None, 0.0, &[None, Some(42.0)]), Some(42.0));
    }
}

fn now_unix() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}
