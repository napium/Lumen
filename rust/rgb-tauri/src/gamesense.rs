//! Emulation der SteelSeries-GameSense-Schnittstelle (offizielles SDK, HTTP/JSON).
//! Spiele lesen den Port aus `coreProps.json`, registrieren Events samt Farb-Handlern und senden
//! Werte. Lumen berechnet daraus die Farbe und legt sie auf alle Geräte (ohne Zonen/Einzeltasten).
//! Der zuletzt geänderte leuchtende Event gewinnt; ohne Events oder Heartbeat verfällt die Farbe.

use crate::engine::Engine;
use crate::logger;
use crate::minihttp::{Request, Response, Service};
use rgb_core::Rgb;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::Duration;

const SOURCE: &str = "gamesense";
const PORT: u16 = 51248;
static WROTE_PROPS: AtomicBool = AtomicBool::new(false);

pub static SERVICE: Service = Service {
    name: "SteelSeries-GameSense-Emulator",
    port: PORT,
    enabled: |m| m.gamesense_emulator,
    on_bound: write_core_props,
    on_unbound: |eng| {
        cleanup();
        *state() = State::default();
        eng.set_external(SOURCE, None);
    },
    handler: handle,
};

#[derive(Clone, Debug, PartialEq)]
enum Color {
    Static(Rgb),
    Gradient(Rgb, Rgb),
    Ranges(Vec<(f64, f64, Color)>),
}

#[derive(Clone, Debug)]
struct Handler {
    color: Color,
    /// Bei `mode: context-color` kommt die Farbe aus `frame[<key>]`
    context_key: Option<String>,
}

#[derive(Default)]
struct State {
    seq: u64,
    games: HashMap<String, HashMap<String, Vec<Handler>>>,
    /// (Spiel, Event) -> (Farbe, Reihenfolge)
    outputs: HashMap<(String, String), (Rgb, u64)>,
}

fn state() -> MutexGuard<'static, State> {
    static STATE: OnceLock<Mutex<State>> = OnceLock::new();
    STATE.get_or_init(Mutex::default).lock().unwrap_or_else(|e| e.into_inner())
}

fn core_props_path() -> Option<PathBuf> {
    let base = std::env::var_os("PROGRAMDATA")?;
    Some(PathBuf::from(base).join("SteelSeries").join("SteelSeries Engine 3").join("coreProps.json"))
}

fn write_core_props() {
    let Some(path) = core_props_path() else { return };
    let ours = format!("127.0.0.1:{PORT}");
    if let Ok(existing) = std::fs::read_to_string(&path) {
        let addr = serde_json::from_str::<Value>(&existing)
            .ok()
            .and_then(|v| v.get("address")?.as_str().map(str::to_owned));
        if let Some(addr) = addr.filter(|a| *a != ours) {
            let alive = addr
                .parse::<SocketAddr>()
                .is_ok_and(|a| TcpStream::connect_timeout(&a, Duration::from_millis(300)).is_ok());
            if alive {
                logger::warn("GameSense-Emulator: SteelSeries Engine läuft bereits, coreProps.json bleibt unverändert");
                return;
            }
        }
    }
    let write = path
        .parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|_| std::fs::write(&path, json!({"address": ours}).to_string()));
    match write {
        Ok(()) => WROTE_PROPS.store(true, Ordering::Relaxed),
        Err(e) => logger::warn(&format!("GameSense-Emulator: coreProps.json konnte nicht geschrieben werden: {e}")),
    }
}

/// Entfernt die von Lumen angelegte `coreProps.json` wieder.
pub fn cleanup() {
    if WROTE_PROPS.swap(false, Ordering::Relaxed) {
        if let Some(path) = core_props_path() {
            let _ = std::fs::remove_file(path);
        }
    }
}

fn rgb_from(v: &Value) -> Option<Rgb> {
    let ch = |k: &str| v.get(k)?.as_f64().map(|x| x.clamp(0.0, 255.0) as u8);
    Some((ch("red")?, ch("green")?, ch("blue")?))
}

