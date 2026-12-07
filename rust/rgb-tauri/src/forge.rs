use crate::state::{profiles_path, HardwareCardSpec, ModuleConfig};
use hidapi::HidApi;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct DiscoveredHid {
    pub vendor: String,
    pub vid: String,
    pub pid: String,
    pub product: String,
    pub usage_page: String,
    pub usage: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ForgePlan {
    pub app_name: String,
    pub detected_drivers: Vec<String>,
    pub unknown_rgb_hid: Vec<DiscoveredHid>,
    pub hardware_json: Vec<HardwareCardSpec>,
    pub modules: ModuleConfig,
    pub gh_command: String,
}

fn known_vendor(vid: u16) -> Option<&'static str> {
    match vid {
        0x1B1C => Some("Corsair"),
        0x048D => Some("Gigabyte (ITE)"),
        0x0B05 => Some("ASUS Aura"),
        0x1462 => Some("MSI Mystic Light"),
        0x26CE => Some("ASRock Polychrome"),
        0x1E71 => Some("NZXT"),
        0x0CF2 => Some("Lian Li"),
        0x1532 => Some("Razer"),
        0x046D => Some("Logitech"),
        0x054C => Some("Sony DualSense"),
        0x1038 => Some("SteelSeries"),
        0x2516 => Some("Cooler Master"),
        0x0C70 => Some("Aquacomputer"),
        0x31E3 => Some("Wooting"),
        0xCB00 => Some("0xCB (QMK/Vial)"),
        _ => None,
    }
}

pub fn scan_local_hid() -> Result<Vec<DiscoveredHid>, String> {
    let api = HidApi::new().map_err(|e| e.to_string())?;
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for d in api.device_list() {
        let Some(vname) = known_vendor(d.vendor_id()) else { continue };
        let key = (d.vendor_id(), d.product_id(), d.usage_page(), d.usage());
        if !seen.insert(key) {
            continue;
        }
        out.push(DiscoveredHid {
            vendor: vname.into(),
            vid: format!("0x{:04X}", d.vendor_id()),
            pid: format!("0x{:04X}", d.product_id()),
            product: d.product_string().unwrap_or("").trim().to_string(),
            usage_page: format!("0x{:04X}", d.usage_page()),
            usage: format!("0x{:04X}", d.usage()),
        });
    }
    Ok(out)
}

/// Analysiert entweder einen lokalen HID-Scan oder ein hochgeladenes `discover_hardware.py --json`.
fn sanitize_app_slug(s: &str) -> String {
    let cleaned: String = s
        .trim()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect();
    let trimmed = cleaned.trim_matches('_');
    if trimmed.is_empty() {
        "lumen_custom".into()
    } else {
        trimmed.chars().take(48).collect()
    }
}

