use crate::state::{load_store, save_store, DeviceConfig, EffectConfig, ProfileStore};
use rgb_core::dualsense::DualSense;
use rgb_core::effects::{self, Boxed};
use rgb_core::metrics::METRICS;
use rgb_core::vialrgb::VialRgb;
use rgb_core::{open_devices, parse_color, player, scale, Device, Rgb};
use serde::Serialize;
use std::collections::{BTreeSet, HashMap};
use std::f32::consts::PI;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, RwLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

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

struct KnownSpec {
    id: &'static str,
    hw_id: &'static str,
    label: &'static str,
    default_leds: usize,
    led_offset: usize,
    default_rate: f32,
    default_pos: [f32; 2],
    /// Räumliche Ausdehnung (x, y) auf dem Gehäuse-Canvas (0..1) für Effekte.
    canvas_span: [f32; 2],
}

const KNOWN_SPECS: &[KnownSpec] = &[
    KnownSpec { id: "fans_rear", hw_id: "fans", label: "Hecklüfter", default_leds: 8, led_offset: 24, default_rate: 30.0, default_pos: [0.16, 0.44], canvas_span: [0.10, 0.14] },
    KnownSpec { id: "fans_top", hw_id: "fans", label: "Lüfter Oben (2x)", default_leds: 16, led_offset: 32, default_rate: 30.0, default_pos: [0.47, 0.17], canvas_span: [0.28, 0.12] },
    KnownSpec { id: "fans_front", hw_id: "fans", label: "Frontlüfter (3x)", default_leds: 24, led_offset: 0, default_rate: 30.0, default_pos: [0.83, 0.48], canvas_span: [0.10, 0.44] },
    KnownSpec { id: "board", hw_id: "board", label: "Mainboard (IT5702)", default_leds: 1, led_offset: 0, default_rate: 8.0, default_pos: [0.32, 0.44], canvas_span: [0.10, 0.10] },
    KnownSpec { id: "aio", hw_id: "aio", label: "Pumpenkopf (H150i)", default_leds: 16, led_offset: 0, default_rate: 20.0, default_pos: [0.47, 0.44], canvas_span: [0.12, 0.16] },
    KnownSpec { id: "ram", hw_id: "ram", label: "RAM (4x Vengeance)", default_leds: 40, led_offset: 0, default_rate: 20.0, default_pos: [0.63, 0.44], canvas_span: [0.14, 0.24] },
    KnownSpec { id: "gpu", hw_id: "gpu", label: "GPU (RX 7800 XT)", default_leds: 5, led_offset: 0, default_rate: 4.0, default_pos: [0.47, 0.76], canvas_span: [0.24, 0.08] },
    KnownSpec { id: "pad", hw_id: "pad", label: "Controller (DualSense)", default_leds: 1, led_offset: 0, default_rate: 30.0, default_pos: [0.16, 0.78], canvas_span: [0.10, 0.10] },
    KnownSpec { id: "macropad", hw_id: "macropad", label: "0xCB 1337 (Makropad)", default_leds: 12, led_offset: 0, default_rate: 25.0, default_pos: [0.80, 0.78], canvas_span: [0.14, 0.12] },
];

