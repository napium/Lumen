//! Companion-Server: liefert die Smartphone-PWA (`remote-ui/`) aus und bietet eine
//! Token-geschützte JSON-API im lokalen Netzwerk. Gekoppelt wird per QR-Code.

use crate::engine::Engine;
use crate::logger;
use crate::state::{PairedPhone, ProfileStore};
use rgb_core::parse_color;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::net::{IpAddr, TcpListener, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicUsize, Ordering};
use rgb_core::sync::Mutex;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager};

const MAX_HEADER: usize = 16 * 1024;
const MAX_BODY: usize = 16 * 1024;
const MAX_CONNECTIONS: usize = 16;
const PAIRING_TTL: Duration = Duration::from_secs(300);
const MAX_PAIRING_FAILURES: u8 = 5;

/// Effekt-IDs, die die App setzen darf (entspricht der Effektliste der Desktop-UI)
const EFFECTS: &[&str] = &[
    "system", "static", "gradient", "breathe", "rainbow", "comet", "fire", "aurora", "tetris", "tetris_fans", "ambilight", "reactive", "temp", "cpu",
    "gpu", "ram", "audio", "audio_pulse", "audio_vu", "off",
];

const INDEX_HTML: &str = include_str!("../remote-ui/index.html");
const APP_JS: &str = include_str!("../remote-ui/app.js");
const STYLE_CSS: &str = include_str!("../remote-ui/style.css");
const MANIFEST: &str = include_str!("../remote-ui/manifest.webmanifest");
const ICON_PNG: &[u8] = include_bytes!("../ui/logo.png");

struct Pairing {
    code: String,
    expires: Instant,
    failures: u8,
}

static PAIRING: Mutex<Option<Pairing>> = Mutex::new(None);

struct Request {
    method: String,
    path: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Request {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }

    fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap_or(Value::Null)
    }
}

fn now_unix() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn random_bytes<const N: usize>() -> [u8; N] {
    let mut buf = [0u8; N];
    getrandom::fill(&mut buf).expect("Zufallsquelle nicht verfügbar");
    buf
}

fn hash_token(token: &str) -> String {
    Sha256::digest(token.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

fn new_pairing_code() -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    random_bytes::<10>().iter().map(|b| ALPHABET[(*b as usize) % ALPHABET.len()] as char).collect()
}

fn is_local_peer(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => v4.is_loopback() || v4.is_private() || v4.is_link_local(),
        IpAddr::V6(v6) => v6.is_loopback() || (v6.segments()[0] & 0xfe00) == 0xfc00 || (v6.segments()[0] & 0xffc0) == 0xfe80,
    }
}

/// Ermittelt die LAN-Adresse über eine UDP-"Verbindung" (es werden keine Pakete gesendet)
fn local_ip() -> Option<IpAddr> {
    let sock = UdpSocket::bind("0.0.0.0:0").ok()?;
    sock.connect("192.0.2.1:9").ok()?;
    sock.local_addr().ok().map(|a| a.ip())
}

const SECURITY_HEADERS: &str = "X-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\nX-Frame-Options: DENY\r\nContent-Security-Policy: default-src 'self'; img-src 'self' data:; object-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'\r\n";

fn send(stream: &mut TcpStream, status: &str, content_type: &str, cache: &str, body: &[u8]) {
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nCache-Control: {cache}\r\n{SECURITY_HEADERS}Content-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(body);
}

fn send_json(stream: &mut TcpStream, status: &str, body: &Value) {
    send(stream, status, "application/json; charset=utf-8", "no-store", body.to_string().as_bytes());
}

fn send_error(stream: &mut TcpStream, status: &str, msg: &str) {
    send_json(stream, status, &json!({ "error": msg }));
}

