//! Emulation der Razer-Chroma-REST-API (offizielle SDK-Schnittstelle, lokal auf 127.0.0.1:54235).
//! Programme mit Chroma-Unterstützung steuern damit Lumen, ohne dass Razer Synapse installiert ist.
//! Die Effekte aller Chroma-Geräte werden zu einer Farbe zusammengefasst, die Lumen auf alle
//! Geräte legt (solange die Sitzung per Heartbeat am Leben gehalten wird).

use crate::engine::Engine;
use crate::logger;
use crate::minihttp::{Request, Response, Service};
use rgb_core::Rgb;
use serde_json::{json, Value};
use rgb_core::sync::Mutex;
use std::collections::{BTreeMap, HashMap};
use std::sync::{MutexGuard, OnceLock};
use std::time::{Duration, Instant};

const SOURCE: &str = "chroma";
/// Die SDK-Programme melden sich sekündlich; ohne Lebenszeichen gilt eine Sitzung als verlassen.
const SESSION_TIMEOUT: Duration = Duration::from_secs(15);
const MAX_SESSIONS: usize = 16;
const MAX_EFFECTS: usize = 256;
const PORT: u16 = 54235;
const DEVICES: [&str; 6] = ["keyboard", "mouse", "mousepad", "headset", "keypad", "chromalink"];

pub static SERVICE: Service = Service {
    name: "Razer-Chroma-Emulator",
    port: PORT,
    enabled: |m| m.chroma_emulator,
    on_bound: || {},
    on_unbound: |eng| {
        *state() = State::default();
        eng.set_external(SOURCE, None);
    },
    handler: handle,
};

#[derive(Default)]
struct State {
    next_id: u32,
    sessions: BTreeMap<u32, Session>,
    /// Vorab angelegte Effekte (POST /effect): ID -> (Gerätetyp, Farbe)
    effects: HashMap<String, (String, Option<Rgb>)>,
    next_effect: u32,
}

struct Session {
    seen: Instant,
    /// Gerätetyp -> Farbe
    devices: HashMap<String, Rgb>,
}

impl State {
    fn prune(&mut self, now: Instant) {
        self.sessions.retain(|_, s| now.duration_since(s.seen) < SESSION_TIMEOUT);
    }

    fn open(&mut self, now: Instant) -> u32 {
        self.prune(now);
        // Die älteste Sitzung weicht (kleinste Nummer)
        while self.sessions.len() >= MAX_SESSIONS {
            self.sessions.pop_first();
        }
        self.next_id += 1;
        self.sessions.insert(self.next_id, Session { seen: now, devices: HashMap::new() });
        self.next_id
    }

    /// Lebenszeichen einer Sitzung; `false`, wenn es sie nicht (mehr) gibt.
    fn touch(&mut self, id: u32, now: Instant) -> bool {
        self.prune(now);
        self.sessions.get_mut(&id).map(|s| s.seen = now).is_some()
    }
}

fn state() -> MutexGuard<'static, State> {
    static STATE: OnceLock<Mutex<State>> = OnceLock::new();
    STATE.get_or_init(Mutex::default).lock().unwrap()
}

/// Chroma-Farben sind BGR (0x00BBGGRR).
fn bgr_to_rgb(v: u64) -> Rgb {
    ((v & 0xFF) as u8, ((v >> 8) & 0xFF) as u8, ((v >> 16) & 0xFF) as u8)
}

fn average(colors: &[Rgb]) -> Option<Rgb> {
    let lit: Vec<&Rgb> = colors.iter().filter(|c| **c != (0, 0, 0)).collect();
    if lit.is_empty() {
        return None;
    }
    let n = lit.len() as u32;
    let mean = |f: fn(&Rgb) -> u8| (lit.iter().map(|c| f(c) as u32).sum::<u32>() / n) as u8;
    Some((mean(|c| c.0), mean(|c| c.1), mean(|c| c.2)))
}

fn collect_colors(v: &Value, out: &mut Vec<Rgb>) {
    match v {
        Value::Number(n) => {
            if let Some(x) = n.as_u64() {
                out.push(bgr_to_rgb(x & 0x00FF_FFFF));
            }
        }
        Value::Array(a) => a.iter().for_each(|x| collect_colors(x, out)),
        _ => {}
    }
}

/// Wandelt einen Chroma-Effekt in eine repräsentative Farbe um (`None` = aus bzw. nicht darstellbar).
fn effect_color(body: &Value) -> Option<Rgb> {
    let effect = body.get("effect")?.as_str()?;
    let param = body.get("param");
    let mut cols = Vec::new();
    match effect {
        "CHROMA_NONE" => {}
        "CHROMA_CUSTOM" => {
            if let Some(p) = param {
                collect_colors(p, &mut cols);
            }
        }
        "CHROMA_CUSTOM_KEY" | "CHROMA_CUSTOM2" => {
            if let Some(c) = param.and_then(|p| p.get("color")) {
                collect_colors(c, &mut cols);
            }
        }
        _ => {
            // STATIC, BREATHING, REACTIVE, STARLIGHT … : erste angegebene Farbe verwenden
            if let Some(p) = param {
                for key in ["color", "color1"] {
                    if let Some(c) = p.get(key) {
                        collect_colors(c, &mut cols);
                        break;
                    }
                }
                if cols.is_empty() {
                    collect_colors(p, &mut cols);
                }
            }
        }
    }
    average(&cols)
}