/// Lokale 2D-Koordinaten innerhalb der Geräte-Kachel (0..1) für eine anschauliche Canvas-Darstellung.
fn local_layout(id: &str, count: usize) -> Vec<[f32; 2]> {
    match id {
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

pub struct Engine {
    pub store: RwLock<ProfileStore>,
    pub devices_meta: Vec<DeviceMeta>,
    pub connected_hw: RwLock<BTreeSet<String>>,
    pub audio_active: AtomicBool,
    pub ui_visible: AtomicBool,
    pub stop: AtomicBool,
    pub preview_slots: Mutex<Vec<Vec<u8>>>,
    pub fps_x10: AtomicU32,
    hw_apply_seq: AtomicU64,
    hw_apply_state: Mutex<(u64, HashMap<String, Result<(), String>>)>,
    hw_apply_cond: Condvar,
    handles: Mutex<Vec<JoinHandle<()>>>,
}

impl Engine {
    pub fn start() -> Arc<Self> {
        let store = load_store();
        // Feste Geräte beim Start öffnen; DualSense ("pad") läuft mit Hotplug im eigenen Thread
        let fixed_names: Vec<String> = ["fans", "aio", "board", "ram", "gpu"].iter().map(|s| (*s).into()).collect();
        let opened = open_devices(Some(&fixed_names));

        let mut by_name: HashMap<String, Box<dyn Device>> = HashMap::new();
        for d in opened {
            by_name.insert(d.name().to_string(), d);
        }

        let mut meta = Vec::new();
        let mut active_devs: Vec<(usize, Box<dyn Device>)> = Vec::new();
        let mut initial_slots = Vec::new();
        let mut hw_slots: HashMap<String, (usize, usize, f32)> = HashMap::new();
        let mut connected_hw = BTreeSet::new();

        for (hw_id, dev) in by_name {
            let slot = initial_slots.len();
            let count = dev.led_count();
            let rate = dev.rate();
            initial_slots.push(vec![0u8; count * 3]);
            hw_slots.insert(hw_id.clone(), (slot, count, rate));
            connected_hw.insert(hw_id);
            active_devs.push((slot, dev));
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

        for spec in KNOWN_SPECS {
            let slot_info = hw_slots.get(spec.hw_id).copied();
            let is_conn = connected_hw.contains(spec.hw_id);
            meta.push(DeviceMeta {
                id: spec.id.into(),
                hw_id: spec.hw_id.into(),
                label: spec.label.into(),
                connected: is_conn,
                led_count: spec.default_leds,
                rate_hz: slot_info.map(|s| s.2).unwrap_or(spec.default_rate),
                local_leds: local_layout(spec.id, spec.default_leds),
                default_canvas_pos: spec.default_pos,
                slot_index: slot_info.map(|s| s.0),
                led_offset: spec.led_offset,
            });
        }

        let engine = Arc::new(Self {
            store: RwLock::new(store),
            devices_meta: meta,
            connected_hw: RwLock::new(connected_hw),
            audio_active: AtomicBool::new(false),
            ui_visible: AtomicBool::new(true),
            stop: AtomicBool::new(false),
            preview_slots: Mutex::new(initial_slots),
            fps_x10: AtomicU32::new(0),
            hw_apply_seq: AtomicU64::new(0),
            hw_apply_state: Mutex::new((0, HashMap::new())),
            hw_apply_cond: Condvar::new(),
            handles: Mutex::new(Vec::new()),
        });

        let mut handles = Vec::new();
        let t0 = Instant::now();

        // Überwachungs-Thread: Auto-Audio & METRICS-Bedarf synchronisieren
        {
            let eng = engine.clone();
            if let Ok(h) = std::thread::Builder::new().name("rgb-supervisor".into()).spawn(move || {
                let mut last_sound: Option<Instant> = None;
                let mut active_needs: BTreeSet<String> = BTreeSet::new();
                while !eng.stop.load(Ordering::Relaxed) {
                    let (auto_audio, player_name, stop_delay, needed) = {
                        let st = eng.store.read().unwrap();
                        let p = st.active();
                        let mut needs = BTreeSet::new();
                        if p.auto_audio {
                            for n in effects::needs("audio") {
                                needs.insert((*n).to_string());
                            }
                        }
                        for n in effects::needs(&p.global.effect) {
                            needs.insert((*n).to_string());
                        }
                        for g in p.groups.values() {
                            for n in effects::needs(&g.effect) {
                                needs.insert((*n).to_string());
                            }
                        }
                        for d in p.devices.values() {
                            if let Some(ov) = &d.override_effect {
                                for n in effects::needs(&ov.effect) {
                                    needs.insert((*n).to_string());
                                }
                            }
                        }
                        (p.auto_audio, p.player.clone(), p.stop_delay, needs)
                    };

                    if auto_audio {
                        if let Ok(true) = player::player_active(&player_name) {
                            last_sound = Some(Instant::now());
                        }
                    } else {
                        last_sound = None;
                    }
                    let music = auto_audio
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

        // Pro verbundenem Gerät ein dedizierter Render-/Hardware-Thread
        let fps_owner_slot = active_devs.first().map(|(s, _)| *s);
        for (slot, mut dev) in active_devs {
            let eng = engine.clone();
            let hw_id = dev.name().to_string();
            let hw_positions = dev.led_positions();
            let segments: Vec<(&'static KnownSpec, Vec<[f32; 2]>)> = KNOWN_SPECS
                .iter()
                .filter(|s| s.hw_id == hw_id)
                .map(|s| (s, local_layout(s.id, s.default_leds)))
                .collect();

            if let Ok(h) = std::thread::Builder::new().name(format!("rgb-{hw_id}")).spawn(move || {
                let period = Duration::from_secs_f32(1.0 / dev.rate().max(1.0));
                let mut cached_fx: HashMap<String, (String, Option<Boxed>)> = HashMap::new();
                let mut frame_count: u32 = 0;
                let mut fps_window = Instant::now();
                let mut seen_hw_seq = eng.hw_apply_seq.load(Ordering::Relaxed);

                while !eng.stop.load(Ordering::Relaxed) {
                    let req_seq = eng.hw_apply_seq.load(Ordering::Relaxed);
                    if req_seq != seen_hw_seq {
                        seen_hw_seq = req_seq;
                        let hw_cfg = eng.store.read().unwrap().hardware.resolve(&hw_id).to_core();
                        let res = dev.apply_hardware(&hw_cfg, true);
                        eng.record_hw_apply(req_seq, &hw_id, res);
                    }

                    let frame_start = Instant::now();
                    let audio_on = eng.audio_active.load(Ordering::Relaxed);
                    let total_leds = hw_positions.len();
                    let mut colors = vec![(0u8, 0u8, 0u8); total_leds];
                    let t = t0.elapsed().as_secs_f32();

                    for (spec, local) in &segments {
                        let (dev_cfg, eff_cfg): (DeviceConfig, EffectConfig) = {
                            let st = eng.store.read().unwrap();
                            let prof = st.active();
                            let d_cfg = prof.devices.get(spec.id).cloned().unwrap_or_default();
                            let mut eff = if let Some(ov) = &d_cfg.override_effect {
                                ov.clone()
                            } else if !d_cfg.group.is_empty() {
                                prof.groups.get(&d_cfg.group).cloned().unwrap_or_else(|| prof.global.clone())
                            } else {
                                prof.global.clone()
                            };
                            if audio_on && d_cfg.enabled {
                                eff.effect = "audio".into();
                                eff.brightness = prof.global.brightness;
                            }
                            (d_cfg, eff)
                        };

                        let key = format!("{}|{}|{}", eff_cfg.effect, eff_cfg.color, eff_cfg.speed);
                        let need_rebuild = cached_fx.get(spec.id).map_or(true, |(k, _)| k != &key);
                        if need_rebuild {
                            let color = if eff_cfg.color.is_empty() {
                                None
                            } else {
                                parse_color(&eff_cfg.color).ok()
                            };
                            let fx = effects::make(&eff_cfg.effect, color, eff_cfg.speed, &METRICS);
                            cached_fx.insert(spec.id.to_string(), (key, fx));
                        }
                        let fx_opt = cached_fx.get(spec.id).and_then(|(_, f)| f.as_ref());

                        let eff_br = ((eff_cfg.brightness as u16 * dev_cfg.brightness as u16) / 255) as u8;
                        let cpos = dev_cfg.canvas_pos.unwrap_or(spec.default_pos);

                        for local_i in 0..spec.default_leds {
                            let hw_i = spec.led_offset + local_i;
                            if hw_i >= total_leds {
                                break;
                            }
                            let rgb: Rgb = if !dev_cfg.enabled {
                                (0, 0, 0)
                            } else if let Some(hex) = dev_cfg.led_overrides.get(&local_i) {
                                let base = parse_color(hex).unwrap_or((0, 0, 0));
                                scale(base, eff_br)
                            } else if let Some(fx) = fx_opt {
                                // RAM-Tetris braucht exakt das 4x10 Hardware-Raster; alle anderen Effekte folgen dem Canvas-Layout
                                let (x, y) = if eff_cfg.effect == "tetris" && hw_id == "ram" {
                                    hw_positions[hw_i]
                                } else {
                                    let loc = local.get(local_i).copied().unwrap_or([0.5, 0.5]);
                                    (
                                        (cpos[0] + (loc[0] - 0.5) * spec.canvas_span[0]).clamp(0.0, 1.0),
                                        (1.0 - (cpos[1] + (loc[1] - 0.5) * spec.canvas_span[1])).clamp(0.0, 1.0),
                                    )
                                };
                                let (rx, ry) = if eff_cfg.effect == "tetris" {
                                    (x, y)
                                } else {
                                    match eff_cfg.direction.as_str() {
                                        "backward" => (1.0 - x, y),
                                        "vertical" => (y, x),
                                        _ => (x, y),
                                    }
                                };
                                scale(fx(t, rx, ry, &hw_id), eff_br)
                            } else {
                                (0, 0, 0)
                            };
                            colors[hw_i] = rgb;
                        }
                    }

                    let mut raw_bytes = Vec::with_capacity(total_leds * 3);
                    for &rgb in &colors {
                        raw_bytes.extend_from_slice(&[rgb.0, rgb.1, rgb.2]);
                    }

                    if let Ok(mut slots) = eng.preview_slots.lock() {
                        if let Some(s) = slots.get_mut(slot) {
                            *s = raw_bytes;
                        }
                    }

                    if let Err(e) = dev.show_colors(&colors) {
                        eprintln!("[-] {hw_id}: {e}");
                        std::thread::sleep(Duration::from_millis(500));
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

                let (apply_on_exit, hw_cfg) = {
                    let st = eng.store.read().unwrap();
                    (st.hardware.apply_on_exit, st.hardware.resolve(&hw_id).to_core())
                };
                if apply_on_exit {
                    if let Err(e) = dev.apply_hardware(&hw_cfg, false) {
                        eprintln!("[-] {hw_id} Hardware-Exit: {e}");
                        let _ = dev.close();
                    }
                } else {
                    let _ = dev.close();
                }
            }) {
                handles.push(h);
            }
        }

        // Dedizierter Hotplug-Worker für den DualSense-Controller ("pad")
        {
            let eng = engine.clone();
            let spec = KNOWN_SPECS.iter().find(|s| s.id == "pad").unwrap();
            if let Ok(h) = std::thread::Builder::new().name("rgb-pad".into()).spawn(move || {
                let mut pad_dev = initial_pad;
                let mut last_probe = Instant::now() - Duration::from_secs(5);
                let mut cached_key = String::new();
                let mut cached_fx: Option<Boxed> = None;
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
                    let (dev_cfg, eff_cfg): (DeviceConfig, EffectConfig) = {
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
                            eff.effect = "audio".into();
                            eff.brightness = prof.global.brightness;
                        }
                        (d_cfg, eff)
                    };

                    let key = format!("{}|{}|{}", eff_cfg.effect, eff_cfg.color, eff_cfg.speed);
                    if key != cached_key || cached_fx.is_none() {
                        let color = if eff_cfg.color.is_empty() { None } else { parse_color(&eff_cfg.color).ok() };
                        cached_fx = effects::make(&eff_cfg.effect, color, eff_cfg.speed, &METRICS);
                        cached_key = key;
                    }

                    let eff_br = ((eff_cfg.brightness as u16 * dev_cfg.brightness as u16) / 255) as u8;
                    let cpos = dev_cfg.canvas_pos.unwrap_or(spec.default_pos);
                    let t = t0.elapsed().as_secs_f32();
                    let rgb: Rgb = if !dev_cfg.enabled {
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
            let spec = KNOWN_SPECS.iter().find(|s| s.id == "macropad").unwrap();
            let local = local_layout("macropad", 12);
            if let Ok(h) = std::thread::Builder::new().name("rgb-macropad".into()).spawn(move || {
                let mut macro_dev = initial_macro;
                let mut last_probe = Instant::now() - Duration::from_secs(5);
                let mut cached_key = String::new();
                let mut cached_fx: Option<Boxed> = None;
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
                    let (dev_cfg, eff_cfg): (DeviceConfig, EffectConfig) = {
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
                            eff.effect = "audio".into();
                            eff.brightness = prof.global.brightness;
                        }
                        (d_cfg, eff)
                    };

                    let key = format!("{}|{}|{}", eff_cfg.effect, eff_cfg.color, eff_cfg.speed);
                    if key != cached_key || cached_fx.is_none() {
                        let color = if eff_cfg.color.is_empty() { None } else { parse_color(&eff_cfg.color).ok() };
                        cached_fx = effects::make(&eff_cfg.effect, color, eff_cfg.speed, &METRICS);
                        cached_key = key;
                    }

                    let eff_br = ((eff_cfg.brightness as u16 * dev_cfg.brightness as u16) / 255) as u8;
                    let cpos = dev_cfg.canvas_pos.unwrap_or(spec.default_pos);
                    let t = t0.elapsed().as_secs_f32();
                    let mut colors = Vec::with_capacity(12);
                    let mut raw = Vec::with_capacity(12 * 3);

                    for i in 0..12 {
                        let rgb: Rgb = if !dev_cfg.enabled {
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
                        colors.push(rgb);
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
            if connected {
                set.insert(hw_id.to_string());
            } else {
                set.remove(hw_id);
            }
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
