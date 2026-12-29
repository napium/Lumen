use crate::secrets;
use rgb_core::config::{self, Config};
use rgb_core::{parse_color, HardwareLighting, HardwareMode};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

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

fn default_fans_leds() -> usize {
    48
}

fn default_true() -> bool {
    true
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct HardwareSettings {
    pub apply_on_exit: bool,
    #[serde(default = "default_fans_leds")]
    pub fans_leds: usize,
    /// Reihenfolge der RAM-Module von links nach rechts (Indizes der erkannten Module); leer = Standard
    #[serde(default)]
    pub ram_order: Vec<usize>,
    #[serde(default = "default_true")]
    pub auto_test_new_hardware: bool,
    pub global: HardwareEffectConfig,
    /// Optionale Ausnahmen pro physischem Hardware-Controller (`board`, `gpu`, `fans`, `ram`, `aio`, `pad`)
    pub overrides: BTreeMap<String, HardwareEffectConfig>,
}

impl Default for HardwareSettings {
    fn default() -> Self {
        Self {
            apply_on_exit: true,
            fans_leds: default_fans_leds(),
            ram_order: Vec::new(),
            auto_test_new_hardware: true,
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
    /// Position relativ zum Anker-Bereich (siehe `anchor`)
    pub canvas_pos: Option<[f32; 2]>,
    /// Bereich, an dem das Gerät andockt und mitwandert: "pc", "screen" oder "room"; `None` = nach Gerätetyp
    pub anchor: Option<String>,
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
            anchor: None,
            gamma: 1.0,
            white_balance: [255, 255, 255],
        }
    }
}

/// Peripherie, die standardmäßig frei im Raum statt im PC-Gehäuse liegt
pub fn is_external_device(id: &str, hw_id: &str) -> bool {
    const EXTERNAL: [&str; 5] = ["pad", "macropad", "mouse", "keyboard", "headset"];
    EXTERNAL.contains(&id) || EXTERNAL.contains(&hw_id)
}

pub fn device_anchor(cfg: &DeviceConfig, id: &str, hw_id: &str) -> &'static str {
    match cfg.anchor.as_deref() {
        Some("pc") => "pc",
        Some("screen") => "screen",
        Some("room") => "room",
        _ if is_external_device(id, hw_id) => "room",
        _ => "pc",
    }
}

const DEFAULT_SCREEN_BOX: [f32; 4] = [0.50, 0.20, 0.42, 0.24];

/// Position im gemeinsamen Effekt-Raum. Monitor-verankerte Geräte liegen relativ zum Monitor
/// und werden hier in Canvas-Koordinaten umgerechnet; alle anderen Anker bleiben unverändert.
pub fn device_effect_pos(anchor: &str, pos: [f32; 2], screen_box: Option<[f32; 4]>) -> [f32; 2] {
    if anchor != "screen" {
        return pos;
    }
    let raw = screen_box.filter(|b| b.iter().all(|v| v.is_finite())).unwrap_or(DEFAULT_SCREEN_BOX);
    [raw[0] - raw[2] * 0.5 + pos[0] * raw[2], raw[1] - raw[3] * 0.5 + pos[1] * raw[3]]
}

/// Effekt-Position eines Smart-Home-Knotens (HA, Yeelight, WLED, Nanoleaf); ohne Anker gilt der Raum
pub fn node_effect_pos(anchor: &Option<String>, pos: [f32; 2], screen_box: Option<[f32; 4]>) -> [f32; 2] {
    device_effect_pos(anchor.as_deref().unwrap_or("room"), pos, screen_box)
}