fn read_request(stream: &mut TcpStream) -> Option<Request> {
    let mut data: Vec<u8> = Vec::with_capacity(2048);
    let mut chunk = [0u8; 2048];
    let head_end = loop {
        if let Some(pos) = data.windows(4).position(|w| w == b"\r\n\r\n") {
            break pos;
        }
        if data.len() > MAX_HEADER {
            return None;
        }
        let n = stream.read(&mut chunk).ok()?;
        if n == 0 {
            return None;
        }
        data.extend_from_slice(&chunk[..n]);
    };
    let head = String::from_utf8_lossy(&data[..head_end]).into_owned();
    let mut lines = head.lines();
    let mut first = lines.next()?.split_whitespace();
    let method = first.next()?.to_ascii_uppercase();
    let target = first.next()?;
    let path = target.split('?').next().unwrap_or("/").to_string();
    let headers: Vec<(String, String)> = lines.filter_map(|l| l.split_once(':').map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))).collect();

    let content_len = headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("content-length"))
        .and_then(|(_, v)| v.parse::<usize>().ok())
        .unwrap_or(0);
    if content_len > MAX_BODY {
        return None;
    }
    let mut body = data[head_end + 4..].to_vec();
    while body.len() < content_len {
        let n = stream.read(&mut chunk).ok()?;
        if n == 0 {
            return None;
        }
        body.extend_from_slice(&chunk[..n]);
    }
    body.truncate(content_len);
    Some(Request { method, path, headers, body })
}

/// Liefert die ID des gekoppelten Geräts zum Bearer-Token und merkt sich den Zeitpunkt
fn authenticate(eng: &Engine, req: &Request) -> Option<String> {
    let token = req.header("authorization")?.strip_prefix("Bearer ")?.trim();
    if token.is_empty() {
        return None;
    }
    let hash = hash_token(token);
    let mut st = eng.store.write().unwrap();
    let dev = st.remote.devices.iter_mut().find(|d| d.token_hash == hash)?;
    dev.last_seen_unix = now_unix();
    Some(dev.id.clone())
}

fn state_json(eng: &Engine) -> Value {
    let tel = eng.telemetry();
    let st = eng.store.read().unwrap();
    let g = &st.active().global;
    let mut devices: Vec<Value> = Vec::new();
    if st.modules.smarthome {
        for e in &st.smarthome.ha_entities {
            let name = if e.label.trim().is_empty() { &e.entity_id } else { &e.label };
            devices.push(json!({ "kind": "ha", "id": e.entity_id, "name": name, "enabled": e.enabled }));
        }
        for y in &st.smarthome.yeelights {
            devices.push(json!({ "kind": "yeelight", "id": y.ip, "name": y.name, "enabled": y.enabled }));
        }
        for w in &st.smarthome.wleds {
            devices.push(json!({ "kind": "wled", "id": w.host, "name": w.name, "enabled": w.enabled }));
        }
    }
    if st.modules.nanoleaf {
        for n in &st.nanoleaf.devices {
            devices.push(json!({ "kind": "nanoleaf", "id": n.id, "name": n.name, "enabled": n.enabled }));
        }
    }
    json!({
        "active_profile": st.active_profile,
        "profiles": st.profiles.iter().map(|p| p.name.clone()).collect::<Vec<_>>(),
        "global": { "effect": g.effect, "color": g.color, "brightness": g.brightness, "speed": g.speed },
        "effects": EFFECTS,
        "devices": devices,
        "telemetry": {
            "fps": tel.fps,
            "connected_count": tel.connected_count,
            "total_count": tel.total_count,
            // Die Engine liefert Anteile (0..1); die GPU-Last wird nur unter Windows und Linux erfasst
            "cpu": tel.cpu * 100.0,
            "gpu": if cfg!(any(windows, target_os = "linux")) { json!(tel.gpu * 100.0) } else { Value::Null },
            "ram": tel.ram * 100.0,
            "liquid_temp_c": tel.liquid,
            "stealth_active": eng.stealth_active.load(Ordering::Relaxed),
        },
    })
}

fn changed(eng: &Engine, app: &AppHandle, sync_tray: bool) {
    let _ = eng.persist();
    let _ = app.emit("store-updated", ());
    if sync_tray {
        let state = app.state::<crate::AppHandleState>();
        crate::sync_tray_menu(app, &state);
    }
}

