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
pub struct EffectConfig {
    pub effect: String,
    pub color: String,
    pub speed: f32,
    /// "forward" | "backward" | "vertical"
    pub direction: String,
    pub brightness: u8,
}

impl Default for EffectConfig {
    fn default() -> Self {
        Self {
            effect: "system".into(),
            color: "00E5FF".into(),
            speed: 0.3,
            direction: "forward".into(),
            brightness: 200,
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
pub struct ProfileStore {
    pub active_profile: String,
    pub profiles: Vec<Profile>,
    pub hardware: HardwareSettings,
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
