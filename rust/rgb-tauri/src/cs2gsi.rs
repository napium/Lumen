//! Counter-Strike 2 Game State Integration (offizielle Valve-Schnittstelle).
//! CS2 sendet Spielzustand per HTTP-POST an einen lokalen Empfänger. Lumen schreibt dafür eine `.cfg`
//! in den CS2-Ordner (wird beim Deaktivieren/Beenden wieder entfernt) und färbt alle Geräte nach
//! Team (CT blau, T orange) und Bombenstatus (gelegt: rot blinkend, entschärft: grün, explodiert: rot).

use crate::engine::Engine;
use crate::logger;
use crate::minihttp::{Request, Response, Service};
use rgb_core::Rgb;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, OnceLock};

const SOURCE: &str = "cs2gsi";
const PORT: u16 = 27184;
const CFG_NAME: &str = "gamestate_integration_lumen.cfg";
const CT: Rgb = (0, 110, 255);
const T: Rgb = (255, 140, 0);
const RED: Rgb = (255, 0, 0);
const GREEN: Rgb = (0, 255, 0);

pub static SERVICE: Service = Service {
    name: "CS2-Game-State-Integration",
    port: PORT,
    enabled: |m| m.cs2_gsi,
    on_bound: write_cfgs,
    on_unbound: |eng| {
        cleanup();
        eng.set_external_blink(SOURCE, false);
        eng.set_external(SOURCE, None);
    },
    handler: handle,
};

fn written() -> MutexGuard<'static, Vec<PathBuf>> {
    static W: OnceLock<Mutex<Vec<PathBuf>>> = OnceLock::new();
    W.get_or_init(Mutex::default).lock().unwrap_or_else(|e| e.into_inner())
}

fn cfg_content() -> String {
    format!(
        "\"Lumen Gamestate Integration\"\n{{\n \"uri\" \"http://127.0.0.1:{PORT}\"\n \"timeout\" \"5.0\"\n \"buffer\" \"0.1\"\n \"throttle\" \"0.1\"\n \"heartbeat\" \"10.0\"\n \"data\"\n {{\n  \"provider\" \"1\"\n  \"map\" \"1\"\n  \"round\" \"1\"\n  \"player_id\" \"1\"\n }}\n}}\n"
    )
}

#[cfg(windows)]
fn steam_root() -> Option<PathBuf> {
    use std::os::windows::process::CommandExt;
    let out = std::process::Command::new("reg")
        .args(["query", r"HKCU\Software\Valve\Steam", "/v", "SteamPath"])
        .creation_flags(0x0800_0000)
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let value = text.lines().find(|l| l.contains("SteamPath"))?.split("REG_SZ").nth(1)?.trim().to_owned();
    (!value.is_empty()).then(|| PathBuf::from(value))
}

#[cfg(not(windows))]
fn steam_root() -> Option<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME")?);
    [
        home.join(".local/share/Steam"),
        home.join(".steam/steam"),
        home.join("Library/Application Support/Steam"),
    ]
    .into_iter()
    .find(|p| p.join("steamapps").is_dir())
}

/// Pfade aller Steam-Bibliotheken aus `libraryfolders.vdf`
fn library_paths(root: &std::path::Path) -> Vec<PathBuf> {
    let mut libs = vec![root.to_path_buf()];
    if let Ok(vdf) = std::fs::read_to_string(root.join("steamapps").join("libraryfolders.vdf")) {
        for line in vdf.lines() {
            let parts: Vec<&str> = line.split('"').collect();
            if parts.len() >= 4 && parts[1] == "path" {
                libs.push(PathBuf::from(parts[3].replace("\\\\", "\\")));
            }
        }
    }
    libs
}

fn cs2_cfg_dirs() -> Vec<PathBuf> {
    let Some(root) = steam_root() else { return Vec::new() };
    library_paths(&root)
        .into_iter()
        .map(|l| l.join("steamapps").join("common").join("Counter-Strike Global Offensive").join("game").join("csgo").join("cfg"))
        .filter(|p| p.is_dir())
        .collect()
}

fn write_cfgs() {
    let dirs = cs2_cfg_dirs();
    if dirs.is_empty() {
        logger::warn("CS2-GSI: Counter-Strike 2 wurde in keiner Steam-Bibliothek gefunden, keine .cfg geschrieben");
        return;
    }
    for dir in dirs {
        let path = dir.join(CFG_NAME);
        match std::fs::write(&path, cfg_content()) {
            Ok(()) => {
                logger::info(&format!("CS2-GSI: {} geschrieben (CS2 neu starten, falls es läuft)", path.display()));
                written().push(path);
            }
            Err(e) => logger::warn(&format!("CS2-GSI: {} konnte nicht geschrieben werden: {e}", path.display())),
        }
    }
}

/// Entfernt die von Lumen angelegten `.cfg`-Dateien wieder.
pub fn cleanup() {
    for path in written().drain(..) {
        let _ = std::fs::remove_file(path);
    }
}

/// Farbe und Blinken für einen GSI-Zustand; `None` = keine Überlagerung (Menü, Zuschauer)
fn decide(payload: &Value) -> Option<(Rgb, bool)> {
    match payload.pointer("/round/bomb").and_then(Value::as_str) {
        Some("planted") => return Some((RED, true)),
        Some("exploded") => return Some((RED, false)),
        Some("defused") => return Some((GREEN, false)),
        _ => {}
    }
    let own = payload.pointer("/provider/steamid").and_then(Value::as_str)?;
    if payload.pointer("/player/steamid").and_then(Value::as_str)? != own {
        return None;
    }
    match payload.pointer("/player/team").and_then(Value::as_str)? {
        "CT" => Some((CT, false)),
        "T" => Some((T, false)),
        _ => None,
    }
}

fn handle(req: &Request, eng: &Engine) -> Response {
    if req.method == "POST" {
        match decide(&req.body) {
            Some((color, blink)) => {
                eng.set_external_blink(SOURCE, blink);
                eng.set_external(SOURCE, Some(color));
            }
            None => {
                eng.set_external_blink(SOURCE, false);
                eng.set_external(SOURCE, None);
            }
        }
    }
    ("200 OK", json!({}))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn payload(team: &str, player_id: &str, bomb: Option<&str>) -> Value {
        let mut v = json!({
            "provider": {"steamid": "1"},
            "player": {"steamid": player_id, "team": team}
        });
        if let Some(b) = bomb {
            v["round"] = json!({"bomb": b});
        }
        v
    }

    #[test]
    fn team_colors() {
        assert_eq!(decide(&payload("CT", "1", None)), Some((CT, false)));
        assert_eq!(decide(&payload("T", "1", None)), Some((T, false)));
    }

    #[test]
    fn spectated_player_is_ignored() {
        assert_eq!(decide(&payload("CT", "2", None)), None);
    }

    #[test]
    fn bomb_states_override_team() {
        assert_eq!(decide(&payload("CT", "1", Some("planted"))), Some((RED, true)));
        assert_eq!(decide(&payload("T", "1", Some("defused"))), Some((GREEN, false)));
    }

    #[test]
    fn menu_payload_has_no_overlay() {
        assert_eq!(decide(&json!({"provider": {"steamid": "1"}})), None);
    }
}