fn handle_pair(stream: &mut TcpStream, eng: &Engine, req: &Request) {
    let body = req.json();
    let code = body.get("code").and_then(Value::as_str).unwrap_or("").trim().to_ascii_uppercase();
    let name: String = body.get("name").and_then(Value::as_str).unwrap_or("Smartphone").trim().chars().take(40).collect();

    {
        let mut slot = PAIRING.lock().unwrap();
        let valid = match slot.as_mut() {
            Some(p) if p.expires > Instant::now() && p.failures < MAX_PAIRING_FAILURES => {
                if !code.is_empty() && p.code == code {
                    true
                } else {
                    p.failures += 1;
                    false
                }
            }
            _ => false,
        };
        if !valid {
            drop(slot);
            send_error(stream, "403 Forbidden", "Kopplungscode ungültig oder abgelaufen");
            return;
        }
        *slot = None;
    }

    let token = random_bytes::<32>().iter().map(|b| format!("{b:02x}")).collect::<String>();
    let id = random_bytes::<6>().iter().map(|b| format!("{b:02x}")).collect::<String>();
    {
        let mut st = eng.store.write().unwrap();
        st.remote.devices.push(PairedPhone {
            id,
            name: if name.is_empty() { "Smartphone".into() } else { name },
            token_hash: hash_token(&token),
            created_unix: now_unix(),
            last_seen_unix: now_unix(),
        });
    }
    let _ = eng.persist();
    send_json(stream, "200 OK", &json!({ "token": token }));
}

fn handle_api(stream: &mut TcpStream, eng: &Engine, app: &AppHandle, req: &Request) {
    if req.method == "POST" && req.path == "/api/pair" {
        handle_pair(stream, eng, req);
        return;
    }
    if authenticate(eng, req).is_none() {
        send_error(stream, "401 Unauthorized", "Nicht gekoppelt");
        return;
    }
    let body = req.json();
    match (req.method.as_str(), req.path.as_str()) {
        ("GET", "/api/state") => send_json(stream, "200 OK", &state_json(eng)),
        ("POST", "/api/profile") => {
            let Some(name) = body.get("name").and_then(Value::as_str) else {
                return send_error(stream, "400 Bad Request", "name fehlt");
            };
            let ok = {
                let mut st = eng.store.write().unwrap();
                let exists = st.profiles.iter().any(|p| p.name == name);
                if exists {
                    st.switch_profile(name);
                }
                exists
            };
            if !ok {
                return send_error(stream, "404 Not Found", "Profil nicht gefunden");
            }
            changed(eng, app, true);
            send_json(stream, "200 OK", &state_json(eng));
        }
        ("POST", "/api/effect") => {
            let color = match body.get("color").and_then(Value::as_str) {
                Some(c) => match parse_color(c) {
                    Ok(rgb) => Some(format!("{:02X}{:02X}{:02X}", rgb.0, rgb.1, rgb.2)),
                    Err(_) => return send_error(stream, "400 Bad Request", "Ungültige Farbe"),
                },
                None => None,
            };
            let effect = match body.get("effect").and_then(Value::as_str) {
                Some(e) if EFFECTS.contains(&e) => Some(e.to_string()),
                Some(_) => return send_error(stream, "400 Bad Request", "Unbekannter Effekt"),
                None => None,
            };
            {
                let mut st = eng.store.write().unwrap();
                let g = &mut st.active_mut().global;
                if let Some(e) = effect {
                    g.effect = e;
                }
                if let Some(c) = color {
                    g.color = c;
                }
                if let Some(b) = body.get("brightness").and_then(Value::as_u64) {
                    g.brightness = b.min(255) as u8;
                }
                if let Some(s) = body.get("speed").and_then(Value::as_f64).filter(|s| s.is_finite()) {
                    g.speed = s.clamp(0.05, 1.5) as f32;
                }
            }
            changed(eng, app, false);
            send_json(stream, "200 OK", &state_json(eng));
        }
        ("POST", "/api/device") => {
            let kind = body.get("kind").and_then(Value::as_str).unwrap_or("");
            let id = body.get("id").and_then(Value::as_str).unwrap_or("");
            let Some(enabled) = body.get("enabled").and_then(Value::as_bool) else {
                return send_error(stream, "400 Bad Request", "enabled fehlt");
            };
            let found = {
                let mut st = eng.store.write().unwrap();
                let smart = st.modules.smarthome;
                let leaf = st.modules.nanoleaf;
                let flag: Option<&mut bool> = match kind {
                    "ha" if smart => st.smarthome.ha_entities.iter_mut().find(|e| e.entity_id == id).map(|e| &mut e.enabled),
                    "yeelight" if smart => st.smarthome.yeelights.iter_mut().find(|y| y.ip == id).map(|y| &mut y.enabled),
                    "wled" if smart => st.smarthome.wleds.iter_mut().find(|w| w.host == id).map(|w| &mut w.enabled),
                    "nanoleaf" if leaf => st.nanoleaf.devices.iter_mut().find(|n| n.id == id).map(|n| &mut n.enabled),
                    _ => None,
                };
                match flag {
                    Some(f) => {
                        *f = enabled;
                        true
                    }
                    None => false,
                }
            };
            if !found {
                return send_error(stream, "404 Not Found", "Gerät nicht gefunden");
            }
            changed(eng, app, false);
            send_json(stream, "200 OK", &state_json(eng));
        }
        _ => send_error(stream, "404 Not Found", "Unbekannter Endpunkt"),
    }
}