/// Unbekannte Anker-Werte (z. B. aus der UI) verwerfen
pub fn sanitize_anchor(anchor: &mut Option<String>) {
    if !matches!(anchor.as_deref(), Some("pc" | "screen" | "room")) {
        *anchor = None;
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
    pub audio_excluded_groups: Vec<String>,
    /// "audio" | "audio_pulse" | "audio_vu"
    pub audio_mode: String,
    pub audio_gain: f32,
    pub player: String,
    pub stop_delay: f32,
    pub swatches: Vec<String>,
    /// Prozessname(n) eines Spiels, bei dessen Start dieses Profil automatisch aktiv wird
    pub game_exe: String,
    /// Anordnung und Raum-Geräte; beim aktiven Profil gelten die Werte im `ProfileStore`. `None` = noch nie gespeichert
    pub layout: Option<ProfileLayout>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct ProfileLayout {
    pub chassis_scale: Option<f32>,
    pub chassis_pos: Option<[f32; 2]>,
    pub chassis_box: Option<[f32; 4]>,
    pub screen_box: Option<[f32; 4]>,
    /// Smart-Home-, Nanoleaf- und OpenRGB-Geräte, Schlüssel mit Typ-Präfix
    pub nodes: BTreeMap<String, NodeLayout>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct NodeLayout {
    pub enabled: bool,
    pub brightness: u8,
    pub group: String,
    pub sample_pos: [f32; 2],
    pub anchor: Option<String>,
}

struct NodeMut<'a> {
    key: String,
    enabled: &'a mut bool,
    brightness: &'a mut u8,
    group: &'a mut String,
    sample_pos: &'a mut [f32; 2],
    anchor: &'a mut Option<String>,
}

macro_rules! node_mut {
    ($prefix:literal, $id:ident, $n:ident) => {
        NodeMut {
            key: format!("{}:{}", $prefix, $n.$id),
            enabled: &mut $n.enabled,
            brightness: &mut $n.brightness,
            group: &mut $n.group,
            sample_pos: &mut $n.sample_pos,
            anchor: &mut $n.anchor,
        }
    };
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            name: "Standard".into(),
            global: EffectConfig::default(),
            groups: BTreeMap::new(),
            devices: BTreeMap::new(),
            auto_audio: true,
            audio_excluded_groups: Vec::new(),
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
            game_exe: String::new(),
            layout: None,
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
        HardwareCardSpec { id: "ram".into(), hw_id: "ram".into(), label: "RAM (4x Vengeance)".into(), default_leds: 40, led_offset: 0, default_rate: 30.0, default_pos: [0.63, 0.44], canvas_span: [0.14, 0.24] },
        HardwareCardSpec { id: "gpu".into(), hw_id: "gpu".into(), label: "GPU (RX 7800 XT)".into(), default_leds: 5, led_offset: 0, default_rate: 4.0, default_pos: [0.47, 0.76], canvas_span: [0.24, 0.08] },
        HardwareCardSpec { id: "pad".into(), hw_id: "pad".into(), label: "Controller (DualSense)".into(), default_leds: 1, led_offset: 0, default_rate: 30.0, default_pos: [0.16, 0.78], canvas_span: [0.10, 0.10] },
        HardwareCardSpec { id: "macropad".into(), hw_id: "macropad".into(), label: "0xCB 1337 (Makropad)".into(), default_leds: 12, led_offset: 0, default_rate: 25.0, default_pos: [0.80, 0.78], canvas_span: [0.14, 0.12] },
        HardwareCardSpec { id: "mouse".into(), hw_id: "mouse".into(), label: "Maus (Logitech)".into(), default_leds: 1, led_offset: 0, default_rate: 20.0, default_pos: [0.30, 0.82], canvas_span: [0.08, 0.10] },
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

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct PairedPhone {
    pub id: String,
    pub name: String,
    /// SHA-256 (hex) des Geräte-Tokens; das Token selbst wird nicht gespeichert
    pub token_hash: String,
    pub created_unix: u64,
    pub last_seen_unix: u64,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct RemoteSettings {
    pub enabled: bool,
    pub port: u16,
    pub devices: Vec<PairedPhone>,
}

impl Default for RemoteSettings {
    fn default() -> Self {
        Self { enabled: false, port: 27183, devices: Vec::new() }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct UpdateSettings {
    pub auto_check: bool,
    pub interval_days: u32,
    pub last_check_unix: u64,
}

impl Default for UpdateSettings {
    fn default() -> Self {
        Self {
            auto_check: true,
            interval_days: 7,
            last_check_unix: 0,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct ModuleConfig {
    pub smarthome: bool,
    pub h150i_cooling: bool,
    pub nanoleaf: bool,
    pub openrgb_bridge: bool,
    pub wasm_plugins: bool,
    pub forge: bool,
    pub local_api: bool,
    pub chroma_emulator: bool,
    pub gamesense_emulator: bool,
    pub cs2_gsi: bool,
}

impl Default for ModuleConfig {
    fn default() -> Self {
        Self {
            smarthome: true,
            h150i_cooling: true,
            nanoleaf: true,
            openrgb_bridge: true,
            wasm_plugins: false,
            forge: false,
            local_api: false,
            chroma_emulator: false,
            gamesense_emulator: false,
            cs2_gsi: false,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct HaEntityTarget {
    pub entity_id: String,
    pub label: String,
    pub enabled: bool,
    pub brightness: u8,
    pub group: String,
    /// Canvas X/Y-Sampling-Position (0..1), relativ zum Anker-Bereich
    pub sample_pos: [f32; 2],
    /// "pc" | "screen" | "room" (None = Raum)
    pub anchor: Option<String>,
}

impl Default for HaEntityTarget {
    fn default() -> Self {
        Self {
            entity_id: String::new(),
            label: String::new(),
            enabled: true,
            brightness: 255,
            group: String::new(),
            sample_pos: [0.5, 0.5],
            anchor: None,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct YeelightTarget {
    pub ip: String,
    pub name: String,
    pub enabled: bool,
    pub brightness: u8,
    pub group: String,
    pub sample_pos: [f32; 2],
    pub anchor: Option<String>,
}

impl Default for YeelightTarget {
    fn default() -> Self {
        Self {
            ip: String::new(),
            name: "Yeelight".into(),
            enabled: true,
            brightness: 255,
            group: String::new(),
            sample_pos: [0.5, 0.5],
            anchor: None,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct WledTarget {
    pub host: String,
    pub name: String,
    pub led_count: usize,
    pub enabled: bool,
    pub brightness: u8,
    pub group: String,
    pub sample_pos: [f32; 2],
    pub anchor: Option<String>,
}

impl Default for WledTarget {
    fn default() -> Self {
        Self {
            host: String::new(),
            name: "WLED".into(),
            led_count: 60,
            enabled: true,
            brightness: 255,
            group: String::new(),
            sample_pos: [0.5, 0.2],
            anchor: None,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct OpenRgbTarget {
    /// Eindeutiger Schlüssel: Controller-Name plus laufende Nummer bei gleichnamigen Geräten
    pub key: String,
    pub name: String,
    pub led_count: usize,
    pub enabled: bool,
    pub brightness: u8,
    pub group: String,
    pub sample_pos: [f32; 2],
    pub anchor: Option<String>,
}

impl Default for OpenRgbTarget {
    fn default() -> Self {
        Self {
            key: String::new(),
            name: "OpenRGB".into(),
            led_count: 1,
            enabled: true,
            brightness: 255,
            group: String::new(),
            sample_pos: [0.5, 0.5],
            anchor: None,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct SmartHomeSettings {
    pub ha_url: String,
    pub ha_token: String,
    pub ha_entities: Vec<HaEntityTarget>,
    pub yeelights: Vec<YeelightTarget>,
    pub wleds: Vec<WledTarget>,
    pub openrgb_nodes: Vec<OpenRgbTarget>,
    pub sync_interval_ms: u64,
}

impl Default for SmartHomeSettings {
    fn default() -> Self {
        Self {
            ha_url: "http://homeassistant.local:8123".into(),
            ha_token: String::new(),
            ha_entities: Vec::new(),
            yeelights: Vec::new(),
            wleds: Vec::new(),
            openrgb_nodes: Vec::new(),
            sync_interval_ms: 300,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct FanChannelCurve {
    /// "curve" | "fixed"
    pub mode: String,
    pub fixed_duty: u8,
    /// Bis zu 7 Punkte: [Temp °C, Duty %]
    pub points: Vec<[u8; 2]>,
}

impl Default for FanChannelCurve {
    fn default() -> Self {
        Self {
            mode: "curve".into(),
            fixed_duty: 50,
            points: vec![[25, 30], [30, 40], [35, 55], [40, 75], [45, 90], [50, 100], [60, 100]],
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct CoolingSettings {
    pub apply_on_start: bool,
    /// "quiet" | "balanced" | "extreme"
    pub pump_mode: String,
    pub fans: [FanChannelCurve; 3],
}

impl Default for CoolingSettings {
    fn default() -> Self {
        Self {
            apply_on_start: false,
            pump_mode: "balanced".into(),
            fans: [FanChannelCurve::default(), FanChannelCurve::default(), FanChannelCurve::default()],
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct BoardFanConfig {
    pub name: String,
    /// "auto" | "fixed" | "curve"
    pub mode: String,
    pub fixed_duty: u8,
    /// "temp0".."temp5" (Chip-Sensor), "liquid", "cpu" (Last), "gpu" (Last)
    pub source: String,
    /// Punkte [Wert der Quelle, Duty %]
    pub points: Vec<[u8; 2]>,
}

impl Default for BoardFanConfig {
    fn default() -> Self {
        Self {
            name: String::new(),
            mode: "auto".into(),
            fixed_duty: 50,
            source: "temp1".into(),
            points: vec![[30, 30], [40, 45], [50, 65], [60, 85], [70, 100]],
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct BoardFanSettings {
    /// Ohne diesen Schalter schreibt Lumen nie auf den Chip.
    pub enabled: bool,
    pub fans: Vec<BoardFanConfig>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct NanoleafPanel {
    pub panel_id: u16,
    pub x: f32,
    pub y: f32,
    pub shape_type: u16,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct NanoleafDeviceConfig {
    pub id: String,
    pub name: String,
    pub ip: String,
    pub token: String,
    pub enabled: bool,
    pub brightness: u8,
    pub group: String,
    pub sample_pos: [f32; 2],
    pub anchor: Option<String>,
    pub panels: Vec<NanoleafPanel>,
}

impl Default for NanoleafDeviceConfig {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: "Nanoleaf".into(),
            ip: String::new(),
            token: String::new(),
            enabled: true,
            brightness: 200,
            group: String::new(),
            sample_pos: [0.5, 0.25],
            anchor: None,
            panels: Vec::new(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct NanoleafSettings {
    pub devices: Vec<NanoleafDeviceConfig>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct PluginsSettings {
    pub openrgb_host: String,
    pub openrgb_port: u16,
    /// Vom Benutzer bestätigte Plugins: Dateiname → SHA-256 des bestätigten Inhalts.
    pub approved: BTreeMap<String, String>,
}

impl Default for PluginsSettings {
    fn default() -> Self {
        Self {
            openrgb_host: "127.0.0.1".into(),
            openrgb_port: 6742,
            approved: BTreeMap::new(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct WindowBounds {
    pub width: u32,
    pub height: u32,
    pub x: Option<i32>,
    pub y: Option<i32>,
    pub maximized: bool,
}

impl Default for WindowBounds {
    fn default() -> Self {
        Self {
            width: 1180,
            height: 740,
            x: None,
            y: None,
            maximized: false,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct ProfileStore {
    pub active_profile: String,
    /// Profil, das beim Programmstart geladen wird; leer = zuletzt aktives
    pub default_profile: String,
    pub profiles: Vec<Profile>,
    pub device_order: Vec<String>,
    pub device_names: BTreeMap<String, String>,
    pub hidden_devices: BTreeMap<String, String>,
    /// Geräte, die auf dieser Maschine schon einmal verbunden waren; nur diese werden angezeigt
    pub seen_devices: std::collections::BTreeSet<String>,
    pub hardware: HardwareSettings,
    pub automation: AutomationSettings,
    pub updates: UpdateSettings,
    pub modules: ModuleConfig,
    pub remote: RemoteSettings,
    pub smarthome: SmartHomeSettings,
    pub cooling: CoolingSettings,
    pub board_fans: BoardFanSettings,    pub nanoleaf: NanoleafSettings,
    pub plugins: PluginsSettings,
    pub window: WindowBounds,
    pub chassis_scale: Option<f32>,
    pub chassis_pos: Option<[f32; 2]>,
    pub screen_box: Option<[f32; 4]>,
    /// PC-Gehäuse-Rahmen [Mitte x, Mitte y, Breite, Höhe] (normiert); PC-verankerte Geräte liegen relativ dazu und wandern mit
    pub chassis_box: Option<[f32; 4]>,
    /// 0 = Altbestand (Geräte lagen in einer festen Referenzfläche), 1 = Geräte relativ zu ihrem Anker-Bereich
    #[serde(default)]
    pub layout_version: u32,
}

pub fn map_pos_to_screen(pos: [f32; 2], screen_box: Option<[f32; 4]>) -> (f32, f32) {
    let raw = screen_box.unwrap_or([0.50, 0.20, 0.42, 0.24]);
    let [cx, cy, w, h] = if raw.iter().all(|v| v.is_finite()) { raw } else { [0.50, 0.20, 0.42, 0.24] };
    let px = if pos[0].is_finite() { pos[0] } else { 0.5 };
    let py = if pos[1].is_finite() { pos[1] } else { 0.5 };
    let x0 = cx - w * 0.5;
    let y0 = cy - h * 0.5;
    let sx = ((px - x0) / w.max(0.05)).clamp(0.0, 1.0);
    let sy_canvas = ((py - y0) / h.max(0.05)).clamp(0.0, 1.0);
    (sx, (1.0 - sy_canvas).clamp(0.0, 1.0))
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
            fans_leds: default_fans_leds(),
            ram_order: Vec::new(),
            auto_test_new_hardware: true,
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
            default_profile: String::new(),
            profiles: vec![std_profile, gaming, work, stealth],
            device_order: Vec::new(),
            device_names: BTreeMap::new(),
            hidden_devices: BTreeMap::new(),
            seen_devices: Default::default(),
            hardware,
            automation: AutomationSettings::default(),
            updates: UpdateSettings::default(),
            modules: ModuleConfig::default(),
            remote: RemoteSettings::default(),
            smarthome: SmartHomeSettings::default(),
            cooling: CoolingSettings::default(),
            board_fans: BoardFanSettings::default(),
            nanoleaf: NanoleafSettings::default(),
            plugins: PluginsSettings::default(),
            window: WindowBounds::default(),
            chassis_scale: None,
            chassis_pos: None,
            screen_box: None,
            chassis_box: None,
            layout_version: 1,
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

    fn nodes_mut(&mut self) -> Vec<NodeMut<'_>> {
        let sh = &mut self.smarthome;
        let mut out: Vec<NodeMut<'_>> = Vec::new();
        out.extend(sh.ha_entities.iter_mut().map(|n| node_mut!("ha", entity_id, n)));
        out.extend(sh.yeelights.iter_mut().map(|n| node_mut!("yeelight", ip, n)));
        out.extend(sh.wleds.iter_mut().map(|n| node_mut!("wled", host, n)));
        out.extend(sh.openrgb_nodes.iter_mut().map(|n| node_mut!("openrgb", key, n)));
        out.extend(self.nanoleaf.devices.iter_mut().map(|n| node_mut!("nanoleaf", id, n)));
        out
    }

    /// Schreibt die aktuelle Anordnung in das aktive Profil
    pub fn capture_layout(&mut self) {
        let nodes = self
            .nodes_mut()
            .into_iter()
            .map(|n| {
                let layout = NodeLayout {
                    enabled: *n.enabled,
                    brightness: *n.brightness,
                    group: n.group.clone(),
                    sample_pos: *n.sample_pos,
                    anchor: n.anchor.clone(),
                };
                (n.key, layout)
            })
            .collect();
        let layout = ProfileLayout {
            chassis_scale: self.chassis_scale,
            chassis_pos: self.chassis_pos,
            chassis_box: self.chassis_box,
            screen_box: self.screen_box,
            nodes,
        };
        self.active_mut().layout = Some(layout);
    }

    /// Aktiviert ein Profil samt Anordnung, ohne die bisherige zu sichern. Profile ohne eigene
    /// Anordnung übernehmen die bisherige.
    pub fn activate_profile(&mut self, name: &str) {
        let previous = self.active().devices.clone();
        self.active_profile = name.to_string();
        let Some(layout) = self.active().layout.clone() else {
            let devices = &mut self.active_mut().devices;
            for (id, old) in previous {
                match devices.get_mut(&id) {
                    Some(dev) if dev.canvas_pos.is_none() => {
                        dev.canvas_pos = old.canvas_pos;
                        dev.anchor = old.anchor;
                    }
                    Some(_) => {}
                    None => {
                        let dev = DeviceConfig { enabled: old.enabled, canvas_pos: old.canvas_pos, anchor: old.anchor, ..Default::default() };
                        devices.insert(id, dev);
                    }
                }
            }
            return;
        };
        self.chassis_scale = layout.chassis_scale;
        self.chassis_pos = layout.chassis_pos;
        self.chassis_box = layout.chassis_box;
        self.screen_box = layout.screen_box;
        for n in self.nodes_mut() {
            if let Some(saved) = layout.nodes.get(&n.key) {
                *n.enabled = saved.enabled;
                *n.brightness = saved.brightness;
                n.group.clone_from(&saved.group);
                *n.sample_pos = saved.sample_pos;
                n.anchor.clone_from(&saved.anchor);
            }
        }
    }

    pub fn switch_profile(&mut self, name: &str) {
        if self.active_profile != name {
            self.capture_layout();
            self.activate_profile(name);
        }
    }

    /// Wechselt beim Programmstart auf das Standardprofil, sofern eines gewählt ist
    pub fn apply_default_profile(&mut self) {
        if self.profiles.iter().any(|p| p.name == self.default_profile) {
            let name = self.default_profile.clone();
            self.switch_profile(&name);
        }
    }
}

pub fn profiles_path() -> PathBuf {
    config::config_path().with_file_name("rgb_profiles.json")
}

/// Alle Zugangs-Token im Store; sie liegen nur in der Datei verschlüsselt vor.
fn secrets_mut(store: &mut ProfileStore) -> impl Iterator<Item = &mut String> {
    std::iter::once(&mut store.smarthome.ha_token).chain(store.nanoleaf.devices.iter_mut().map(|d| &mut d.token))
}

/// Die Datei, so wie sie auf der Platte liegt.
fn parse_store(path: &Path) -> anyhow::Result<ProfileStore> {
    let text = std::fs::read_to_string(path)?;
    // Manche Editoren stellen ein BOM voran
    let store: ProfileStore = serde_json::from_str(text.trim_start_matches('\u{feff}'))?;
    anyhow::ensure!(!store.profiles.is_empty(), "keine Profile enthalten");
    Ok(store)
}

fn read_store(path: &Path) -> anyhow::Result<ProfileStore> {
    let mut store = parse_store(path)?;
    for token in secrets_mut(&mut store) {
        // Nicht entschlüsselbare Werte bleiben erhalten, damit Speichern sie nicht löscht
        if let Some(plain) = secrets::unprotect(token) {
            *token = plain;
        }
    }
    Ok(store)
}

fn has_plaintext_secret(path: &Path) -> bool {
    cfg!(windows)
        && parse_store(path).is_ok_and(|mut s| secrets_mut(&mut s).any(|t| !t.is_empty() && !secrets::is_protected(t)))
}

/// Schreibt die Profildatei und behält den vorherigen Stand als `.json.bak`.
fn write_store(path: &Path, store: &ProfileStore) -> anyhow::Result<()> {
    let tmp = path.with_extension("json.tmp");
    let mut file = std::fs::File::create(&tmp)?;
    let mut sealed = store.clone();
    for token in secrets_mut(&mut sealed) {
        *token = secrets::protect(token)?;
    }
    file.write_all(serde_json::to_string_pretty(&sealed)?.as_bytes())?;
    file.sync_all()?;
    drop(file);
    // Eine unlesbare Datei darf die letzte gute Sicherung nicht verdrängen
    if read_store(path).is_ok() {
        std::fs::rename(path, path.with_extension("json.bak"))?;
    }
    std::fs::rename(&tmp, path)?;
    Ok(())
}

/// Liest die Profildatei. Ist sie unbrauchbar, wird sie aufgehoben und die Sicherung verwendet; der
/// zweite Wert ist dann ein Hinweis für den Benutzer.
fn read_or_recover(path: &Path) -> (ProfileStore, Option<String>) {
    let error = match read_store(path) {
        Ok(store) => return (store, None),
        Err(e) => e,
    };
    let bak = path.with_extension("json.bak");
    let damaged = path.exists();
    if !damaged && !bak.exists() {
        return (ProfileStore::default(), None);
    }
    let mut notice = if damaged {
        let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let kept = path.with_extension(format!("json.defekt-{secs}"));
        let _ = std::fs::rename(path, &kept).or_else(|_| std::fs::copy(path, &kept).map(|_| ()));
        let name = kept.file_name().unwrap_or_default().to_string_lossy().into_owned();
        format!("Die Profildatei war nicht lesbar ({error}). Sie wurde als {name} aufgehoben. ")
    } else {
        "Die Profildatei fehlte. ".to_string()
    };
    let store = match read_store(&bak) {
        Ok(store) => {
            notice += "Die letzte Sicherung wurde wiederhergestellt.";
            store
        }
        Err(_) => {
            notice += "Es gibt keine brauchbare Sicherung, Lumen startet mit Standardwerten.";
            ProfileStore::default()
        }
    };
    (store, Some(notice))
}

/// Liefert die Profile und, falls sie wiederhergestellt werden mussten, einen Hinweis dazu.
pub fn load_store() -> (ProfileStore, Option<String>) {
    let path = profiles_path();
    let (mut store, mut notice) = read_or_recover(&path);
    let mut save = notice.is_some() || !path.exists();
    if store.layout_version < 1 {
        migrate_device_anchors(&mut store, &load_card_specs());
        save = true;
    }
    let plaintext = has_plaintext_secret(&path) || has_plaintext_secret(&path.with_extension("json.bak"));
    if save || plaintext {
        let _ = save_store(&store);
    }
    // Zweimal speichern, damit auch die Sicherung keinen Klartext mehr enthält
    if plaintext {
        let _ = save_store(&store);
    }
    if secrets_mut(&mut store).any(|t| secrets::is_protected(t)) {
        let hint = "Ein gespeichertes Zugangs-Token (Home Assistant oder Nanoleaf) lässt sich auf diesem Windows-Konto nicht entschlüsseln. Bitte neu eingeben bzw. neu koppeln.";
        let notice = notice.get_or_insert_with(String::new);
        if !notice.is_empty() {
            notice.push(' ');
        }
        notice.push_str(hint);
    }
    store.apply_default_profile();
    (store, notice)
}

/// Früher lagen Geräte in einer festen Fläche (x 8–92 %, y 6–90 %), unabhängig vom Gehäuse-Rahmen.
/// Jetzt sind sie relativ zum Gehäuse verankert. Bei angepasstem Rahmen werden die Positionen
/// umgerechnet, damit nichts springt: Geräte innerhalb des Rahmens bleiben am PC verankert, die übrigen werden frei im Raum.
fn migrate_device_anchors(store: &mut ProfileStore, specs: &[HardwareCardSpec]) {
    store.layout_version = 1;
    let Some([cx, cy, cw, ch]) = store.chassis_box.filter(|b| b.iter().all(|v| v.is_finite()) && b[2] > 0.0 && b[3] > 0.0) else {
        return;
    };
    const FRAME: [f32; 4] = [0.08, 0.06, 0.84, 0.84];
    let (left, top) = (cx - cw * 0.5, cy - ch * 0.5);
    let is_frame = (left - FRAME[0]).abs() < 1e-3 && (top - FRAME[1]).abs() < 1e-3 && (cw - FRAME[2]).abs() < 1e-3 && (ch - FRAME[3]).abs() < 1e-3;
    if is_frame {
        return;
    }
    for prof in &mut store.profiles {
        let mut ids: Vec<(String, String, [f32; 2])> = specs.iter().map(|s| (s.id.clone(), s.hw_id.clone(), s.default_pos)).collect();
        for (id, cfg) in &prof.devices {
            if let Some(pos) = cfg.canvas_pos.filter(|_| !ids.iter().any(|(i, _, _)| i == id)) {
                ids.push((id.clone(), String::new(), pos));
            }
        }
        for (id, hw_id, default_pos) in ids {
            if is_external_device(&id, &hw_id) {
                continue;
            }
            let cfg = prof.devices.entry(id).or_default();
            let pos = cfg.canvas_pos.unwrap_or(default_pos);
            let abs = [FRAME[0] + FRAME[2] * pos[0], FRAME[1] + FRAME[3] * pos[1]];
            let rel = [(abs[0] - left) / cw, (abs[1] - top) / ch];
            if (0.0..=1.0).contains(&rel[0]) && (0.0..=1.0).contains(&rel[1]) {
                cfg.canvas_pos = Some(rel);
            } else {
                cfg.canvas_pos = Some(abs);
                cfg.anchor = Some("room".into());
            }
        }
    }
}

pub fn save_store(store: &ProfileStore) -> anyhow::Result<()> {
    // Mehrere Threads speichern; ohne Sperre teilen sie sich dieselbe temporäre Datei
    static SAVING: Mutex<()> = Mutex::new(());
    let _saving = SAVING.lock().unwrap_or_else(|e| e.into_inner());
    write_store(&profiles_path(), store)?;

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
    fn damaged_profile_file_is_kept_and_backup_restored() {
        let dir = std::env::temp_dir().join(format!("lumen-store-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("rgb_profiles.json");
        assert!(read_or_recover(&path).1.is_none());

        let mut store = ProfileStore { active_profile: "Gaming".into(), ..Default::default() };
        write_store(&path, &store).unwrap();
        store.active_profile = "Standard".into();
        write_store(&path, &store).unwrap();

        std::fs::write(&path, "{ kaputt").unwrap();
        // Speichern über eine defekte Datei lässt die Sicherung in Ruhe
        let backup = std::fs::read(path.with_extension("json.bak")).unwrap();
        let (restored, notice) = read_or_recover(&path);
        assert_eq!(restored.active_profile, "Gaming");
        assert!(notice.is_some());
        assert_eq!(std::fs::read(path.with_extension("json.bak")).unwrap(), backup);
        let kept = std::fs::read_dir(&dir).unwrap().flatten().find(|f| f.file_name().to_string_lossy().contains(".defekt-"));
        assert_eq!(std::fs::read_to_string(kept.unwrap().path()).unwrap(), "{ kaputt");

        // Token stehen nie im Klartext in der Datei
        let mut secret = restored.clone();
        secret.smarthome.ha_token = "klartext-token".into();
        write_store(&path, &secret).unwrap();
        assert!(!cfg!(windows) || !std::fs::read_to_string(&path).unwrap().contains("klartext-token"));
        assert!(!has_plaintext_secret(&path));
        assert_eq!(read_store(&path).unwrap().smarthome.ha_token, "klartext-token");

        write_store(&path, &restored).unwrap();
        let with_bom = format!("\u{feff}{}", std::fs::read_to_string(&path).unwrap());
        std::fs::write(&path, with_bom).unwrap();
        assert!(read_store(&path).is_ok());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn profile_switch_keeps_layout_per_profile() {
        let mut store = ProfileStore::default();
        store.smarthome.wleds.push(WledTarget { host: "strip".into(), ..Default::default() });
        store.screen_box = Some([0.5, 0.2, 0.4, 0.2]);
        store.active_mut().devices.entry("ram".into()).or_default().canvas_pos = Some([0.3, 0.3]);

        // Profil ohne eigene Anordnung übernimmt die bisherige
        store.switch_profile("Gaming");
        assert_eq!(store.active().devices["ram"].canvas_pos, Some([0.3, 0.3]));
        store.screen_box = None;
        store.active_mut().devices.get_mut("ram").unwrap().enabled = false;
        store.smarthome.wleds[0].enabled = false;
        store.smarthome.wleds[0].sample_pos = [0.9, 0.9];

        store.switch_profile("Standard");
        assert_eq!(store.screen_box, Some([0.5, 0.2, 0.4, 0.2]));
        assert!(store.smarthome.wleds[0].enabled);
        assert!(store.active().devices["ram"].enabled);
        assert_eq!(store.smarthome.wleds[0].sample_pos, [0.5, 0.2]);

        store.switch_profile("Gaming");
        assert_eq!(store.screen_box, None);
        assert!(!store.smarthome.wleds[0].enabled);
        assert!(!store.active().devices["ram"].enabled);
        assert_eq!(store.smarthome.wleds[0].sample_pos, [0.9, 0.9]);

        // Programmstart lädt das Standardprofil samt Anordnung
        store.default_profile = "Standard".into();
        store.apply_default_profile();
        assert_eq!(store.active_profile, "Standard");
        assert!(store.smarthome.wleds[0].enabled);
    }

    #[test]
    fn legacy_layout_migrates_to_chassis_relative_anchors() {
        let specs = default_card_specs();
        let mut store = ProfileStore::default();
        store.layout_version = 0;
        // Gehäuse links oben: Mitte (0.3, 0.3), 0.4 x 0.4 -> Fläche x 0.1..0.5, y 0.1..0.5
        store.chassis_box = Some([0.3, 0.3, 0.4, 0.4]);
        let prof = store.active_mut();
        prof.devices.entry("ram".into()).or_default().canvas_pos = Some([0.2, 0.2]); // abs (0.248, 0.228) -> innen
        prof.devices.entry("gpu".into()).or_default().canvas_pos = Some([0.9, 0.9]); // abs (0.836, 0.816) -> außen
        prof.devices.entry("pad".into()).or_default().canvas_pos = Some([0.16, 0.78]);

        migrate_device_anchors(&mut store, &specs);

        assert_eq!(store.layout_version, 1);
        let p = store.active();
        let ram = &p.devices["ram"];
        assert_eq!(ram.anchor, None);
        let rel = ram.canvas_pos.unwrap();
        assert!((rel[0] - 0.37).abs() < 1e-3 && (rel[1] - 0.32).abs() < 1e-3, "{rel:?}");
        let gpu = &p.devices["gpu"];
        assert_eq!(gpu.anchor.as_deref(), Some("room"));
        assert!((gpu.canvas_pos.unwrap()[0] - 0.836).abs() < 1e-3);
        assert_eq!(p.devices["pad"].canvas_pos, Some([0.16, 0.78]));
    }

    #[test]
    fn default_chassis_keeps_positions_untouched() {
        let mut store = ProfileStore::default();
        store.layout_version = 0;
        store.chassis_box = Some([0.5, 0.48, 0.84, 0.84]);
        store.active_mut().devices.entry("ram".into()).or_default().canvas_pos = Some([-0.05, 0.5]);
        migrate_device_anchors(&mut store, &default_card_specs());
        let ram = &store.active().devices["ram"];
        assert_eq!(ram.canvas_pos, Some([-0.05, 0.5]));
        assert_eq!(ram.anchor, None);
    }

    #[test]
    fn effect_pos_converts_only_monitor_anchored_devices() {
        let sb = Some([0.5, 0.2, 0.4, 0.2]);
        assert_eq!(device_effect_pos("pc", [0.3, 0.4], sb), [0.3, 0.4]);
        assert_eq!(device_effect_pos("room", [0.3, 0.4], sb), [0.3, 0.4]);
        let p = device_effect_pos("screen", [0.5, 0.5], sb);
        assert!((p[0] - 0.5).abs() < 1e-6 && (p[1] - 0.2).abs() < 1e-6);
        let corner = device_effect_pos("screen", [0.0, 0.0], sb);
        assert!((corner[0] - 0.3).abs() < 1e-6 && (corner[1] - 0.1).abs() < 1e-6);
    }

    #[test]
    fn smarthome_nodes_default_to_room_and_follow_monitor() {
        let legacy: HaEntityTarget = serde_json::from_str(r#"{"entity_id":"light.x","sample_pos":[0.2,0.3]}"#).unwrap();
        assert_eq!(legacy.anchor, None);
        let sb = Some([0.5, 0.2, 0.4, 0.2]);
        assert_eq!(node_effect_pos(&legacy.anchor, legacy.sample_pos, sb), [0.2, 0.3]);
        let on_screen = Some("screen".to_string());
        let p = node_effect_pos(&on_screen, [0.5, 0.5], sb);
        assert!((p[0] - 0.5).abs() < 1e-6 && (p[1] - 0.2).abs() < 1e-6);

        let mut bogus = Some("desk".to_string());
        sanitize_anchor(&mut bogus);
        assert_eq!(bogus, None);
        let mut pc = Some("pc".to_string());
        sanitize_anchor(&mut pc);
        assert_eq!(pc.as_deref(), Some("pc"));
    }

    #[test]
    fn anchor_defaults_follow_device_type() {
        let cfg = DeviceConfig::default();
        assert_eq!(device_anchor(&cfg, "ram", "ram"), "pc");
        assert_eq!(device_anchor(&cfg, "pad", "pad"), "room");
        let pinned = DeviceConfig { anchor: Some("screen".into()), ..Default::default() };
        assert_eq!(device_anchor(&pinned, "ram", "ram"), "screen");
    }

    #[test]
    fn legacy_profile_store_deserializes_with_hardware_defaults() {
        let legacy_json = r#"{"active_profile":"Standard","profiles":[{"name":"Standard"}]}"#;
        let store: ProfileStore = serde_json::from_str(legacy_json).unwrap();
        assert_eq!(store.layout_version, 0);
        assert!(store.hardware.apply_on_exit);
        assert_eq!(store.hardware.fans_leds, 48);
        assert!(store.hardware.auto_test_new_hardware);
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
