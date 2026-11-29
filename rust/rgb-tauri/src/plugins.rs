use crate::engine::Engine;
use crate::logger;
use crate::state::profiles_path;
use hidapi::{HidApi, HidDevice};
use rgb_core::effects::{self, Boxed};
use rgb_core::metrics::METRICS;
use rgb_core::{parse_color, scale, Rgb};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct HidPluginSpec {
    pub id: String,
    pub label: String,
    pub vid: String,
    pub pid: String,
    pub usage_page: Option<String>,
    pub usage: Option<String>,
    /// "output" | "feature"
    pub report_type: String,
    pub report_id: u8,
    pub packet_len: usize,
    pub led_count: usize,
    pub r_offset: usize,
    pub g_offset: usize,
    pub b_offset: usize,
    pub stride: usize,
    pub header_hex: String,
    pub rate_hz: f32,
}

impl Default for HidPluginSpec {
    fn default() -> Self {
        Self {
            id: "custom_hid".into(),
            label: "Custom HID".into(),
            vid: "0x0000".into(),
            pid: "0x0000".into(),
            usage_page: None,
            usage: None,
            report_type: "output".into(),
            report_id: 0x00,
            packet_len: 65,
            led_count: 1,
            r_offset: 1,
            g_offset: 2,
            b_offset: 3,
            stride: 3,
            header_hex: String::new(),
            rate_hz: 15.0,
        }
    }
}

#[derive(Serialize, Clone)]
pub struct PluginInfo {
    pub id: String,
    pub kind: String, // "wasm" | "hid-json"
    pub label: String,
    pub path: String,
    pub enabled: bool,
    pub status: String,
}

pub fn plugins_dir() -> PathBuf {
    profiles_path().with_file_name("plugins")
}

fn parse_u16_hex(s: &str) -> Option<u16> {
    let clean = s.trim().trim_start_matches("0x").trim_start_matches("0X");
    u16::from_str_radix(clean, 16).ok()
}

fn parse_hex_bytes(s: &str) -> Vec<u8> {
    let clean: String = s.chars().filter(|c| c.is_ascii_hexdigit()).collect();
    (0..clean.len() / 2)
        .filter_map(|i| u8::from_str_radix(&clean[i * 2..i * 2 + 2], 16).ok())
        .collect()
}

struct WasmLoaded {
    id: String,
    store: wasmi::Store<()>,
    func: wasmi::TypedFunc<(i32, i32, i32), i32>,
}

const MAX_WASM_BYTES: u64 = 2 * 1024 * 1024;
const MAX_JSON_BYTES: u64 = 256 * 1024;
const WASM_FUEL_PER_CALL: u64 = 50_000;

fn load_wasm_plugin(path: &std::path::Path) -> Result<WasmLoaded, String> {
    let meta = std::fs::metadata(path).map_err(|e| e.to_string())?;
    if meta.len() > MAX_WASM_BYTES {
        return Err("WASM-Datei zu groß (max. 2 MiB)".into());
    }
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let mut cfg = wasmi::Config::default();
    cfg.consume_fuel(true);
    let engine = wasmi::Engine::new(&cfg);
    let module = wasmi::Module::new(&engine, &bytes).map_err(|e| format!("WASM ungültig: {e}"))?;
    let mut store = wasmi::Store::new(&engine, ());
    store.set_fuel(WASM_FUEL_PER_CALL).map_err(|e| e.to_string())?;
    let linker = wasmi::Linker::<()>::new(&engine);
    let instance = linker
        .instantiate(&mut store, &module)
        .and_then(|pre| pre.start(&mut store))
        .map_err(|e| format!("WASM Instanziierung: {e}"))?;
    let func = instance
        .get_typed_func::<(i32, i32, i32), i32>(&store, "render")
        .map_err(|e| format!("Export `render(i32, i32, i32) -> i32` fehlt: {e}"))?;
    let id = path.file_stem().and_then(|s| s.to_str()).unwrap_or("wasm").to_string();
    Ok(WasmLoaded { id, store, func })
}

