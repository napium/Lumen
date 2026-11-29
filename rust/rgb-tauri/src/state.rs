use rgb_core::config::{self, Config};
use rgb_core::{parse_color, HardwareLighting, HardwareMode};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct HardwareEffectConfig {
    /// "off" | "static" | "pulse" | "cycle"
    pub mode: String,
    pub color: String,
    /// 0 = langsam, 1 = mittel, 2 = schnell
    pub speed: u8,
    pub brightness: u8,
}

impl Default for HardwareEffectConfig {
    fn default() -> Self {
        Self {
            mode: "static".into(),
            color: "006EFF".into(),
            speed: 1,
            brightness: 120,
        }
    }
}

impl HardwareEffectConfig {
    pub fn to_core(&self) -> HardwareLighting {
        let mode = match self.mode.as_str() {
            "off" => HardwareMode::Off,
            "pulse" => HardwareMode::Pulse,
            "cycle" => HardwareMode::Cycle,
            _ => HardwareMode::Static,
        };
        let color = parse_color(&self.color).unwrap_or((0, 110, 255));
        HardwareLighting {
            mode,
            color,
            speed: self.speed.min(2),
            brightness: self.brightness,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct HardwareSettings {
    pub apply_on_exit: bool,
    pub global: HardwareEffectConfig,
    /// Optionale Ausnahmen pro physischem Hardware-Controller (`board`, `gpu`, `fans`, `ram`, `aio`, `pad`)
    pub overrides: BTreeMap<String, HardwareEffectConfig>,
}

impl Default for HardwareSettings {
    fn default() -> Self {
        Self {
            apply_on_exit: true,
            global: HardwareEffectConfig::default(),
            overrides: BTreeMap::new(),
        }
    }
}

impl HardwareSettings {
    pub fn resolve(&self, hw_id: &str) -> &HardwareEffectConfig {
        self.overrides.get(hw_id).unwrap_or(&self.global)
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct OverlayLayer {
    pub enabled: bool,
    pub effect: String,
    pub color: String,
    pub speed: f32,
    pub direction: String,
    /// "add" | "alpha" | "normal" | "mask"
    pub blend_mode: String,
    pub opacity: f32,
}

impl Default for OverlayLayer {
    fn default() -> Self {
        Self {
            enabled: false,
            effect: "comet".into(),
            color: "FFFFFF".into(),
            speed: 0.35,
            direction: "forward".into(),
            blend_mode: "add".into(),
            opacity: 0.6,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct EffectConfig {
    pub effect: String,
    pub color: String,
    pub speed: f32,
    /// "forward" | "backward" | "vertical"
    pub direction: String,
    pub brightness: u8,
    pub gradient_stops: Vec<String>,
    pub overlay: Option<OverlayLayer>,
}

impl Default for EffectConfig {
    fn default() -> Self {
        Self {
            effect: "system".into(),
            color: "00E5FF".into(),
            speed: 0.3,
            direction: "forward".into(),
            brightness: 200,
            gradient_stops: vec!["00E5FF".into(), "7B2CBF".into(), "FF0080".into()],
            overlay: None,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct DeviceConfig {
    pub enabled: bool,
    pub brightness: u8,
    pub group: String,
    pub override_effect: Option<EffectConfig>,
    pub led_overrides: BTreeMap<usize, String>,
    pub canvas_pos: Option<[f32; 2]>,
    pub gamma: f32,
    pub white_balance: [u8; 3],
}

impl Default for DeviceConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            brightness: 255,
            group: String::new(),
            override_effect: None,
            led_overrides: BTreeMap::new(),
            canvas_pos: None,
            gamma: 1.0,
            white_balance: [255, 255, 255],
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Profile {
    pub name: String,
    pub global: EffectConfig,
    pub groups: BTreeMap<String, EffectConfig>,
    pub devices: BTreeMap<String, DeviceConfig>,
    pub auto_audio: bool,
    /// "audio" | "audio_pulse" | "audio_vu"
    pub audio_mode: String,
    pub audio_gain: f32,
    pub player: String,
    pub stop_delay: f32,
    pub swatches: Vec<String>,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            name: "Standard".into(),
            global: EffectConfig::default(),
            groups: BTreeMap::new(),
            devices: BTreeMap::new(),
            auto_audio: true,
            audio_mode: "audio".into(),
            audio_gain: 1.0,
            player: "Spotify.exe".into(),
            stop_delay: 8.0,
            swatches: vec![
                "00E5FF".into(),
                "FF0080".into(),
                "FF3B30".into(),
                "FF9500".into(),
                "FFD60A".into(),
                "30D158".into(),
                "0A84FF".into(),
                "FFD8B0".into(),
            ],
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct AutoRule {
    pub id: String,
    pub enabled: bool,
    pub name: String,
    /// "process" | "time" | "temp"
    pub kind: String,
    pub match_value: String,
    pub profile_name: String,
}

impl Default for AutoRule {
    fn default() -> Self {
        Self {
            id: "rule-1".into(),
            enabled: false,
            name: "Spiel erkannt".into(),
            kind: "process".into(),
            match_value: "cs2.exe, Cyberpunk2077.exe".into(),
            profile_name: "Gaming".into(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct HardwareCardSpec {
    pub id: String,
    pub hw_id: String,
    pub label: String,
    pub default_leds: usize,
    pub led_offset: usize,
    pub default_rate: f32,
    pub default_pos: [f32; 2],
    pub canvas_span: [f32; 2],
}

impl Default for HardwareCardSpec {
    fn default() -> Self {
        Self {
            id: "custom".into(),
            hw_id: "board".into(),
            label: "Custom".into(),
            default_leds: 1,
            led_offset: 0,
            default_rate: 20.0,
            default_pos: [0.5, 0.5],
            canvas_span: [0.15, 0.15],
        }
    }
}

pub fn default_card_specs() -> Vec<HardwareCardSpec> {
    vec![
        HardwareCardSpec { id: "fans_rear".into(), hw_id: "fans".into(), label: "Hecklüfter".into(), default_leds: 8, led_offset: 24, default_rate: 30.0, default_pos: [0.16, 0.44], canvas_span: [0.10, 0.14] },
        HardwareCardSpec { id: "fans_top".into(), hw_id: "fans".into(), label: "Lüfter Oben (2x)".into(), default_leds: 16, led_offset: 32, default_rate: 30.0, default_pos: [0.47, 0.17], canvas_span: [0.28, 0.12] },
        HardwareCardSpec { id: "fans_front".into(), hw_id: "fans".into(), label: "Frontlüfter (3x)".into(), default_leds: 24, led_offset: 0, default_rate: 30.0, default_pos: [0.83, 0.48], canvas_span: [0.10, 0.44] },
        HardwareCardSpec { id: "board".into(), hw_id: "board".into(), label: "Mainboard (IT5702)".into(), default_leds: 7, led_offset: 0, default_rate: 8.0, default_pos: [0.32, 0.44], canvas_span: [0.14, 0.18] },
        HardwareCardSpec { id: "aio".into(), hw_id: "aio".into(), label: "Pumpenkopf (H150i)".into(), default_leds: 16, led_offset: 0, default_rate: 20.0, default_pos: [0.47, 0.44], canvas_span: [0.12, 0.16] },
        HardwareCardSpec { id: "ram".into(), hw_id: "ram".into(), label: "RAM (4x Vengeance)".into(), default_leds: 40, led_offset: 0, default_rate: 20.0, default_pos: [0.63, 0.44], canvas_span: [0.14, 0.24] },
        HardwareCardSpec { id: "gpu".into(), hw_id: "gpu".into(), label: "GPU (RX 7800 XT)".into(), default_leds: 5, led_offset: 0, default_rate: 4.0, default_pos: [0.47, 0.76], canvas_span: [0.24, 0.08] },
        HardwareCardSpec { id: "pad".into(), hw_id: "pad".into(), label: "Controller (DualSense)".into(), default_leds: 1, led_offset: 0, default_rate: 30.0, default_pos: [0.16, 0.78], canvas_span: [0.10, 0.10] },
        HardwareCardSpec { id: "macropad".into(), hw_id: "macropad".into(), label: "0xCB 1337 (Makropad)".into(), default_leds: 12, led_offset: 0, default_rate: 25.0, default_pos: [0.80, 0.78], canvas_span: [0.14, 0.12] },
    ]
}

pub fn hardware_layout_path() -> PathBuf {
    config::config_path().with_file_name("hardware.json")
}

pub fn load_card_specs() -> Vec<HardwareCardSpec> {
    let path = hardware_layout_path();
    if let Ok(s) = std::fs::read_to_string(&path) {
        if let Ok(parsed) = serde_json::from_str::<Vec<HardwareCardSpec>>(&s) {
            if !parsed.is_empty() {
                return parsed;
            }
        }
    }
    default_card_specs()
}

pub fn export_card_specs() -> anyhow::Result<PathBuf> {
    let path = hardware_layout_path();
    let specs = load_card_specs();
    std::fs::write(&path, serde_json::to_string_pretty(&specs)?)?;
    Ok(path)
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct AutomationSettings {
    pub lock_stealth: bool,
    pub temp_warning_c: f32,
    pub api_enabled: bool,
    pub api_port: u16,
    pub rules: Vec<AutoRule>,
}

impl Default for AutomationSettings {
    fn default() -> Self {
        Self {
            lock_stealth: true,
            temp_warning_c: 45.0,
            api_enabled: true,
            api_port: 27182,
            rules: Vec::new(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct ProfileStore {
    pub active_profile: String,
    pub profiles: Vec<Profile>,
    pub hardware: HardwareSettings,
    pub automation: AutomationSettings,
}

impl Default for ProfileStore {
    fn default() -> Self {
        let base = config::load();
        let std_profile = Profile {
            name: "Standard".into(),
            global: EffectConfig {
                effect: base.idle_effect,
                color: if base.idle_color.is_empty() { "00E5FF".into() } else { base.idle_color },
                speed: base.idle_speed,
                direction: "forward".into(),
                brightness: base.brightness,
                ..Default::default()
            },
            auto_audio: base.auto_audio,
            player: base.player,
            stop_delay: base.stop_delay,
            ..Default::default()
        };
        let gaming = Profile {
            name: "Gaming".into(),
            global: EffectConfig {
                effect: "rainbow".into(),
                color: "00E5FF".into(),
                speed: 0.45,
                direction: "forward".into(),
                brightness: 230,
                ..Default::default()
            },
            auto_audio: true,
            ..Default::default()
        };
        let work = Profile {
            name: "Arbeit / Warmweiß".into(),
            global: EffectConfig {
                effect: "static".into(),
                color: "FFD8B0".into(),
                speed: 0.2,
                direction: "forward".into(),
                brightness: 160,
                ..Default::default()
            },
            auto_audio: false,
            ..Default::default()
        };
        let stealth = Profile {
            name: "Stealth / Aus".into(),
            global: EffectConfig {
                effect: "off".into(),
                color: "000000".into(),
                speed: 0.2,
                direction: "forward".into(),
                brightness: 0,
                ..Default::default()
            },
            auto_audio: false,
            ..Default::default()
        };
        let base_hw_color = if std_profile.global.color.is_empty() {
            "006EFF".to_string()
        } else {
            std_profile.global.color.clone()
        };
        let hardware = HardwareSettings {
            apply_on_exit: true,
            global: HardwareEffectConfig {
                mode: "static".into(),
                color: base_hw_color,
                speed: 1,
                brightness: 120,
            },
            overrides: BTreeMap::new(),
        };
        Self {
            active_profile: "Standard".into(),
            profiles: vec![std_profile, gaming, work, stealth],
            hardware,
            automation: AutomationSettings::default(),
        }
    }
}

impl ProfileStore {
    pub fn active(&self) -> &Profile {
        self.profiles
            .iter()
            .find(|p| p.name == self.active_profile)
            .unwrap_or(&self.profiles[0])
    }

    pub fn active_mut(&mut self) -> &mut Profile {
        let idx = self
            .profiles
            .iter()
            .position(|p| p.name == self.active_profile)
            .unwrap_or(0);
        &mut self.profiles[idx]
    }
}

pub fn profiles_path() -> PathBuf {
    config::config_path().with_file_name("rgb_profiles.json")
}

pub fn load_store() -> ProfileStore {
    let path = profiles_path();
    let mut store = match std::fs::read_to_string(&path) {
        Ok(s) => serde_json::from_str::<ProfileStore>(&s).unwrap_or_default(),
        Err(_) => {
            let st = ProfileStore::default();
            let _ = save_store(&st);
            st
        }
    };
    if store.profiles.is_empty() {
        store = ProfileStore::default();
    }
    store
}

pub fn save_store(store: &ProfileStore) -> anyhow::Result<()> {
    let path = profiles_path();
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(store)?)?;
    std::fs::rename(&tmp, &path)?;

    // Kompatibilität mit rgb_config.json wahren
    let active = store.active();
    let compat = Config {
        idle_effect: active.global.effect.clone(),
        idle_color: active.global.color.clone(),
        idle_speed: active.global.speed,
        brightness: active.global.brightness,
        auto_audio: active.auto_audio,
        player: active.player.clone(),
        stop_delay: active.stop_delay,
    };
    let _ = config::save(&compat);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_profile_store_deserializes_with_hardware_defaults() {
        let legacy_json = r#"{"active_profile":"Standard","profiles":[{"name":"Standard"}]}"#;
        let store: ProfileStore = serde_json::from_str(legacy_json).unwrap();
        assert!(store.hardware.apply_on_exit);
        assert_eq!(store.hardware.global.mode, "static");
        assert!(store.hardware.overrides.is_empty());
    }

    #[test]
    fn hardware_resolve_and_to_core() {
        let mut hw = HardwareSettings::default();
        hw.overrides.insert(
            "gpu".into(),
            HardwareEffectConfig {
                mode: "pulse".into(),
                color: "FF0055".into(),
                speed: 9,
                brightness: 180,
            },
        );
        let gpu_core = hw.resolve("gpu").to_core();
        assert_eq!(gpu_core.mode, HardwareMode::Pulse);
        assert_eq!(gpu_core.color, (255, 0, 85));
        assert_eq!(gpu_core.speed, 2);
        assert_eq!(gpu_core.brightness, 180);

        let board_core = hw.resolve("board").to_core();
        assert_eq!(board_core.mode, HardwareMode::Static);
    }
}
