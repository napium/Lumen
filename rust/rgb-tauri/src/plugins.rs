use crate::engine::Engine;
use crate::logger;
use crate::state::profiles_path;
use hidapi::{HidApi, HidDevice};
use rgb_core::effects::{self, Boxed};
use rgb_core::metrics::METRICS;
use rgb_core::{parse_color, scale, Rgb};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};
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
    pub file: String,
    /// SHA-256 des Inhalts; eine Bestätigung gilt nur für genau diesen Stand
    pub hash: String,
    pub enabled: bool,
    pub status: String,
}

struct PluginFile {
    path: PathBuf,
    name: String,
    bytes: Vec<u8>,
    hash: String,
}

impl PluginFile {
    fn is_wasm(&self) -> bool {
        self.name.ends_with(".wasm")
    }

    fn stem(&self) -> String {
        self.path.file_stem().and_then(|s| s.to_str()).unwrap_or(&self.name).to_string()
    }

    fn approved(&self, approved: &BTreeMap<String, String>) -> bool {
        approved.get(&self.name) == Some(&self.hash)
    }
}

/// Liest die Plugin-Dateien einmal ein; geprüft und geladen wird derselbe Inhalt.
fn plugin_files() -> Vec<PluginFile> {
    let Ok(entries) = std::fs::read_dir(plugins_dir()) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter_map(|e| {
            let path = e.path();
            let name = path.file_name()?.to_str()?.to_string();
            let limit = if name.ends_with(".wasm") {
                MAX_WASM_BYTES
            } else if name.ends_with(".rgbplugin.json") {
                MAX_JSON_BYTES
            } else {
                return None;
            };
            // Zu große Dateien werden gar nicht erst eingelesen
            let bytes = if e.metadata().ok()?.len() > limit { Vec::new() } else { std::fs::read(&path).ok()? };
            let hash = Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
            Some(PluginFile { path, name, bytes, hash })
        })
        .collect()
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
    store: wasmi::Store<wasmi::StoreLimits>,
    func: wasmi::TypedFunc<(i32, i32, i32), i32>,
}

const MAX_WASM_BYTES: u64 = 2 * 1024 * 1024;
const MAX_JSON_BYTES: u64 = 256 * 1024;
const WASM_FUEL_PER_CALL: u64 = 50_000;
const MAX_WASM_MEMORY: usize = 16 * 1024 * 1024;

fn load_wasm_plugin(bytes: &[u8]) -> Result<WasmLoaded, String> {
    if bytes.is_empty() {
        return Err("WASM-Datei leer oder zu groß (max. 2 MiB)".into());
    }
    let mut cfg = wasmi::Config::default();
    cfg.consume_fuel(true);
    let engine = wasmi::Engine::new(&cfg);
    let module = wasmi::Module::new(&engine, bytes).map_err(|e| format!("WASM ungültig: {e}"))?;
    let limits = wasmi::StoreLimitsBuilder::new()
        .memory_size(MAX_WASM_MEMORY)
        .table_elements(10_000)
        .instances(1)
        .memories(1)
        .tables(4)
        .build();
    let mut store = wasmi::Store::new(&engine, limits);
    store.limiter(|limits| limits);
    store.set_fuel(WASM_FUEL_PER_CALL).map_err(|e| e.to_string())?;
    let linker = wasmi::Linker::<wasmi::StoreLimits>::new(&engine);
    let instance = linker
        .instantiate(&mut store, &module)
        .and_then(|pre| pre.start(&mut store))
        .map_err(|e| format!("WASM Instanziierung: {e}"))?;
    let func = instance
        .get_typed_func::<(i32, i32, i32), i32>(&store, "render")
        .map_err(|e| format!("Export `render(i32, i32, i32) -> i32` fehlt: {e}"))?;
    Ok(WasmLoaded { store, func })
}

