//! Kleiner lokaler HTTP/1.1-Server (Keep-Alive, JSON) für die RGB-SDK-Emulatoren.

use crate::api::is_browser_cross_site;
use crate::engine::Engine;
use crate::logger;
use crate::state::ModuleConfig;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

const MAX_BODY: usize = 256 * 1024;

pub struct Request {
    pub method: String,
    pub path: String,
    pub body: Value,
}

pub type Response = (&'static str, Value);

pub struct Service {
    pub name: &'static str,
    pub port: u16,
    pub enabled: fn(&ModuleConfig) -> bool,
    pub on_bound: fn(),
    pub on_unbound: fn(&Engine),
    pub handler: fn(&Request, &Engine) -> Response,
}

fn respond(stream: &mut TcpStream, status: &str, body: &Value) -> bool {
    let body = body.to_string();
    let resp = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nConnection: keep-alive\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(resp.as_bytes()).is_ok()
}

fn read_request(stream: &mut TcpStream, pending: &mut Vec<u8>) -> Option<(Request, String)> {
    let mut chunk = [0u8; 8192];
    let head_end = loop {
        if let Some(p) = pending.windows(4).position(|w| w == b"\r\n\r\n") {
            break p;
        }
        if pending.len() > MAX_BODY {
            return None;
        }
        let n = stream.read(&mut chunk).ok().filter(|n| *n > 0)?;
        pending.extend_from_slice(&chunk[..n]);
    };
    let head = String::from_utf8_lossy(&pending[..head_end]).into_owned();
    let content_len = head
        .lines()
        .skip(1)
        .filter_map(|l| l.split_once(':'))
        .find(|(k, _)| k.trim().eq_ignore_ascii_case("content-length"))
        .and_then(|(_, v)| v.trim().parse::<usize>().ok())
        .unwrap_or(0);
    if content_len > MAX_BODY {
        return None;
    }
    let total = head_end + 4 + content_len;
    while pending.len() < total {
        let n = stream.read(&mut chunk).ok().filter(|n| *n > 0)?;
        pending.extend_from_slice(&chunk[..n]);
    }
    let body_bytes: Vec<u8> = pending[head_end + 4..total].to_vec();
    pending.drain(..total);
    let mut first = head.lines().next().unwrap_or("").split_whitespace();
    let method = first.next().unwrap_or("GET").to_ascii_uppercase();
    let target = first.next().unwrap_or("/");
    let path = target.split('?').next().unwrap_or("/").trim_end_matches('/').to_string();
    let body = serde_json::from_slice(&body_bytes).unwrap_or(Value::Null);
    Some((Request { method, path, body }, head))
}

fn serve(mut stream: TcpStream, eng: Arc<Engine>, svc: &'static Service) {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(20)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
    let mut pending = Vec::new();
    while !eng.stop.load(Ordering::Relaxed) {
        let Some((req, head)) = read_request(&mut stream, &mut pending) else {
            return;
        };
        if !(svc.enabled)(&eng.store.read().unwrap().modules) {
            return;
        }
        let (status, body) = if is_browser_cross_site(&head) {
            ("403 Forbidden", json!({"error": "Cross-Origin-Zugriff abgelehnt"}))
        } else if req.method == "OPTIONS" {
            ("204 No Content", json!({}))
        } else {
            (svc.handler)(&req, &eng)
        };
        if !respond(&mut stream, status, &body) {
            return;
        }
    }
}

pub fn start(svc: &'static Service, eng: Arc<Engine>) {
    std::thread::Builder::new()
        .name(format!("rgb-{}", svc.name))
        .spawn(move || {
            let mut listener: Option<TcpListener> = None;
            let mut next_bind = Instant::now();
            while !eng.stop.load(Ordering::Relaxed) {
                let enabled = (svc.enabled)(&eng.store.read().unwrap().modules);
                if !enabled {
                    if listener.take().is_some() {
                        (svc.on_unbound)(&eng);
                        logger::info(&format!("{} beendet", svc.name));
                    }
                    std::thread::sleep(Duration::from_millis(500));
                    continue;
                }
                if listener.is_none() && Instant::now() >= next_bind {
                    match TcpListener::bind(("127.0.0.1", svc.port)).and_then(|l| l.set_nonblocking(true).map(|_| l)) {
                        Ok(l) => {
                            logger::info(&format!("{} aktiv auf http://127.0.0.1:{}", svc.name, svc.port));
                            (svc.on_bound)();
                            listener = Some(l);
                        }
                        Err(e) => {
                            logger::warn(&format!(
                                "{} konnte Port {} nicht binden (läuft die Hersteller-Software?): {e}",
                                svc.name, svc.port
                            ));
                            next_bind = Instant::now() + Duration::from_secs(30);
                        }
                    }
                }
                match listener.as_ref().map(TcpListener::accept) {
                    Some(Ok((stream, _))) => {
                        let e = eng.clone();
                        let _ = std::thread::Builder::new()
                            .name(format!("rgb-{}-conn", svc.name))
                            .spawn(move || serve(stream, e, svc));
                    }
                    _ => std::thread::sleep(Duration::from_millis(30)),
                }
            }
        })
        .ok();
}