fn publish(eng: &Engine, st: &State) {
    let per_device: Vec<Rgb> = st.sessions.values().flat_map(|s| s.devices.values().copied()).collect();
    eng.set_external(SOURCE, average(&per_device));
}

fn handle(req: &Request, eng: &Engine) -> Response {
    let ok = ("200 OK", json!({"result": 0}));
    let mut st = state();

    if req.path == "/razer/chromasdk" {
        return match req.method.as_str() {
            "POST" => {
                let id = st.open(Instant::now());
                logger::info(&format!("Chroma-Sitzung {id} gestartet"));
                (
                    "200 OK",
                    json!({"sessionid": id, "uri": format!("http://localhost:{PORT}/sid={id}")}),
                )
            }
            _ => ("200 OK", json!({"version": "3.0.0", "core": "Lumen"})),
        };
    }

    let Some(rest) = req.path.strip_prefix("/sid=") else {
        return ("404 Not Found", json!({"result": 1168}));
    };
    let (sid, sub) = rest.split_once('/').unwrap_or((rest, ""));
    let now = Instant::now();
    let Some(sid) = sid.parse::<u32>().ok().filter(|s| st.touch(*s, now)) else {
        return ("404 Not Found", json!({"result": 1168}));
    };

    match (req.method.as_str(), sub) {
        ("DELETE", "") => {
            st.sessions.remove(&sid);
            publish(eng, &st);
            logger::info(&format!("Chroma-Sitzung {sid} beendet"));
            ok
        }
        ("PUT", "heartbeat") | ("GET", "heartbeat") => {
            eng.external_heartbeat(SOURCE);
            static START: OnceLock<Instant> = OnceLock::new();
            let tick = START.get_or_init(Instant::now).elapsed().as_millis() as u64;
            ("200 OK", json!({"tick": tick}))
        }
        ("PUT", dev) if DEVICES.contains(&dev) => {
            let color = effect_color(&req.body);
            let Some(devices) = st.sessions.get_mut(&sid).map(|s| &mut s.devices) else { return ok };
            match color {
                Some(c) => devices.insert(dev.to_string(), c),
                None => devices.remove(dev),
            };
            publish(eng, &st);
            ok
        }
        ("POST", dev) if DEVICES.contains(&dev) => {
            if st.effects.len() >= MAX_EFFECTS {
                st.effects.clear();
            }
            st.next_effect += 1;
            let id = format!("lumen-fx-{}", st.next_effect);
            st.effects.insert(id.clone(), (dev.to_string(), effect_color(&req.body)));
            ("200 OK", json!({"result": 0, "id": id}))
        }
        ("PUT", "effect") => {
            let id = req.body.get("id").and_then(Value::as_str).unwrap_or("");
            if let Some((dev, color)) = st.effects.get(id).cloned() {
                let Some(devices) = st.sessions.get_mut(&sid).map(|s| &mut s.devices) else { return ok };
                match color {
                    Some(c) => devices.insert(dev, c),
                    None => devices.remove(&dev),
                };
                publish(eng, &st);
            }
            ok
        }
        ("DELETE", "effect") => {
            if let Some(id) = req.body.get("id").and_then(Value::as_str) {
                st.effects.remove(id);
            }
            ok
        }
        // Weitere SDK-Aufrufe (z. B. chromabroadcast, Batch-Effekte) werden angenommen und ignoriert.
        _ => ok,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn abandoned_sessions_expire_and_are_limited() {
        let t0 = Instant::now();
        let mut st = State::default();
        let old = st.open(t0);
        let alive = st.open(t0);
        assert!(st.touch(alive, t0 + Duration::from_secs(10)));
        assert!(!st.touch(old, t0 + Duration::from_secs(20)));
        assert!(st.touch(alive, t0 + Duration::from_secs(20)));
        for _ in 0..40 {
            st.open(t0 + Duration::from_secs(21));
        }
        assert_eq!(st.sessions.len(), MAX_SESSIONS);
    }

    #[test]
    fn static_effect_converts_bgr_to_rgb() {
        let body = json!({"effect": "CHROMA_STATIC", "param": {"color": 0x00FF8000u64}});
        assert_eq!(effect_color(&body), Some((0x00, 0x80, 0xFF)));
    }

    #[test]
    fn custom_effect_averages_lit_cells_only() {
        let body = json!({"effect": "CHROMA_CUSTOM", "param": [[0, 255, 0], [0, 255, 0]]});
        assert_eq!(effect_color(&body), Some((255, 0, 0)));
    }

    #[test]
    fn custom_key_ignores_key_flag_and_none_is_off() {
        let body = json!({"effect": "CHROMA_CUSTOM_KEY", "param": {"color": [[0x0100FF00u64]], "key": [[0]]}});
        assert_eq!(effect_color(&body), Some((0, 255, 0)));
        assert_eq!(effect_color(&json!({"effect": "CHROMA_NONE"})), None);
    }
}