pub fn generate_plan(
    app_name: &str,
    scan_json: Option<&str>,
    fan_leds_per_fan: usize,
    fan_count: usize,
) -> Result<ForgePlan, String> {
    let safe_name = sanitize_app_slug(app_name);
    let app_name = safe_name.as_str();

    let hid_list: Vec<DiscoveredHid> = if let Some(raw) = scan_json {
        let val: serde_json::Value = serde_json::from_str(raw).map_err(|e| format!("Ungültiges Scan-JSON: {e}"))?;
        if let Some(arr) = val.get("hid_devices").and_then(|v| v.as_array()) {
            arr.iter()
                .filter_map(|x| serde_json::from_value::<DiscoveredHid>(x.clone()).ok())
                .collect()
        } else if let Some(arr) = val.as_array() {
            arr.iter()
                .filter_map(|x| serde_json::from_value::<DiscoveredHid>(x.clone()).ok())
                .collect()
        } else {
            return Err("Erwartet wird die Ausgabe von `discover_hardware.py --json`".into());
        }
    } else {
        scan_local_hid()?
    };

    let has_vid_pid = |v: &str, p: &str| {
        hid_list
            .iter()
            .any(|h| h.vid.eq_ignore_ascii_case(v) && h.pid.eq_ignore_ascii_case(p))
    };

    let mut detected = Vec::new();
    let mut unknown = Vec::new();
    let mut specs = Vec::new();
    let mut mods = ModuleConfig {
        smarthome: false,
        h150i_cooling: false,
        nanoleaf: false,
        openrgb_bridge: false,
        wasm_plugins: false,
        forge: false,
        local_api: false,
        chroma_emulator: false,
        gamesense_emulator: false,
        cs2_gsi: false,
    };

    if has_vid_pid("0x1B1C", "0x0C1A") {
        detected.push("fans (Corsair Node CORE)".into());
        let per = fan_leds_per_fan.clamp(4, 34);
        let cnt = fan_count.clamp(1, 6);
        specs.push(HardwareCardSpec {
            id: "fans_front".into(),
            hw_id: "fans".into(),
            label: format!("Lüfter ({cnt}×)"),
            default_leds: per * cnt,
            led_offset: 0,
            default_rate: 30.0,
            default_pos: [0.80, 0.48],
            canvas_span: [0.16, 0.42],
        });
    }
    if has_vid_pid("0x1B1C", "0x0C22") || has_vid_pid("0x1B1C", "0x0C20") || has_vid_pid("0x1B1C", "0x0C21") {
        detected.push("aio (Corsair CoolIT / H150i)".into());
        mods.h150i_cooling = true;
        specs.push(HardwareCardSpec {
            id: "aio".into(),
            hw_id: "aio".into(),
            label: "Pumpenkopf (AIO)".into(),
            default_leds: 16,
            led_offset: 0,
            default_rate: 20.0,
            default_pos: [0.47, 0.44],
            canvas_span: [0.12, 0.16],
        });
    }
    if has_vid_pid("0x048D", "0x5702") {
        detected.push("board (Gigabyte IT5702)".into());
        specs.push(HardwareCardSpec {
            id: "board".into(),
            hw_id: "board".into(),
            label: "Mainboard (IT5702)".into(),
            default_leds: 7,
            led_offset: 0,
            default_rate: 8.0,
            default_pos: [0.32, 0.44],
            canvas_span: [0.14, 0.18],
        });
    }
    if has_vid_pid("0x054C", "0x0CE6") {
        detected.push("pad (Sony DualSense)".into());
        specs.push(HardwareCardSpec {
            id: "pad".into(),
            hw_id: "pad".into(),
            label: "Controller (DualSense)".into(),
            default_leds: 1,
            led_offset: 0,
            default_rate: 30.0,
            default_pos: [0.16, 0.78],
            canvas_span: [0.10, 0.10],
        });
    }
    if has_vid_pid("0x046D", "0xC53F") {
        detected.push("mouse (Logitech Lightspeed)".into());
        specs.push(HardwareCardSpec {
            id: "mouse".into(),
            hw_id: "mouse".into(),
            label: "Maus (Logitech)".into(),
            default_leds: 1,
            led_offset: 0,
            default_rate: 20.0,
            default_pos: [0.30, 0.82],
            canvas_span: [0.08, 0.10],
        });
    }
    if has_vid_pid("0xCB00", "0x1337") {
        detected.push("macropad (0xCB 1337 VialRGB)".into());
        specs.push(HardwareCardSpec {
            id: "macropad".into(),
            hw_id: "macropad".into(),
            label: "0xCB 1337 (Makropad)".into(),
            default_leds: 12,
            led_offset: 0,
            default_rate: 25.0,
            default_pos: [0.80, 0.78],
            canvas_span: [0.14, 0.12],
        });
    }

    // RAM / GPU aus JSON-Systembericht erkennen (falls vorhanden)
    if let Some(raw) = scan_json {
        if raw.contains("CMW") || raw.contains("Corsair") {
            detected.push("ram (Corsair Vengeance SMBus)".into());
            specs.push(HardwareCardSpec {
                id: "ram".into(),
                hw_id: "ram".into(),
                label: "RAM (Vengeance)".into(),
                default_leds: 40,
                led_offset: 0,
                default_rate: 30.0,
                default_pos: [0.63, 0.44],
                canvas_span: [0.14, 0.24],
            });
        }
        if raw.contains("SUBSYS_24131458") || raw.contains("VEN_1002") {
            detected.push("gpu (AMD ADL)".into());
            specs.push(HardwareCardSpec {
                id: "gpu".into(),
                hw_id: "gpu".into(),
                label: "GPU (AMD)".into(),
                default_leds: 5,
                led_offset: 0,
                default_rate: 4.0,
                default_pos: [0.47, 0.76],
                canvas_span: [0.24, 0.08],
            });
        }
    }

    for h in &hid_list {
        let known = matches!(
            (h.vid.to_ascii_uppercase().as_str(), h.pid.to_ascii_uppercase().as_str()),
            ("0x1B1C", "0x0C1A")
                | ("0x1B1C", "0x0C22")
                | ("0x1B1C", "0x0C20")
                | ("0x1B1C", "0x0C21")
                | ("0x048D", "0x5702")
                | ("0x054C", "0x0CE6")
                | ("0xCB00", "0x1337")
        );
        if !known {
            unknown.push(h.clone());
        }
    }
    if !unknown.is_empty() {
        mods.openrgb_bridge = true;
    }

    let hw_json_str = serde_json::to_string(&specs).unwrap_or_else(|_| "[]".into());
    let gh_command = format!(
        "gh workflow run forge.yml -R napium/Lumen -f app_name=\"{}\" -f fan_leds={}",
        app_name,
        fan_leds_per_fan * fan_count
    );
    let _ = hw_json_str;

    Ok(ForgePlan {
        app_name: app_name.into(),
        detected_drivers: detected,
        unknown_rgb_hid: unknown,
        hardware_json: specs,
        modules: mods,
        gh_command,
    })
}

pub fn export_bundle(plan: &ForgePlan) -> Result<String, String> {
    let slug = sanitize_app_slug(&plan.app_name).to_ascii_lowercase();
    let dir = profiles_path().with_file_name(format!("forge_{slug}"));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    std::fs::write(
        dir.join("hardware.json"),
        serde_json::to_string_pretty(&plan.hardware_json).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    std::fs::write(
        dir.join("forge_plan.json"),
        serde_json::to_string_pretty(plan).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    Ok(dir.display().to_string())
}