fn handle_client(mut stream: TcpStream, eng: &Engine, app: &AppHandle) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(3)));
    let Some(req) = read_request(&mut stream) else {
        return;
    };
    if req.path.starts_with("/api/") {
        handle_api(&mut stream, eng, app, &req);
        return;
    }
    if req.method != "GET" {
        return send_error(&mut stream, "405 Method Not Allowed", "Nur GET erlaubt");
    }
    match req.path.as_str() {
        "/" | "/index.html" => send(&mut stream, "200 OK", "text/html; charset=utf-8", "no-cache", INDEX_HTML.as_bytes()),
        "/app.js" => send(&mut stream, "200 OK", "text/javascript; charset=utf-8", "no-cache", APP_JS.as_bytes()),
        "/style.css" => send(&mut stream, "200 OK", "text/css; charset=utf-8", "no-cache", STYLE_CSS.as_bytes()),
        "/manifest.webmanifest" => send(&mut stream, "200 OK", "application/manifest+json", "no-cache", MANIFEST.as_bytes()),
        "/icon.png" | "/apple-touch-icon.png" => send(&mut stream, "200 OK", "image/png", "max-age=86400", ICON_PNG),
        _ => send_error(&mut stream, "404 Not Found", "Nicht gefunden"),
    }
}

struct ConnGuard(Arc<AtomicUsize>);