fn parse_color(v: &Value) -> Option<Color> {
    if let Some(items) = v.as_array() {
        let ranges: Vec<_> = items
            .iter()
            .filter_map(|i| Some((i.get("low")?.as_f64()?, i.get("high")?.as_f64()?, parse_color(i.get("color")?)?)))
            .collect();
        return (!ranges.is_empty()).then_some(Color::Ranges(ranges));
    }
    if let Some(g) = v.get("gradient") {
        return Some(Color::Gradient(rgb_from(g.get("zero")?)?, rgb_from(g.get("hundred")?)?));
    }
    rgb_from(v).map(Color::Static)
}

fn lerp(a: Rgb, b: Rgb, t: f64) -> Rgb {
    let m = |x: u8, y: u8| (x as f64 + (y as f64 - x as f64) * t).round() as u8;
    (m(a.0, b.0), m(a.1, b.1), m(a.2, b.2))
}

fn evaluate(color: &Color, value: f64) -> Rgb {
    match color {
        Color::Static(c) => {
            if value <= 0.0 {
                (0, 0, 0)
            } else {
                *c
            }
        }
        Color::Gradient(a, b) => lerp(*a, *b, value.clamp(0.0, 100.0) / 100.0),
        Color::Ranges(ranges) => ranges
            .iter()
            .find(|(lo, hi, _)| value >= *lo && value <= *hi)
            .map_or((0, 0, 0), |(_, _, c)| evaluate(c, value)),
    }
}

fn parse_handlers(bind: &Value) -> Vec<Handler> {
    bind.get("handlers")
        .and_then(Value::as_array)
        .map(|hs| {
            hs.iter()
                .filter_map(|h| {
                    let color = h.get("color").and_then(parse_color).or_else(|| {
                        (h.get("mode").and_then(Value::as_str) == Some("context-color")).then_some(Color::Static((0, 0, 0)))
                    })?;
                    let context_key = (h.get("mode").and_then(Value::as_str) == Some("context-color"))
                        .then(|| h.get("context-frame-key").and_then(Value::as_str).map(str::to_owned))
                        .flatten();
                    Some(Handler { color, context_key })
                })
                .collect()
        })
        .unwrap_or_default()
}

fn event_data(v: &Value) -> Value {
    match v {
        Value::String(s) => serde_json::from_str(s).unwrap_or(Value::Null),
        other => other.clone(),
    }
}

fn handler_color(h: &Handler, value: f64, frame: Option<&Value>) -> Rgb {
    match (&h.context_key, frame) {
        (Some(key), Some(f)) => f.get(key).and_then(rgb_from).unwrap_or((0, 0, 0)),
        (Some(_), None) => (0, 0, 0),
        (None, _) => evaluate(&h.color, value),
    }
}

fn publish(eng: &Engine, st: &State) {
    let newest = st.outputs.values().filter(|(c, _)| *c != (0, 0, 0)).max_by_key(|(_, s)| *s);
    eng.set_external(SOURCE, newest.map(|(c, _)| *c));
}

fn process_event(st: &mut State, game: &str, event: &str, data: &Value) {
    let data = event_data(data);
    let value = data
        .get("value")
        .and_then(|v| v.as_f64().or_else(|| v.as_str()?.parse().ok()))
        .unwrap_or(0.0);
    let frame = data.get("frame");
    let Some(handlers) = st.games.get(game).and_then(|g| g.get(event)) else {
        return;
    };
    let color = handlers
        .iter()
        .map(|h| handler_color(h, value, frame))
        .find(|c| *c != (0, 0, 0))
        .unwrap_or((0, 0, 0));
    st.seq += 1;
    let seq = st.seq;
    let key = (game.to_owned(), event.to_owned());
    if color == (0, 0, 0) {
        st.outputs.remove(&key);
    } else {
        st.outputs.insert(key, (color, seq));
    }
}

