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

/// Liegt Lumen unter `C:\Program Files`, ist der Ordner der `.exe` schreibgeschützt; Einstellungen und
/// Log gehören dann nach `%APPDATA%\Lumen`. Sonst (portabel, Entwicklung) `None`.
#[cfg(windows)]
pub fn installed_data_dir() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let mut program_files = ["ProgramW6432", "ProgramFiles", "ProgramFiles(x86)"].iter().filter_map(std::env::var_os);
    if !program_files.any(|root| is_within(&exe, std::path::Path::new(&root))) {
        return None;
    }
    Some(PathBuf::from(std::env::var_os("APPDATA")?).join("Lumen"))
}

#[cfg(windows)]
fn is_within(path: &std::path::Path, root: &std::path::Path) -> bool {
    let lower = |p: &std::path::Path| p.to_string_lossy().to_lowercase();
    lower(path).starts_with(&format!("{}\\", lower(root).trim_end_matches('\\')))
}

/// Sucht rgb_config.json neben der Binary und in den Elternordnern; sonst Nutzerverzeichnis (macOS/Linux) bzw. Arbeitsverzeichnis (Windows).
/// Eine Installation unter `C:\Program Files` nutzt immer `%APPDATA%\Lumen`.
pub fn config_path() -> PathBuf {
    if let Ok(p) = std::env::var("RGB_CONFIG") {
        return p.into();
    }
    #[cfg(windows)]
    if let Some(d) = installed_data_dir() {
        let _ = std::fs::create_dir_all(&d);
        return d.join("rgb_config.json");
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

#[cfg(all(test, windows))]
mod tests {
    use super::is_within;
    use std::path::Path;

    #[test]
    fn only_paths_below_the_folder_count() {
        let root = Path::new(r"C:\Program Files");
        assert!(is_within(Path::new(r"c:\program files\Lumen\Lumen.exe"), root));
        assert!(!is_within(Path::new(r"C:\Program Files (x86)\Lumen\Lumen.exe"), root));
        assert!(!is_within(Path::new(r"C:\Users\x\Program Files\Lumen.exe"), root));
    }
}
