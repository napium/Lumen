use crate::engine::Engine;
use crate::logger;
use rgb_core::parse_color;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Emitter};

fn query_param(query: &str, key: &str) -> Option<String> {
    for pair in query.split('&') {
        let mut kv = pair.splitn(2, '=');
        if kv.next() == Some(key) {
            return kv.next().map(url_decode);
        }
    }
    None
}

fn url_decode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(v) = u8::from_str_radix(hex, 16) {
                    out.push(v as char);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(if bytes[i] == b'+' { ' ' } else { bytes[i] as char });
        i += 1;
    }
    out
}

fn send_json(stream: &mut TcpStream, status: &str, body: &str) {
    let resp = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json; charset=utf-8\r\nX-Content-Type-Options: nosniff\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        body.len(),
        body
    );
    let _ = stream.write_all(resp.as_bytes());
}

pub(crate) fn is_browser_cross_site(headers: &str) -> bool {
    for line in headers.lines().skip(1) {
        if let Some((k, v)) = line.split_once(':') {
            let key = k.trim();
            let val = v.trim();
            if key.eq_ignore_ascii_case("sec-fetch-site") {
                if val.eq_ignore_ascii_case("cross-site") {
                    return true;
                }
            } else if key.eq_ignore_ascii_case("origin") {
                let lower = val.to_ascii_lowercase();
                let allowed = lower == "null"
                    || lower.starts_with("http://127.0.0.1")
                    || lower.starts_with("http://localhost")
                    || lower.starts_with("https://127.0.0.1")
                    || lower.starts_with("https://localhost")
                    || lower.starts_with("tauri://")
                    || lower.starts_with("https://tauri.localhost");
                if !allowed {
                    return true;
                }
            }
        }
    }
    false
}