impl Drop for ConnGuard {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

pub fn start_server(eng: Arc<Engine>, app: AppHandle) {
    std::thread::Builder::new()
        .name("rgb-remote".into())
        .spawn(move || {
            let active = Arc::new(AtomicUsize::new(0));
            let mut listener: Option<(TcpListener, u16)> = None;
            let mut failed_port: Option<u16> = None;

            while !eng.stop.load(Ordering::Relaxed) {
                let (enabled, port) = {
                    let st = eng.store.read().unwrap();
                    (st.remote.enabled, st.remote.port)
                };
                let want = enabled && port != 0;
                if !want {
                    listener = None;
                    failed_port = None;
                } else if listener.as_ref().is_none_or(|(_, p)| *p != port) && failed_port != Some(port) {
                    listener = None;
                    match TcpListener::bind(("0.0.0.0", port)).and_then(|l| l.set_nonblocking(true).map(|_| l)) {
                        Ok(l) => {
                            logger::info(&format!("Companion-Server aktiv auf Port {port}"));
                            listener = Some((l, port));
                            failed_port = None;
                        }
                        Err(e) => {
                            logger::warn(&format!("Companion-Server konnte Port {port} nicht binden: {e}"));
                            failed_port = Some(port);
                        }
                    }
                }

                let Some((l, _)) = listener.as_ref() else {
                    std::thread::sleep(Duration::from_millis(500));
                    continue;
                };
                match l.accept() {
                    Ok((stream, peer)) => {
                        let _ = stream.set_nonblocking(false);
                        if !is_local_peer(peer.ip()) || active.load(Ordering::Relaxed) >= MAX_CONNECTIONS {
                            continue;
                        }
                        active.fetch_add(1, Ordering::Relaxed);
                        let guard = ConnGuard(active.clone());
                        let (eng, app) = (eng.clone(), app.clone());
                        let spawned = std::thread::Builder::new().name("rgb-remote-conn".into()).spawn(move || {
                            let _guard = guard;
                            handle_client(stream, &eng, &app);
                        });
                        if spawned.is_err() {
                            logger::warn("Companion-Server: Verbindungs-Thread konnte nicht gestartet werden");
                        }
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(40)),
                    Err(_) => std::thread::sleep(Duration::from_millis(200)),
                }
            }
        })
        .ok();
}

// SECTION Tauri-Commands

#[derive(serde::Serialize)]
pub struct RemoteInfo {
    ip: Option<String>,
    port: u16,
    enabled: bool,
}

#[derive(serde::Serialize)]
pub struct PairingInfo {
    url: String,
    code: String,
    svg: String,
    expires_secs: u64,
}

fn base_url(ip: &str, port: u16) -> String {
    if ip.contains(':') {
        format!("http://[{ip}]:{port}")
    } else {
        format!("http://{ip}:{port}")
    }
}

#[tauri::command]
pub(crate) fn get_remote_info(state: tauri::State<'_, crate::AppHandleState>) -> RemoteInfo {
    let st = state.engine.store.read().unwrap();
    RemoteInfo { ip: local_ip().map(|i| i.to_string()), port: st.remote.port, enabled: st.remote.enabled }
}

#[tauri::command]
pub(crate) fn set_remote_settings(state: tauri::State<'_, crate::AppHandleState>, enabled: bool, port: u16) -> Result<ProfileStore, String> {
    if port < 1024 {
        return Err("Port muss zwischen 1024 und 65535 liegen".into());
    }
    {
        let mut st = state.engine.store.write().unwrap();
        st.remote.enabled = enabled;
        st.remote.port = port;
    }
    if !enabled {
        *PAIRING.lock().unwrap() = None;
    }
    state.engine.persist().map_err(|e| e.to_string())?;
    Ok(state.engine.store.read().unwrap().clone())
}

#[tauri::command]
pub(crate) fn start_remote_pairing(state: tauri::State<'_, crate::AppHandleState>) -> Result<PairingInfo, String> {
    let port = {
        let st = state.engine.store.read().unwrap();
        if !st.remote.enabled {
            return Err("Companion-Zugriff ist deaktiviert".into());
        }
        st.remote.port
    };
    let ip = local_ip().ok_or("Keine lokale Netzwerkadresse gefunden")?.to_string();
    let code = new_pairing_code();
    *PAIRING.lock().unwrap() = Some(Pairing { code: code.clone(), expires: Instant::now() + PAIRING_TTL, failures: 0 });
    let url = format!("{}/#pair={code}", base_url(&ip, port));
    let svg = qrcode::QrCode::new(url.as_bytes())
        .map_err(|e| e.to_string())?
        .render::<qrcode::render::svg::Color>()
        .min_dimensions(220, 220)
        .quiet_zone(true)
        .dark_color(qrcode::render::svg::Color("#000000"))
        .light_color(qrcode::render::svg::Color("#ffffff"))
        .build();
    Ok(PairingInfo { url, code, svg, expires_secs: PAIRING_TTL.as_secs() })
}

#[tauri::command]
pub(crate) fn revoke_remote_device(state: tauri::State<'_, crate::AppHandleState>, id: String) -> Result<ProfileStore, String> {
    {
        let mut st = state.engine.store.write().unwrap();
        st.remote.devices.retain(|d| d.id != id);
    }
    state.engine.persist().map_err(|e| e.to_string())?;
    Ok(state.engine.store.read().unwrap().clone())
}

// !SECTION Tauri-Commands

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_private_peers_are_accepted() {
        assert!(is_local_peer("192.168.1.20".parse().unwrap()));
        assert!(is_local_peer("10.0.0.5".parse().unwrap()));
        assert!(is_local_peer("127.0.0.1".parse().unwrap()));
        assert!(is_local_peer("fe80::1".parse().unwrap()));
        assert!(!is_local_peer("8.8.8.8".parse().unwrap()));
        assert!(!is_local_peer("2001:db8::1".parse().unwrap()));
    }

    #[test]
    fn pairing_code_uses_unambiguous_alphabet() {
        let code = new_pairing_code();
        assert_eq!(code.len(), 10);
        assert!(code.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()));
        assert!(!code.contains(['0', 'O', '1', 'I']));
    }

    #[test]
    fn token_hash_is_stable_hex() {
        assert_eq!(hash_token("abc").len(), 64);
        assert_eq!(hash_token("abc"), hash_token("abc"));
        assert_ne!(hash_token("abc"), hash_token("abd"));
    }
}