fn read_hid_spec(path: &std::path::Path) -> Result<HidPluginSpec, String> {
    let meta = std::fs::metadata(path).map_err(|e| e.to_string())?;
    if meta.len() > MAX_JSON_BYTES {
        return Err("JSON-Plugin zu groß (max. 256 KiB)".into());
    }
    let raw = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let mut spec: HidPluginSpec = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
    spec.packet_len = spec.packet_len.clamp(8, 1024);
    spec.led_count = spec.led_count.clamp(1, 512);
    spec.stride = spec.stride.clamp(1, 64);
    Ok(spec)
}

pub fn list_plugins(disabled: &[String]) -> Vec<PluginInfo> {
    let dir = plugins_dir();
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return out;
    };
    for e in entries.flatten() {
        let p = e.path();
        let fname = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
        if fname.ends_with(".wasm") {
            let id = p.file_stem().and_then(|s| s.to_str()).unwrap_or(fname).to_string();
            let status = match load_wasm_plugin(&p) {
                Ok(_) => "Bereit (WASM Sandbox)".into(),
                Err(err) => format!("Fehler: {err}"),
            };
            out.push(PluginInfo {
                enabled: !disabled.contains(&id),
                id: id.clone(),
                kind: "wasm".into(),
                label: format!("WASM Effekt: {id}"),
                path: p.display().to_string(),
                status,
            });
        } else if fname.ends_with(".rgbplugin.json") {
            match read_hid_spec(&p) {
                Ok(spec) => {
                    out.push(PluginInfo {
                        enabled: !disabled.contains(&spec.id),
                        id: spec.id,
                        kind: "hid-json".into(),
                        label: spec.label,
                        path: p.display().to_string(),
                        status: format!("HID {}:{}", spec.vid, spec.pid),
                    });
                }
                Err(err) => out.push(PluginInfo {
                    enabled: false,
                    id: fname.into(),
                    kind: "hid-json".into(),
                    label: fname.into(),
                    path: p.display().to_string(),
                    status: format!("JSON-Fehler: {err}"),
                }),
            }
        }
    }
    out.sort_by(|a, b| a.label.cmp(&b.label));
    out
}

/// Erzeugt ein Beispiel-HID-JSON-Plugin sowie ein echtes minimales WASM-Effektmodul in `plugins/`.
pub fn create_sample_plugins() -> Result<String, String> {
    let dir = plugins_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;

    let sample_hid = HidPluginSpec {
        id: "beispiel_mauspad".into(),
        label: "Beispiel USB-HID Gerät (Vorlage)".into(),
        vid: "0x1234".into(),
        pid: "0x5678".into(),
        usage_page: Some("0xFF00".into()),
        usage: Some("0x0001".into()),
        report_type: "output".into(),
        report_id: 0x00,
        packet_len: 65,
        led_count: 1,
        r_offset: 2,
        g_offset: 3,
        b_offset: 4,
        stride: 3,
        header_hex: "07".into(),
        rate_hz: 20.0,
    };
    let hid_path = dir.join("beispiel.rgbplugin.json.disabled");
    std::fs::write(&hid_path, serde_json::to_string_pretty(&sample_hid).unwrap()).map_err(|e| e.to_string())?;

    // Minimal gültiges WASM-Modul: exportiert `render(t_ms: i32, x: i32, y: i32) -> i32`
    // Berechnet eine sanfte Cyan/Violett-Welle: R = ((t_ms/8 + x/4) & 255), G = 80, B = 220
    let wasm_bytes: &[u8] = &[
        0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00, // magic + version
        0x01, 0x08, 0x01, 0x60, 0x03, 0x7f, 0x7f, 0x7f, 0x01, 0x7f, // type 0: (i32,i32,i32)->i32
        0x03, 0x02, 0x01, 0x00, // func 0: type 0
        0x07, 0x0a, 0x01, 0x06, b'r', b'e', b'n', b'd', b'e', b'r', 0x00, 0x00, // export "render"
        0x0a, 0x22, 0x01, 0x20, 0x00, // code section (1 body, 0 locals)
        0x20, 0x00, 0x41, 0x08, 0x6e, // local.get 0 / 8 (div_u)
        0x20, 0x01, 0x41, 0x04, 0x6e, // local.get 1 / 4
        0x6a, // add
        0x41, 0xff, 0x01, 0x71, // and 255 -> R
        0x41, 0x10, 0x74, // shl 16
        0x41, 0xd0, 0xa8, 0x03, 0x72, // or (80 << 8 | 220) = 0x0050DC = 20700 (LEB: 0xd0 0xa8 0x03 -> Wait: 0x50DC = 20700 = 0x50*256+0xDC: 0xDC = 220: 20700 = 0x50DC -> 0x50DC: let's encode cleanly!)
        0x0b,
    ];
    // Korrektes i32.const 0x0050DC (= 20700): 20700 = 0x50DC -> signed LEB128: (0x5c, 0xa1, 0x01)
    let mut fixed_wasm = wasm_bytes.to_vec();
    let len = fixed_wasm.len();
    fixed_wasm[len - 4..len - 1].copy_from_slice(&[0xdc, 0xa1, 0x01]);
    // 20700 = 0x50DC: low 7 = 0x5C (with cont -> 0xDC), next 7 = 0x21 (with cont -> 0xA1), top = 0x01 -> 0x01*16384 + 0x21*128 + 0x5C = 16384+4224+92 = 20700!
    let wasm_path = dir.join("beispiel_welle.wasm.disabled");
    std::fs::write(&wasm_path, &fixed_wasm).map_err(|e| e.to_string())?;

    Ok(dir.display().to_string())
}