fn read_hid_spec(bytes: &[u8]) -> Result<HidPluginSpec, String> {
    if bytes.is_empty() {
        return Err("JSON-Plugin leer oder zu groß (max. 256 KiB)".into());
    }
    let mut spec: HidPluginSpec = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
    spec.packet_len = spec.packet_len.clamp(8, 1024);
    spec.led_count = spec.led_count.clamp(1, 512);
    spec.stride = spec.stride.clamp(1, 64);
    Ok(spec)
}

pub fn list_plugins(approved: &BTreeMap<String, String>) -> Vec<PluginInfo> {
    let mut out: Vec<PluginInfo> = plugin_files()
        .into_iter()
        .map(|f| {
            let enabled = f.approved(approved);
            let (id, kind, label, status) = if f.is_wasm() {
                // Unbestätigte Module werden nur beschrieben, nicht ausgeführt
                let status = if !enabled {
                    "Nicht aktiviert".into()
                } else {
                    match load_wasm_plugin(&f.bytes) {
                        Ok(_) => "Bereit (WASM Sandbox)".into(),
                        Err(err) => format!("Fehler: {err}"),
                    }
                };
                (f.stem(), "wasm", format!("WASM Effekt: {}", f.stem()), status)
            } else {
                match read_hid_spec(&f.bytes) {
                    Ok(spec) => {
                        let status = format!("HID {}:{}", spec.vid, spec.pid);
                        (spec.id, "hid-json", spec.label, status)
                    }
                    Err(err) => (f.name.clone(), "hid-json", f.name.clone(), format!("JSON-Fehler: {err}")),
                }
            };
            PluginInfo {
                id,
                kind: kind.into(),
                label,
                path: f.path.display().to_string(),
                file: f.name,
                hash: f.hash,
                enabled,
                status,
            }
        })
        .collect();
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

    let wasm_path = dir.join("beispiel_welle.wasm.disabled");
    std::fs::write(&wasm_path, SAMPLE_WASM).map_err(|e| e.to_string())?;

    Ok(dir.display().to_string())
}

