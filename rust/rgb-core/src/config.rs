//! Einstellungen aus rgb_config.json (gleiches Format wie beim Python-Daemon; wird live neu gelesen).

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Config {
    /// off | static | rainbow | breathe | comet | fire | aurora | cpu | gpu | ram | temp | system
    pub idle_effect: String,
    /// RRGGBB (für static/breathe/comet), leer = Standard
    pub idle_color: String,
    pub idle_speed: f32,
    pub brightness: u8,
    pub auto_audio: bool,
    /// Prozessname, z. B. Spotify.exe
    pub player: String,
    /// Sekunden Stille, bis zurück zum Ruhe-Effekt
    pub stop_delay: f32,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            idle_effect: "system".into(),
            idle_color: String::new(),
            idle_speed: 0.3,
            brightness: 200,
            auto_audio: true,
            player: "Spotify.exe".into(),
            stop_delay: 8.0,
        }
    }
}

/// Beschreibbares Nutzerverzeichnis für macOS/Linux (App-Bundles, DMG und AppImage sind schreibgeschützt).
#[cfg(not(windows))]
fn user_data_dir() -> Option<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME")?);
    let dir = user_data_root(&home).join("Lumen");
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

#[cfg(not(windows))]
fn user_data_root(home: &std::path::Path) -> PathBuf {
    if cfg!(target_os = "macos") {
        home.join("Library").join("Application Support")
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".config"))
    }
}

/// Mögliche Ordner einer älteren Installation (Programm hieß früher SpectraSync).
fn legacy_dirs() -> Vec<PathBuf> {
    #[cfg(windows)]
    {
        let mut v = Vec::new();
        if let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
            v.push(local.join("SpectraSync"));
            v.push(local.join("Programs").join("SpectraSync"));
        }
        if let Some(pf) = std::env::var_os("ProgramFiles").map(PathBuf::from) {
            v.push(pf.join("SpectraSync"));
        }
        v
    }
    #[cfg(not(windows))]
    {
        std::env::var_os("HOME")
            .map(|h| vec![user_data_root(&PathBuf::from(h)).join("SpectraSync")])
            .unwrap_or_default()
    }
}

fn copy_dir(from: &std::path::Path, to: &std::path::Path) {
    if std::fs::create_dir_all(to).is_err() {
        return;
    }
    let Ok(rd) = std::fs::read_dir(from) else { return };
    for e in rd.flatten() {
        let (src, dst) = (e.path(), to.join(e.file_name()));
        if src.is_dir() {
            copy_dir(&src, &dst);
        } else {
            let _ = std::fs::copy(&src, &dst);
        }
    }
}

/// Übernimmt Einstellungen, Profile und Plugins einer älteren SpectraSync-Installation,
/// solange am neuen Ort noch keine Konfiguration existiert. Gibt den Quellordner zurück.
pub fn migrate_legacy_data() -> Option<PathBuf> {
    let cfg = config_path();
    if cfg.is_file() {
        return None;
    }
    let target = cfg
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map(|p| p.to_path_buf())
        .or_else(|| std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.to_path_buf())))?;
    let old = legacy_dirs()
        .into_iter()
        .find(|d| *d != target && d.join("rgb_config.json").is_file())?;
    std::fs::create_dir_all(&target).ok()?;
    for name in ["rgb_config.json", "rgb_profiles.json", "hardware.json"] {
        let src = old.join(name);
        if src.is_file() {
            let _ = std::fs::copy(&src, target.join(name));
        }
    }
    let plugins = old.join("plugins");
    if plugins.is_dir() {
        copy_dir(&plugins, &target.join("plugins"));
    }
    Some(old)
}

/// Sucht rgb_config.json neben der Binary und in den Elternordnern; sonst Nutzerverzeichnis (macOS/Linux) bzw. Arbeitsverzeichnis (Windows).
pub fn config_path() -> PathBuf {
    if let Ok(p) = std::env::var("RGB_CONFIG") {
        return p.into();
    }
    let start = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf()));
    let mut dir = start;
    while let Some(d) = dir {
        let c = d.join("rgb_config.json");
        if c.exists() {
            return c;
        }
        dir = d.parent().map(|p| p.to_path_buf());
    }
    #[cfg(not(windows))]
    if let Some(d) = user_data_dir() {
        return d.join("rgb_config.json");
    }
    PathBuf::from("rgb_config.json")
}

pub fn load() -> Config {
    let path = config_path();
    match std::fs::read_to_string(&path) {
        Ok(s) => serde_json::from_str(&s).unwrap_or_default(),
        Err(_) => {
            let cfg = Config::default();
            let _ = save(&cfg);
            cfg
        }
    }
}

pub fn save(cfg: &Config) -> anyhow::Result<()> {
    let path = config_path();
    let s = serde_json::to_string_pretty(cfg)?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, s)?;
    std::fs::rename(&tmp, &path)?;
    Ok(())
}