fn handle_client(mut stream: TcpStream, eng: &Engine, app: &AppHandle) {
    let _ = stream.set_read_timeout(Some(Duration::from_millis(1500)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(1500)));
    let mut buf = [0u8; 8192];
    let n = match stream.read(&mut buf) {
        Ok(n) if n > 0 => n,
        _ => return,
    };
    let req = String::from_utf8_lossy(&buf[..n]);
    let (head, body) = req.split_once("\r\n\r\n").unwrap_or((req.as_ref(), ""));
    let body = body.trim();
    let first = head.lines().next().unwrap_or("");
    let mut parts = first.split_whitespace();
    let method = parts.next().unwrap_or("GET");
    let target = parts.next().unwrap_or("/");
    let (path, query) = target.split_once('?').unwrap_or((target, ""));

    if is_browser_cross_site(head) {
        send_json(&mut stream, "403 Forbidden", r#"{"error":"Cross-Origin-Zugriff abgelehnt"}"#);
        return;
    }

    if method == "OPTIONS" {
        send_json(&mut stream, "204 No Content", "");
        return;
    }

    match (method, path) {
        ("GET", "/status") => {
            let tel = eng.telemetry();
            let prof = eng.store.read().unwrap().active_profile.clone();
            let json = serde_json::json!({
                "active_profile": prof,
                "fps": tel.fps,
                "connected_count": tel.connected_count,
                "total_count": tel.total_count,
                "audio_active": tel.audio_active,
                "stealth_active": eng.stealth_active.load(Ordering::Relaxed),
                "temp_warning": eng.temp_warning_active.load(Ordering::Relaxed),
                "cpu": tel.cpu,
                "gpu": tel.gpu,
                "ram": tel.ram,
                "liquid_temp_c": tel.liquid,
            });
            send_json(&mut stream, "200 OK", &json.to_string());
        }
        ("POST", "/profile") | ("GET", "/profile") => {
            let name = query_param(query, "name").or_else(|| {
                serde_json::from_str::<serde_json::Value>(body)
                    .ok()
                    .and_then(|v| v.get("name")?.as_str().map(str::to_owned))
            });
            let Some(name) = name else {
                send_json(&mut stream, "400 Bad Request", r#"{"error":"name fehlt"}"#);
                return;
            };
            let ok = {
                let mut st = eng.store.write().unwrap();
                if st.profiles.iter().any(|p| p.name == name) {
                    st.active_profile = name.clone();
                    true
                } else {
                    false
                }
            };
            if ok {
                let _ = eng.persist();
                let _ = app.emit("store-updated", ());
                send_json(&mut stream, "200 OK", &format!(r#"{{"ok":true,"profile":{}}}"#, serde_json::json!(name)));
            } else {
                send_json(&mut stream, "404 Not Found", r#"{"error":"Profil nicht gefunden"}"#);
            }
        }
        ("POST", "/brightness") | ("GET", "/brightness") => {
            let val = query_param(query, "value").and_then(|v| v.parse::<u8>().ok()).or_else(|| {
                serde_json::from_str::<serde_json::Value>(body)
                    .ok()
                    .and_then(|v| v.get("value")?.as_u64().map(|n| n.min(255) as u8))
            });
            let Some(val) = val else {
                send_json(&mut stream, "400 Bad Request", r#"{"error":"value (0-255) fehlt"}"#);
                return;
            };
            {
                let mut st = eng.store.write().unwrap();
                st.active_mut().global.brightness = val;
            }
            let _ = eng.persist();
            let _ = app.emit("store-updated", ());
            send_json(&mut stream, "200 OK", &format!(r#"{{"ok":true,"brightness":{val}}}"#));
        }
        ("POST", "/notify") | ("GET", "/notify") => {
            let col = query_param(query, "color").or_else(|| {
                serde_json::from_str::<serde_json::Value>(body)
                    .ok()
                    .and_then(|v| v.get("color")?.as_str().map(str::to_owned))
            }).unwrap_or_else(|| "00E5FF".into());
            let ms = query_param(query, "ms").and_then(|v| v.parse::<u64>().ok()).unwrap_or(650);
            match parse_color(&col) {
                Ok(rgb) => {
                    eng.trigger_notify_flash(rgb, ms);
                    send_json(&mut stream, "200 OK", r#"{"ok":true}"#);
                }
                Err(e) => send_json(&mut stream, "400 Bad Request", &format!(r#"{{"error":{}}}"#, serde_json::json!(e.to_string()))),
            }
        }
        ("POST", "/off") | ("GET", "/off") => {
            {
                let mut st = eng.store.write().unwrap();
                st.active_mut().global.effect = "off".into();
            }
            let _ = eng.persist();
            let _ = app.emit("store-updated", ());
            send_json(&mut stream, "200 OK", r#"{"ok":true}"#);
        }
        _ => send_json(&mut stream, "404 Not Found", r#"{"error":"Unbekannter Endpunkt"}"#),
    }
}

pub fn start_server(eng: Arc<Engine>, app: AppHandle) {
    let (enabled, port) = {
        let st = eng.store.read().unwrap();
        (st.modules.local_api && st.automation.api_enabled, st.automation.api_port)
    };
    if !enabled || port == 0 {
        return;
    }
    std::thread::Builder::new()
        .name("rgb-local-api".into())
        .spawn(move || {
            let addr = format!("127.0.0.1:{port}");
            let Ok(listener) = TcpListener::bind(&addr) else {
                logger::warn(&format!("Lokale API konnte {addr} nicht binden"));
                return;
            };
            logger::info(&format!("Lokale HTTP-API aktiv auf http://{addr}"));
            for stream in listener.incoming().flatten() {
                if eng.stop.load(Ordering::Relaxed) {
                    break;
                }
                if !eng.store.read().unwrap().modules.local_api || !eng.store.read().unwrap().automation.api_enabled {
                    continue;
                }
                handle_client(stream, &eng, &app);
            }
        })
        .ok();
}

#[cfg(test)]
mod tests {
    use super::is_browser_cross_site;

    #[test]
    fn api_blocks_cross_site_origins() {
        assert!(is_browser_cross_site("POST /off HTTP/1.1\r\nOrigin: https://evil.example"));
        assert!(is_browser_cross_site("GET /off HTTP/1.1\r\nSec-Fetch-Site: cross-site"));
        assert!(!is_browser_cross_site("POST /off HTTP/1.1\r\nHost: 127.0.0.1:27182"));
        assert!(!is_browser_cross_site("POST /off HTTP/1.1\r\nOrigin: http://localhost:1420"));
    }
}