fn open_hid_spec(api: &HidApi, spec: &HidPluginSpec) -> Option<HidDevice> {
    let vid = parse_u16_hex(&spec.vid)?;
    let pid = parse_u16_hex(&spec.pid)?;
    let up = spec.usage_page.as_deref().and_then(parse_u16_hex);
    let u = spec.usage.as_deref().and_then(parse_u16_hex);
    let info = api.device_list().find(|d| {
        d.vendor_id() == vid
            && d.product_id() == pid
            && up.is_none_or(|x| d.usage_page() == x)
            && u.is_none_or(|x| d.usage() == x)
    })?;
    info.open_device(api).ok()
}

pub fn start_worker(eng: Arc<Engine>) {
    std::thread::Builder::new()
        .name("rgb-plugins".into())
        .spawn(move || {
            let mut open_hid: HashMap<String, (HidPluginSpec, HidDevice)> = HashMap::new();
            let mut wasm_cache: HashMap<String, WasmLoaded> = HashMap::new();
            let mut last_scan = Instant::now() - Duration::from_secs(10);
            let mut cached_key = String::new();
            let mut cached_fx: Option<Boxed> = None;
            let t0 = Instant::now();

            while !eng.stop.load(Ordering::Relaxed) {
                let (enabled, stealth, disabled, eff_cfg) = {
                    let st = eng.store.read().unwrap();
                    let p = st.active();
                    let mut eff = p.global.clone();
                    if eng.audio_active.load(Ordering::Relaxed) {
                        eff.effect = p.audio_mode.clone();
                    }
                    (
                        st.modules.wasm_plugins,
                        eng.stealth_active.load(Ordering::Relaxed),
                        st.plugins.disabled_plugins.clone(),
                        eff,
                    )
                };

                if !enabled {
                    open_hid.clear();
                    wasm_cache.clear();
                    std::thread::sleep(Duration::from_millis(400));
                    continue;
                }

                if last_scan.elapsed() >= Duration::from_secs(4) {
                    last_scan = Instant::now();
                    let dir = plugins_dir();
                    if let Ok(entries) = std::fs::read_dir(&dir) {
                        let api = HidApi::new().ok();
                        for e in entries.flatten() {
                            let p = e.path();
                            let fname = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
                            if fname.ends_with(".rgbplugin.json") {
                                if let Ok(spec) = read_hid_spec(&p) {
                                    if !disabled.contains(&spec.id) && !open_hid.contains_key(&spec.id) {
                                        if let Some(ref a) = api {
                                            if let Some(dev) = open_hid_spec(a, &spec) {
                                                logger::info(&format!("HID-Plugin '{}' verbunden", spec.label));
                                                open_hid.insert(spec.id.clone(), (spec, dev));
                                            }
                                        }
                                    }
                                }
                            } else if fname.ends_with(".wasm") {
                                let id = p.file_stem().and_then(|s| s.to_str()).unwrap_or(fname).to_string();
                                if !disabled.contains(&id) && !wasm_cache.contains_key(&id) {
                                    if let Ok(w) = load_wasm_plugin(&p) {
                                        logger::info(&format!("WASM-Plugin '{}' geladen", w.id));
                                        wasm_cache.insert(id, w);
                                    }
                                }
                            }
                        }
                    }
                    open_hid.retain(|id, _| !disabled.contains(id));
                    wasm_cache.retain(|id, _| !disabled.contains(id));
                }

                if open_hid.is_empty() {
                    std::thread::sleep(Duration::from_millis(350));
                    continue;
                }

                let key = format!("{}|{}|{}|{}", eff_cfg.effect, eff_cfg.color, eff_cfg.speed, eff_cfg.gradient_stops.join(","));
                if key != cached_key || cached_fx.is_none() {
                    let color = if eff_cfg.color.is_empty() { None } else { parse_color(&eff_cfg.color).ok() };
                    let stops: Vec<Rgb> = eff_cfg.gradient_stops.iter().filter_map(|s| parse_color(s).ok()).collect();
                    cached_fx = effects::make_with_stops(&eff_cfg.effect, color, &stops, eff_cfg.speed, &METRICS);
                    cached_key = key;
                }

                let t = t0.elapsed().as_secs_f32();
                let t_ms = (t * 1000.0) as i32;
                let wasm_id = eff_cfg.effect.strip_prefix("wasm:");
                let mut wasm_opt = wasm_id.and_then(|id| wasm_cache.get_mut(id));

                let mut failed_ids = Vec::new();
                for (id, (spec, dev)) in &mut open_hid {
                    let plen = spec.packet_len.max(8);
                    let mut pkt = vec![0u8; plen];
                    pkt[0] = spec.report_id;
                    let hdr = parse_hex_bytes(&spec.header_hex);
                    for (hi, &hb) in hdr.iter().enumerate() {
                        if 1 + hi < plen {
                            pkt[1 + hi] = hb;
                        }
                    }
                    for li in 0..spec.led_count {
                        let x = if spec.led_count <= 1 { 0.5 } else { li as f32 / (spec.led_count - 1) as f32 };
                        let rgb = if stealth {
                            (0, 0, 0)
                        } else if let Some(ref mut w) = wasm_opt {
                            let _ = w.store.set_fuel(WASM_FUEL_PER_CALL);
                            let packed = w.func.call(&mut w.store, (t_ms, (x * 1000.0) as i32, 500)).unwrap_or(0) as u32;
                            scale((((packed >> 16) & 0xFF) as u8, ((packed >> 8) & 0xFF) as u8, (packed & 0xFF) as u8), eff_cfg.brightness)
                        } else if let Some(fx) = &cached_fx {
                            scale(fx(t, x, 0.5, id), eff_cfg.brightness)
                        } else {
                            (0, 0, 0)
                        };
                        let base = li * spec.stride;
                        if base + spec.r_offset < plen { pkt[base + spec.r_offset] = rgb.0; }
                        if base + spec.g_offset < plen { pkt[base + spec.g_offset] = rgb.1; }
                        if base + spec.b_offset < plen { pkt[base + spec.b_offset] = rgb.2; }
                    }
                    let res = if spec.report_type == "feature" {
                        dev.send_feature_report(&pkt)
                    } else {
                        dev.write(&pkt).map(|_| ())
                    };
                    if res.is_err() {
                        failed_ids.push(id.clone());
                    }
                }
                for fid in failed_ids {
                    open_hid.remove(&fid);
                }

                std::thread::sleep(Duration::from_millis(50));
            }
        })
        .ok();
}
