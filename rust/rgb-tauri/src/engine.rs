use crate::logger;
use crate::state::{load_card_specs, load_store, save_store, AutoRule, DeviceConfig, EffectConfig, HardwareCardSpec, ProfileStore};
use crate::system::{local_minutes_of_day, running_processes, start_power_monitor, SystemState};
use rgb_core::dualsense::DualSense;
use rgb_core::effects::{self, Boxed};
use rgb_core::metrics::METRICS;
use rgb_core::vialrgb::VialRgb;
use rgb_core::{open_devices, parse_color, player, scale, Device, Rgb};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::f32::consts::PI;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, RwLock};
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
        "fans_rear" => (0..count)
            .map(|i| {
                let a = 2.0 * PI * (i % 8) as f32 / 8.0 - PI / 4.0;
                [0.5 + 0.34 * a.cos(), 0.5 + 0.34 * a.sin()]
            })
            .collect(),
        "fans_top" => (0..count)
            .map(|i| {
                // LEDs 0..8 (= HW 32..40) rechts, LEDs 8..16 (= HW 40..48) links
                let cx = if i < 8 { 0.72 } else { 0.28 };
                let a = 2.0 * PI * (i % 8) as f32 / 8.0 - PI / 4.0;
                [cx + 0.17 * a.cos(), 0.50 + 0.31 * a.sin()]
            })
            .collect(),
        "fans_front" => (0..count)
            .map(|i| {
                // LEDs 0..8 unten, 8..16 mitte, 16..24 oben
                let cy = match i / 8 {
                    0 => 0.82,
                    1 => 0.50,
                    _ => 0.18,
                };
                let a = 2.0 * PI * (i % 8) as f32 / 8.0 - PI / 4.0;
                [0.50 + 0.31 * a.cos(), cy + 0.125 * a.sin()]
            })
            .collect(),
        "aio" => (0..count)
            .map(|i| {
                let a = 2.0 * PI * i as f32 / count.max(1) as f32;
                [0.5 + 0.34 * a.cos(), 0.5 + 0.34 * a.sin()]
            })
            .collect(),
        "ram" => (0..count)
            .map(|i| {
                let stick = i / 10;
                let led = i % 10;
                let x = 0.20 + 0.60 * (stick as f32 / 3.0);
                let y = 0.88 - 0.76 * (led as f32 / 9.0);
                [x, y]
            })
            .collect(),
        "gpu" => (0..count)
            .map(|i| [0.14 + 0.72 * (i as f32 / (count.saturating_sub(1).max(1)) as f32), 0.5])
            .collect(),
        "macropad" => {
            // 12 LEDs aus VialRGB (x: 0..224, y: 0..64)
            let pts: [(f32, f32); 12] = [
                (0.0, 0.0), (112.0, 0.0), (0.0, 32.0), (112.0, 32.0),
                (224.0, 32.0), (0.0, 64.0), (112.0, 64.0), (224.0, 64.0),
                (56.0, 16.0), (168.0, 16.0), (56.0, 48.0), (168.0, 48.0),
            ];
            (0..count)
                .map(|i| {
                    let (x, y) = pts.get(i).copied().unwrap_or((112.0, 32.0));
                    [0.14 + 0.72 * (x / 224.0), 0.18 + 0.64 * (y / 64.0)]
                })
                .collect()
        }
        _ => vec![[0.5, 0.5]; count.max(1)],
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

const CROSSFADE_MS: u64 = 380;

