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
    let mut out = Vec::with_capacity(s.len());
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(v) = u8::from_str_radix(hex, 16) {
                    out.push(v);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(if bytes[i] == b'+' { b' ' } else { bytes[i] });
        i += 1;
    }
    // Erst am Ende als UTF-8 lesen, Umlaute bestehen aus mehreren Bytes
    String::from_utf8_lossy(&out).into_owned()
}

const MAX_REQUEST: usize = 16 * 1024;

/// Liest Kopf und Body vollständig, auch wenn sie in mehreren Paketen ankommen.
fn read_request(stream: &mut impl Read) -> Option<Vec<u8>> {
    let deadline = std::time::Instant::now() + Duration::from_secs(3);
    let mut data = Vec::new();
    let mut chunk = [0u8; 4096];
    loop {
        if let Some(head_end) = data.windows(4).position(|w| w == b"\r\n\r\n") {
            let body_len = String::from_utf8_lossy(&data[..head_end])
                .lines()
                .filter_map(|l| l.split_once(':'))
                .find(|(k, _)| k.trim().eq_ignore_ascii_case("content-length"))
                .and_then(|(_, v)| v.trim().parse::<usize>().ok())
                .unwrap_or(0);
            if data.len() >= (head_end + 4).saturating_add(body_len) {
                return Some(data);
            }
        }
        if data.len() > MAX_REQUEST || std::time::Instant::now() > deadline {
            return None;
        }
        match stream.read(&mut chunk) {
            Ok(n) if n > 0 => data.extend_from_slice(&chunk[..n]),
            _ => return None,
        }
    }
}

fn send_json(stream: &mut TcpStream, status: &str, body: &str) {
    let resp = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json; charset=utf-8\r\nX-Content-Type-Options: nosniff\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        body.len(),
        body
    );
    let _ = stream.write_all(resp.as_bytes());
}

/// Ist `authority` (`host` oder `host:port`) genau dieser Rechner?
fn is_loopback_authority(authority: &str) -> bool {
    let (host, port) = match authority.strip_prefix('[') {
        Some(rest) => match rest.split_once(']') {
            Some((host, tail)) if tail.is_empty() || tail.starts_with(':') => (host, tail.get(1..)),
            _ => return false,
        },
        None => match authority.split_once(':') {
            Some((host, port)) => (host, Some(port)),
            None => (authority, None),
        },
    };
    port.is_none_or(|p| p.parse::<u16>().is_ok())
        && ["127.0.0.1", "localhost", "::1"].iter().any(|h| host.eq_ignore_ascii_case(h))
}

fn is_allowed_origin(origin: &str) -> bool {
    let origin = origin.to_ascii_lowercase();
    if origin == "tauri://localhost" || origin == "http://tauri.localhost" || origin == "https://tauri.localhost" {
        return true;
    }
    origin
        .strip_prefix("http://")
        .or_else(|| origin.strip_prefix("https://"))
        .is_some_and(is_loopback_authority)
}

/// Lehnt Aufrufe von fremden Webseiten ab. `Host` wird geprüft, damit eine Domain,
/// die auf 127.0.0.1 zeigt (DNS-Rebinding), nicht durchkommt.
pub(crate) fn is_browser_cross_site(headers: &str) -> bool {
    headers
        .lines()
        .skip(1)
        .filter_map(|line| line.split_once(':'))
        .any(|(key, val)| {
            let (key, val) = (key.trim(), val.trim());
            if key.eq_ignore_ascii_case("sec-fetch-site") {
                val.eq_ignore_ascii_case("cross-site")
            } else if key.eq_ignore_ascii_case("origin") {
                !is_allowed_origin(val)
            } else if key.eq_ignore_ascii_case("host") {
                !is_loopback_authority(val)
            } else {
                false
            }
        })
}

fn handle_client(mut stream: TcpStream, eng: &Engine, app: &AppHandle) {
    let _ = stream.set_read_timeout(Some(Duration::from_millis(1500)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(1500)));
    let Some(raw) = read_request(&mut stream) else {
        return;
    };
    let req = String::from_utf8_lossy(&raw);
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
        ("POST", "/profile") => {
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
                    st.switch_profile(&name);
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
        ("POST", "/brightness") => {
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
        ("POST", "/notify") => {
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
        ("POST", "/off") => {
            {
                let mut st = eng.store.write().unwrap();
                st.active_mut().global.effect = "off".into();
            }
            let _ = eng.persist();
            let _ = app.emit("store-updated", ());
            send_json(&mut stream, "200 OK", r#"{"ok":true}"#);
        }
        (_, "/profile" | "/brightness" | "/notify" | "/off") => {
            send_json(&mut stream, "405 Method Not Allowed", r#"{"error":"Nur POST erlaubt"}"#)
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
    use super::{is_browser_cross_site, read_request, url_decode};
    use std::io::Read;

    #[test]
    fn umlauts_and_split_requests() {
        assert_eq!(url_decode("Gr%C3%BCn+%26+Blau"), "Grün & Blau");

        /// Liefert je `read` nur ein Stück
        struct Parts(Vec<&'static str>);
        impl Read for Parts {
            fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
                if self.0.is_empty() {
                    return Ok(0);
                }
                let part = self.0.remove(0);
                buf[..part.len()].copy_from_slice(part.as_bytes());
                Ok(part.len())
            }
        }
        let got = read_request(&mut Parts(vec!["POST /off HTTP/1.1\r\nContent-", "Length: 4\r\n\r\nab", "cd"])).unwrap();
        assert!(got.ends_with(b"abcd"));
    }

    #[test]
    fn api_blocks_cross_site_origins() {
        assert!(is_browser_cross_site("POST /off HTTP/1.1\r\nOrigin: https://evil.example"));
        assert!(is_browser_cross_site("GET /off HTTP/1.1\r\nSec-Fetch-Site: cross-site"));
        assert!(!is_browser_cross_site("POST /off HTTP/1.1\r\nHost: 127.0.0.1:27182"));
        assert!(!is_browser_cross_site("POST /off HTTP/1.1\r\nOrigin: http://localhost:1420"));
        assert!(!is_browser_cross_site("POST /off HTTP/1.1\r\nHost: localhost\r\nOrigin: http://[::1]:3000"));
        for bad in [
            "Origin: null",
            "Origin: http://localhost.example.com",
            "Origin: http://127.0.0.1.example.com",
            "Origin: http://localhost:80@example.com",
            "Host: evil.example:27182",
            "Host: localhost.example.com",
        ] {
            assert!(is_browser_cross_site(&format!("POST /off HTTP/1.1\r\n{bad}")), "{bad}");
        }
    }
}