fn handle(req: &Request, eng: &Engine) -> Response {
    let ok = ("200 OK", json!({}));
    if req.method != "POST" {
        return ok;
    }
    let game = req.body.get("game").and_then(Value::as_str).unwrap_or("");
    let event = req.body.get("event").and_then(Value::as_str).unwrap_or("");
    let mut st = state();
    match req.path.as_str() {
        "/game_metadata" | "/register_game" => {
            logger::info(&format!("GameSense: Spiel {game} registriert"));
            eng.external_heartbeat(SOURCE);
        }
        "/bind_game_event" => {
            if !game.is_empty() && !event.is_empty() {
                let handlers = parse_handlers(&req.body);
                st.games.entry(game.to_owned()).or_default().insert(event.to_owned(), handlers);
            }
        }
        "/remove_game_event" => {
            if let Some(g) = st.games.get_mut(game) {
                g.remove(event);
            }
            st.outputs.remove(&(game.to_owned(), event.to_owned()));
            publish(eng, &st);
        }
        "/remove_game" => {
            st.games.remove(game);
            st.outputs.retain(|(g, _), _| g != game);
            publish(eng, &st);
            logger::info(&format!("GameSense: Spiel {game} beendet"));
        }
        "/game_event" => {
            let data = req.body.get("data").cloned().unwrap_or(Value::Null);
            process_event(&mut st, game, event, &data);
            publish(eng, &st);
            eng.external_heartbeat(SOURCE);
        }
        "/multiple_game_events" => {
            for e in req.body.get("events").and_then(Value::as_array).into_iter().flatten() {
                let name = e.get("event").and_then(Value::as_str).unwrap_or("");
                process_event(&mut st, game, name, e.get("data").unwrap_or(&Value::Null));
            }
            publish(eng, &st);
            eng.external_heartbeat(SOURCE);
        }
        "/game_heartbeat" => eng.external_heartbeat(SOURCE),
        _ => {}
    }
    ok
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bind(handler: Value) -> Value {
        json!({"game": "G", "event": "E", "handlers": [handler]})
    }

    #[test]
    fn static_color_is_black_for_zero() {
        let h = parse_handlers(&bind(json!({"device-type": "rgb-zoned", "zone": "one", "mode": "color",
            "color": {"red": 255, "green": 0, "blue": 0}})));
        assert_eq!(evaluate(&h[0].color, 1.0), (255, 0, 0));
        assert_eq!(evaluate(&h[0].color, 0.0), (0, 0, 0));
    }

    #[test]
    fn gradient_interpolates_between_endpoints() {
        let c = parse_color(&json!({"gradient": {
            "zero": {"red": 255, "green": 0, "blue": 0},
            "hundred": {"red": 0, "green": 255, "blue": 0}}}))
        .unwrap();
        assert_eq!(evaluate(&c, 50.0), (128, 128, 0));
    }

    #[test]
    fn ranges_pick_matching_entry() {
        let c = parse_color(&json!([
            {"low": 0, "high": 10, "color": {"red": 255, "green": 0, "blue": 0}},
            {"low": 11, "high": 100, "color": {"red": 0, "green": 0, "blue": 255}}
        ]))
        .unwrap();
        assert_eq!(evaluate(&c, 5.0), (255, 0, 0));
        assert_eq!(evaluate(&c, 50.0), (0, 0, 255));
    }

    #[test]
    fn latest_lit_event_wins_and_zero_clears_it() {
        let mut st = State::default();
        let h = parse_handlers(&bind(json!({"color": {"red": 0, "green": 255, "blue": 0}})));
        st.games.entry("G".into()).or_default().insert("E".into(), h);
        process_event(&mut st, "G", "E", &json!({"value": 1}));
        assert_eq!(st.outputs.values().next().map(|o| o.0), Some((0, 255, 0)));
        process_event(&mut st, "G", "E", &json!("{\"value\": 0}"));
        assert!(st.outputs.is_empty());
    }
}