pub struct Engine {
    pub store: RwLock<ProfileStore>,
    pub devices_meta: Vec<DeviceMeta>,
    pub connected_hw: RwLock<BTreeSet<String>>,
    pub audio_active: AtomicBool,
    pub stealth_active: AtomicBool,
    pub temp_warning_active: AtomicBool,
    pub ui_visible: AtomicBool,
    pub stop: AtomicBool,
    pub preview_slots: Mutex<Vec<Vec<u8>>>,
    pub fps_x10: AtomicU32,
    pub diag: Mutex<BTreeMap<String, HwDiag>>,
    pub hover_flash: RwLock<Option<(String, usize, Instant)>>,
    pub notify_flash: RwLock<Option<(Rgb, Instant, f32)>>,
    pub sys_state: Arc<SystemState>,
    pub active_rule: RwLock<Option<String>>,
    pub manual_profile: RwLock<Option<String>>,
    app_handle: Mutex<Option<AppHandle>>,
    hw_apply_seq: AtomicU64,
    hw_apply_state: Mutex<(u64, HashMap<String, Result<(), String>>)>,
    hw_apply_cond: Condvar,
    handles: Mutex<Vec<JoinHandle<()>>>,
}

impl Engine {
    pub fn start() -> Arc<Self> {
        let store = load_store();
        let card_specs = load_card_specs();
        let sys_state = SystemState::new();
        start_power_monitor(sys_state.clone());

        // Alle festen Hardware-Slots immer anlegen (für Hotplug & Auto-Reconnect)
        let fixed_specs: &[(&str, usize, f32)] = &[
            ("fans", 48, 30.0),
            ("aio", 16, 20.0),
            ("board", 7, 8.0),
            ("ram", 40, 20.0),
            ("gpu", 5, 4.0),
        ];
        let fixed_names: Vec<String> = fixed_specs.iter().map(|(n, _, _)| (*n).into()).collect();
        let opened = open_devices(Some(&fixed_names));

        let mut by_name: HashMap<String, Box<dyn Device>> = HashMap::new();
        for d in opened {
            by_name.insert(d.name().to_string(), d);
        }

        let mut meta = Vec::new();
        let mut active_devs: Vec<(String, usize, usize, f32, Option<Box<dyn Device>>)> = Vec::new();
        let mut initial_slots = Vec::new();
        let mut hw_slots: HashMap<String, (usize, usize, f32)> = HashMap::new();
        let mut connected_hw = BTreeSet::new();

        for &(hw_id, def_count, def_rate) in fixed_specs {
            let slot = initial_slots.len();
            let dev_opt = by_name.remove(hw_id);
            let (count, rate) = match &dev_opt {
                Some(d) => {
                    connected_hw.insert(hw_id.to_string());
                    (d.led_count(), d.rate())
                }
                None => (def_count, def_rate),
            };
            initial_slots.push(vec![0u8; count * 3]);
            hw_slots.insert(hw_id.to_string(), (slot, count, rate));
            active_devs.push((hw_id.to_string(), slot, count, rate, dev_opt));
        }

        // Hotplug-Geräte bekommen immer einen eigenen Preview-Slot
        let pad_slot = initial_slots.len();
        initial_slots.push(vec![0u8; 3]);
        let initial_pad = DualSense::open().ok();
        if initial_pad.is_some() {
            connected_hw.insert("pad".into());
        }
        hw_slots.insert("pad".into(), (pad_slot, 1, 30.0));

        let macro_slot = initial_slots.len();
        initial_slots.push(vec![0u8; 12 * 3]);
        let initial_macro = VialRgb::open_1337().ok();
        if initial_macro.is_some() {
            connected_hw.insert("macropad".into());
        }
        hw_slots.insert("macropad".into(), (macro_slot, 12, 25.0));

        let mut diag_map = BTreeMap::new();
        for spec in &card_specs {
            let slot_info = hw_slots.get(spec.hw_id.as_str()).copied();
            let is_conn = connected_hw.contains(&spec.hw_id);
            diag_map.entry(spec.hw_id.clone()).or_insert_with(|| HwDiag {
                hw_id: spec.hw_id.clone(),
                connected: is_conn,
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
            });
        }
        logger::info(&format!(
            "Hardware initialisiert: {} verbunden ({})",
            connected_hw.len(),
            connected_hw.iter().cloned().collect::<Vec<_>>().join(", ")
        ));

        let engine = Arc::new(Self {
            store: RwLock::new(store),
            devices_meta: meta,
            connected_hw: RwLock::new(connected_hw),
            audio_active: AtomicBool::new(false),
            stealth_active: AtomicBool::new(false),
            temp_warning_active: AtomicBool::new(false),
            ui_visible: AtomicBool::new(true),
            stop: AtomicBool::new(false),
            preview_slots: Mutex::new(initial_slots),
            fps_x10: AtomicU32::new(0),
            diag: Mutex::new(diag_map),
            hover_flash: RwLock::new(None),
            notify_flash: RwLock::new(None),
            sys_state,
            active_rule: RwLock::new(None),
            manual_profile: RwLock::new(None),
            app_handle: Mutex::new(None),
            hw_apply_seq: AtomicU64::new(0),
            hw_apply_state: Mutex::new((0, HashMap::new())),
            hw_apply_cond: Condvar::new(),
            handles: Mutex::new(Vec::new()),
        });

        let mut handles = Vec::new();
        let t0 = Instant::now();

        // Überwachungs-Thread: Auto-Audio, Power/Lock-Stealth, Regel-Engine & METRICS-Bedarf
        {
            let eng = engine.clone();
            if let Ok(h) = std::thread::Builder::new().name("rgb-supervisor".into()).spawn(move || {
                let mut last_sound: Option<Instant> = None;
                let mut active_needs: BTreeSet<String> = BTreeSet::new();
                let mut last_rule_eval = Instant::now() - Duration::from_secs(5);
                while !eng.stop.load(Ordering::Relaxed) {
                    let (auto_audio, audio_gain, player_name, stop_delay, lock_stealth, temp_warn, rules, needed) = {
                        let st = eng.store.read().unwrap();
                        let p = st.active();
                        let mut needs = BTreeSet::new();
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
                    let music = !stealth
                        && auto_audio
                        && last_sound.is_some_and(|t| t.elapsed() < Duration::from_secs_f32(stop_delay.max(0.5)));
                    eng.audio_active.store(music, Ordering::Relaxed);

                    if needed != active_needs {
                        METRICS.stop();
                        let refs: Vec<&str> = needed.iter().map(String::as_str).collect();
                        METRICS.start(&refs);
                        active_needs = needed;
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
            let segments: Vec<(HardwareCardSpec, Vec<[f32; 2]>)> = card_specs
                .iter()
                .filter(|s| s.hw_id == hw_id)
                .cloned()
                .map(|s| {
                    let loc = local_layout(&s.id, s.default_leds);
                    (s, loc)
                })
                .collect();

            if let Ok(h) = std::thread::Builder::new().name(format!("rgb-{hw_id}")).spawn(move || {
                let mut dev_opt = initial_dev;
                let mut hw_positions = dev_opt
                    .as_ref()
                    .map(|d| d.led_positions())
                    .unwrap_or_else(|| vec![(0.5, 0.5); def_count]);
                let period = Duration::from_secs_f32(1.0 / def_rate.max(1.0));
                let mut cached_fx: HashMap<String, (String, Option<Boxed>)> = HashMap::new();
                let mut cached_ov: HashMap<String, (String, Option<Boxed>)> = HashMap::new();
                let mut prev_colors = vec![(0u8, 0u8, 0u8); def_count];
                let mut seg_transition_keys: HashMap<String, String> = HashMap::new();
                let mut fade_from: Option<(Instant, Vec<Rgb>)> = None;
                let mut frame_count: u32 = 0;
                let mut fps_window = Instant::now();
                let mut seen_hw_seq = eng.hw_apply_seq.load(Ordering::Relaxed);
                let mut seen_epoch = eng.sys_state.reconnect_epoch.load(Ordering::Relaxed);
                let mut last_probe = Instant::now() - Duration::from_secs(5);
                let mut consec_errors = 0u32;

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

                    if dev_opt.is_none() {
                        let req_seq = eng.hw_apply_seq.load(Ordering::Relaxed);
                        if req_seq != seen_hw_seq {
                            seen_hw_seq = req_seq;
                            eng.record_hw_apply(req_seq, &hw_id, Err(anyhow::anyhow!("{hw_id} nicht verbunden")));
                        }
                        if last_probe.elapsed() >= Duration::from_millis(2000) {
                            last_probe = Instant::now();
                            let opened = open_devices(Some(&[hw_id.clone()]));
                            if let Some(d) = opened.into_iter().next() {
                                hw_positions = d.led_positions();
                                dev_opt = Some(d);
                                consec_errors = 0;
                                eng.set_hw_connected(&hw_id, true);
                            }
                        }
                        if dev_opt.is_none() {
                            std::thread::sleep(Duration::from_millis(250));
                            continue;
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

                    for (spec, local) in &segments {
                        let (prof_name, dev_cfg, eff_cfg): (String, DeviceConfig, EffectConfig) = {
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
                            if audio_on && d_cfg.enabled {
                                eff.effect = prof.audio_mode.clone();
                                eff.brightness = prof.global.brightness;
                                eff.overlay = None;
                            }
                            (prof.name.clone(), d_cfg, eff)
                        };

                        let t_key = format!("{prof_name}|{audio_on}|{stealth_on}|{}|{}", eff_cfg.effect, dev_cfg.enabled);
                        if seg_transition_keys.get(&spec.id).is_some_and(|k| k != &t_key) {
                            any_mode_changed = true;
                        }
                        seg_transition_keys.insert(spec.id.clone(), t_key);

                        let key = format!("{}|{}|{}|{}", eff_cfg.effect, eff_cfg.color, eff_cfg.speed, eff_cfg.gradient_stops.join(","));
                        let need_rebuild = cached_fx.get(&spec.id).map_or(true, |(k, _)| k != &key);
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
                            if cached_ov.get(&spec.id).map_or(true, |(k, _)| k != &okey) {
                                let ocol = if ov.color.is_empty() { None } else { parse_color(&ov.color).ok() };
                                let ofx = effects::make(&ov.effect, ocol, ov.speed, &METRICS);
                                cached_ov.insert(spec.id.clone(), (okey, ofx));
                            }
                            cached_ov.get(&spec.id).and_then(|(_, f)| f.as_ref()).map(|f| (ov, f))
                        } else {
                            None
                        };

                        let eff_br = ((eff_cfg.brightness as u16 * dev_cfg.brightness as u16) / 255) as u8;
                        let cpos = dev_cfg.canvas_pos.unwrap_or(spec.default_pos);

                        for local_i in 0..spec.default_leds {
                            let hw_i = spec.led_offset + local_i;
                            if hw_i >= total_leds {
                                break;
                            }
                            let rgb: Rgb = if flash_hit.as_ref().is_some_and(|(fid, fi)| fid == &spec.id && *fi == local_i) {
                                (255, 255, 255)
                            } else if stealth_on || !dev_cfg.enabled {
                                (0, 0, 0)
                            } else if let Some(hex) = dev_cfg.led_overrides.get(&local_i) {
                                let base = parse_color(hex).unwrap_or((0, 0, 0));
                                scale(base, eff_br)
                            } else if let Some(fx) = fx_opt {
                                let exact_tetris = (eff_cfg.effect == "tetris" && hw_id == "ram")
                                    || (eff_cfg.effect == "tetris_fans" && hw_id == "fans");
                                let (x, y) = if exact_tetris {
                                    hw_positions[hw_i]
                                } else {
                                    let loc = local.get(local_i).copied().unwrap_or([0.5, 0.5]);
                                    (
                                        (cpos[0] + (loc[0] - 0.5) * spec.canvas_span[0]).clamp(0.0, 1.0),
                                        (1.0 - (cpos[1] + (loc[1] - 0.5) * spec.canvas_span[1])).clamp(0.0, 1.0),
                                    )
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
                        if frac < 1.0 {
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
                    if let Some(ref mut d) = dev_opt {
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

                while !eng.stop.load(Ordering::Relaxed) {
                    let frame_start = Instant::now();
                    if pad_dev.is_none() {
                        let req_seq = eng.hw_apply_seq.load(Ordering::Relaxed);
                        if req_seq != seen_hw_seq {
                            seen_hw_seq = req_seq;
                            eng.record_hw_apply(req_seq, "pad", Err(anyhow::anyhow!("DualSense nicht verbunden")));
                        }
                        if last_probe.elapsed() >= Duration::from_millis(1500) {
                            last_probe = Instant::now();
                            if let Ok(d) = DualSense::open() {
                                if d.set_color((0, 0, 0)).is_ok() {
                                    pad_dev = Some(d);
                                    eng.set_hw_connected("pad", true);
                                }
                            }
                        }
                        if pad_dev.is_none() {
                            std::thread::sleep(Duration::from_millis(200));
                            continue;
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
                    let (prof_name, dev_cfg, eff_cfg): (String, DeviceConfig, EffectConfig) = {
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
                        if audio_on && d_cfg.enabled {
                            eff.effect = prof.audio_mode.clone();
                            eff.brightness = prof.global.brightness;
                        }
                        (prof.name.clone(), d_cfg, eff)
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
                    let cpos = dev_cfg.canvas_pos.unwrap_or(spec.default_pos);
                    let t = t0.elapsed().as_secs_f32();
                    let flash_hit = eng.active_flash();
                    let mut rgb: Rgb = if flash_hit.as_ref().is_some_and(|(fid, fi)| fid == "pad" && *fi == 0) {
                        (255, 255, 255)
                    } else if stealth_on || !dev_cfg.enabled {
                        (0, 0, 0)
                    } else if let Some(hex) = dev_cfg.led_overrides.get(&0) {
                        scale(parse_color(hex).unwrap_or((0, 0, 0)), eff_br)
                    } else if let Some(fx) = &cached_fx {
                        let (x, y) = (cpos[0].clamp(0.0, 1.0), (1.0 - cpos[1]).clamp(0.0, 1.0));
                        let (rx, ry) = match eff_cfg.direction.as_str() {
                            "backward" => (1.0 - x, y),
                            "vertical" => (y, x),
                            _ => (x, y),
                        };
                        scale(fx(t, rx, ry, "pad"), eff_br)
                    } else {
                        (0, 0, 0)
                    };
                    if let Some((ncol, nstrength)) = notify_hit {
                        rgb = lerp_rgb(rgb, ncol, nstrength);
                    }

                    let mut rgb = rgb;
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

        // Dedizierter Hotplug-Worker für das 0xCB 1337 Makropad ("macropad")
        {
            let eng = engine.clone();
            let spec = card_specs
                .iter()
                .find(|s| s.id == "macropad")
                .cloned()
                .unwrap_or_else(|| HardwareCardSpec { id: "macropad".into(), hw_id: "macropad".into(), default_leds: 12, default_pos: [0.80, 0.78], canvas_span: [0.14, 0.12], ..Default::default() });
            let local = local_layout("macropad", 12);
            if let Ok(h) = std::thread::Builder::new().name("rgb-macropad".into()).spawn(move || {
                let mut macro_dev = initial_macro;
                let mut last_probe = Instant::now() - Duration::from_secs(5);
                let mut cached_key = String::new();
                let mut cached_fx: Option<Boxed> = None;
                let mut prev_colors = vec![(0u8, 0u8, 0u8); 12];
                let mut last_tkey = String::new();
                let mut fade_from: Option<(Instant, Vec<Rgb>)> = None;
                let period = Duration::from_secs_f32(1.0 / 25.0);
                let mut seen_hw_seq = eng.hw_apply_seq.load(Ordering::Relaxed);

                while !eng.stop.load(Ordering::Relaxed) {
                    let frame_start = Instant::now();
                    if macro_dev.is_none() {
                        let req_seq = eng.hw_apply_seq.load(Ordering::Relaxed);
                        if req_seq != seen_hw_seq {
                            seen_hw_seq = req_seq;
                            eng.record_hw_apply(req_seq, "macropad", Err(anyhow::anyhow!("0xCB 1337 nicht verbunden")));
                        }
                        if last_probe.elapsed() >= Duration::from_millis(1500) {
                            last_probe = Instant::now();
                            if let Ok(d) = VialRgb::open_1337() {
                                macro_dev = Some(d);
                                eng.set_hw_connected("macropad", true);
                            }
                        }
                        if macro_dev.is_none() {
                            std::thread::sleep(Duration::from_millis(200));
                            continue;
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
                    let (prof_name, dev_cfg, eff_cfg): (String, DeviceConfig, EffectConfig) = {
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
                        if audio_on && d_cfg.enabled {
                            eff.effect = prof.audio_mode.clone();
                            eff.brightness = prof.global.brightness;
                        }
                        (prof.name.clone(), d_cfg, eff)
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
                    let cpos = dev_cfg.canvas_pos.unwrap_or(spec.default_pos);
                    let t = t0.elapsed().as_secs_f32();
                    let mut colors = Vec::with_capacity(12);
                    let mut raw = Vec::with_capacity(12 * 3);
                    let flash_hit = eng.active_flash();

                    for i in 0..12 {
                        let mut rgb: Rgb = if flash_hit.as_ref().is_some_and(|(fid, fi)| fid == "macropad" && *fi == i) {
                            (255, 255, 255)
                        } else if stealth_on || !dev_cfg.enabled {
                            (0, 0, 0)
                        } else if let Some(hex) = dev_cfg.led_overrides.get(&i) {
                            scale(parse_color(hex).unwrap_or((0, 0, 0)), eff_br)
                        } else if let Some(fx) = &cached_fx {
                            let loc = local.get(i).copied().unwrap_or([0.5, 0.5]);
                            let x = (cpos[0] + (loc[0] - 0.5) * spec.canvas_span[0]).clamp(0.0, 1.0);
                            let y = (1.0 - (cpos[1] + (loc[1] - 0.5) * spec.canvas_span[1])).clamp(0.0, 1.0);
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
                        if frac < 1.0 {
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

                    if let Some(ref mut d) = macro_dev {
                        if d.show_colors(&colors).is_err() {
                            macro_dev = None;
                            eng.set_hw_connected("macropad", false);
                            last_probe = Instant::now();
                            if let Ok(mut slots) = eng.preview_slots.lock() {
                                if let Some(s) = slots.get_mut(macro_slot) {
                                    *s = vec![0u8; 12 * 3];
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

    pub fn set_app_handle(&self, app: AppHandle) {
        if let Ok(mut h) = self.app_handle.lock() {
            *h = Some(app);
        }
    }

    pub fn evaluate_rules(&self, rules: &[AutoRule]) {
        if rules.iter().all(|r| !r.enabled) {
            if let Some(prev) = self.manual_profile.write().unwrap().take() {
                *self.active_rule.write().unwrap() = None;
                let mut st = self.store.write().unwrap();
                if st.profiles.iter().any(|p| p.name == prev) {
                    st.active_profile = prev;
                }
                drop(st);
                if let Some(app) = self.app_handle.lock().unwrap().as_ref() {
                    let _ = app.emit("store-updated", ());
                }
            }
            return;
        }

        let procs = running_processes();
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
                        st.active_profile = rule.profile_name.clone();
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
                    st.active_profile = prev;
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

    pub fn devices_snapshot(&self) -> Vec<DeviceMeta> {
        let set = self.connected_hw.read().unwrap();
        self.devices_meta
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
        }
    }

    pub fn telemetry(&self) -> TelemetrySnapshot {
        let set = self.connected_hw.read().unwrap();
        let mut hw_seen = BTreeSet::new();
        for d in &self.devices_meta {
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
            let (next, wait_res) = self.hw_apply_cond.wait_timeout(st, rem).unwrap();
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

    pub fn shutdown(&self) {
        self.stop.store(true, Ordering::Relaxed);
        let handles = std::mem::take(&mut *self.handles.lock().unwrap());
        for h in handles {
            let _ = h.join();
        }
    }
}