/// Minimales WASM-Modul mit `render(t_ms: i32, x: i32, y: i32) -> i32`:
/// R = (t_ms/8 + x/4) & 255, G = 0x50, B = 0xDC
const SAMPLE_WASM: &[u8] = &[
    0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00, // magic + version
    0x01, 0x08, 0x01, 0x60, 0x03, 0x7f, 0x7f, 0x7f, 0x01, 0x7f, // type 0: (i32,i32,i32)->i32
    0x03, 0x02, 0x01, 0x00, // func 0: type 0
    0x07, 0x0a, 0x01, 0x06, b'r', b'e', b'n', b'd', b'e', b'r', 0x00, 0x00, // export "render"
    0x0a, 0x1b, 0x01, 0x19, 0x00, // code section: 1 body, 0 locals
    0x20, 0x00, 0x41, 0x08, 0x6e, // local.get 0, / 8
    0x20, 0x01, 0x41, 0x04, 0x6e, // local.get 1, / 4
    0x6a, // add
    0x41, 0xff, 0x01, 0x71, // & 255
    0x41, 0x10, 0x74, // << 16
    0x41, 0xdc, 0xa1, 0x01, 0x72, // | 0x50DC
    0x0b,
];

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
            // HID nach Dateiname, WASM nach Effekt-ID; der Hash merkt sich den geladenen Stand
            let mut open_hid: HashMap<String, (String, HidPluginSpec, HidDevice)> = HashMap::new();
            let mut wasm_cache: HashMap<String, (String, WasmLoaded)> = HashMap::new();
            let mut last_scan = Instant::now() - Duration::from_secs(10);
            let mut cached_key = String::new();
            let mut cached_fx: Option<Boxed> = None;
            let t0 = Instant::now();

            while !eng.stop.load(Ordering::Relaxed) {
                let (enabled, stealth, approved, eff_cfg) = {
                    let st = eng.store.read().unwrap();
                    let p = st.active();
                    let mut eff = p.global.clone();
                    if eng.audio_active.load(Ordering::Relaxed) {
                        eff.effect = p.audio_mode.clone();
                    }
                    (
                        st.modules.wasm_plugins,
                        eng.stealth_active.load(Ordering::Relaxed),
                        st.plugins.approved.clone(),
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
                    let files = plugin_files();
                    // Zurückgezogene, geänderte oder gelöschte Plugins entladen
                    let current = |name: &str, hash: &str| files.iter().any(|f| f.name == name && f.hash == hash && f.approved(&approved));
                    open_hid.retain(|name, (hash, _, _)| current(name, hash));
                    wasm_cache.retain(|id, (hash, _)| current(&format!("{id}.wasm"), hash));
                    let api = HidApi::new().ok();
                    for f in files.iter().filter(|f| f.approved(&approved)) {
                        if f.is_wasm() {
                            let id = f.stem();
                            if !wasm_cache.contains_key(&id) {
                                if let Ok(w) = load_wasm_plugin(&f.bytes) {
                                    logger::info(&format!("WASM-Plugin '{id}' geladen"));
                                    wasm_cache.insert(id, (f.hash.clone(), w));
                                }
                            }
                        } else if !open_hid.contains_key(&f.name) {
                            let (Ok(spec), Some(api)) = (read_hid_spec(&f.bytes), api.as_ref()) else {
                                continue;
                            };
                            if let Some(dev) = open_hid_spec(api, &spec) {
                                logger::info(&format!("HID-Plugin '{}' verbunden", spec.label));
                                open_hid.insert(f.name.clone(), (f.hash.clone(), spec, dev));
                            }
                        }
                    }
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
                let mut wasm_opt = wasm_id.and_then(|id| wasm_cache.get_mut(id)).map(|(_, w)| w);

                let mut failed_ids = Vec::new();
                for (name, (_, spec, dev)) in &mut open_hid {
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
                            scale(fx(t, x, 0.5, &spec.id), eff_cfg.brightness)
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
                        failed_ids.push(name.clone());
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

#[cfg(test)]
mod tests {
    use super::*;

    fn module_with_memory(pages_leb: &[u8]) -> Vec<u8> {
        let mut wasm = b"\0asm\x01\0\0\0\x01\x08\x01\x60\x03\x7f\x7f\x7f\x01\x7f\x03\x02\x01\x00".to_vec();
        wasm.extend_from_slice(&[0x05, pages_leb.len() as u8 + 2, 0x01, 0x00]);
        wasm.extend_from_slice(pages_leb);
        wasm.extend_from_slice(b"\x07\x0a\x01\x06render\x00\x00\x0a\x06\x01\x04\x00\x41\x00\x0b");
        wasm
    }

    #[test]
    fn wasm_memory_is_limited() {
        assert!(load_wasm_plugin(&module_with_memory(&[0x01])).is_ok());
        assert!(load_wasm_plugin(&module_with_memory(&[0xe8, 0x07])).is_err()); // 1000 Seiten = 64 MiB
    }

    #[test]
    fn sample_module_renders() {
        let mut w = load_wasm_plugin(SAMPLE_WASM).unwrap();
        assert_eq!(w.func.call(&mut w.store, (800, 40, 0)).unwrap(), (110 << 16) | 0x50DC);
    }

    #[test]
    fn approval_is_bound_to_content() {
        let file = PluginFile { path: "a.wasm".into(), name: "a.wasm".into(), bytes: Vec::new(), hash: "neu".into() };
        let mut approved = BTreeMap::new();
        assert!(!file.approved(&approved));
        approved.insert("a.wasm".to_string(), "alt".to_string());
        assert!(!file.approved(&approved));
        approved.insert("a.wasm".to_string(), "neu".to_string());
        assert!(file.approved(&approved));
    }
}
