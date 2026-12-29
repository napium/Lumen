//! Home Assistant und Yeelight antworten langsam oder gar nicht. Sie laufen deshalb in einem
//! eigenen Thread, damit WLED, OpenRGB und die Vorschau nicht darauf warten.

use crate::engine::Engine;
use crate::logger;
use rgb_core::Rgb;
use std::collections::HashMap;
use std::io::Write;
use std::net::TcpStream;
use std::sync::mpsc::{sync_channel, SyncSender};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Yeelight nimmt je Verbindung höchstens 60 Befehle pro Minute an.
const YEELIGHT_MIN_GAP: Duration = Duration::from_millis(1100);

pub const HA_AUTH_HINT: &str = "Home Assistant lehnt das Token ab (ungültig oder widerrufen). Bitte unter Einstellungen → Smart Home ein neues eintragen. Bis dahin sendet Lumen keine Befehle.";

/// Sollfarben der aktivierten Lampen.
pub struct SlowFrame {
    pub ha_url: String,
    pub ha_token: String,
    pub ha: Vec<(String, Rgb)>,
    pub yeelights: Vec<(String, Rgb)>,
}

enum HaError {
    Auth,
    Other(String),
}

struct Backoff {
    fails: u32,
    until: Instant,
}

/// 10 s, 20 s, 40 s … höchstens 5 Minuten.
fn backoff_delay(fails: u32) -> Duration {
    Duration::from_secs((10u64 << fails.saturating_sub(1).min(5)).min(300))
}

#[derive(Default)]
struct Failures(HashMap<String, Backoff>);

impl Failures {
    fn blocked(&self, key: &str) -> bool {
        self.0.get(key).is_some_and(|b| Instant::now() < b.until)
    }

    fn record(&mut self, key: &str, message: &str) {
        let b = self.0.entry(key.to_string()).or_insert(Backoff { fails: 0, until: Instant::now() });
        b.fails += 1;
        let delay = backoff_delay(b.fails);
        b.until = Instant::now() + delay;
        logger::warn(&format!("{message} (nächster Versuch in {} s)", delay.as_secs()));
    }
}

fn changed(prev: Option<Rgb>, next: Rgb, threshold: u16) -> bool {
    prev.is_none_or(|p| {
        let diff = p.0.abs_diff(next.0) as u16 + p.1.abs_diff(next.1) as u16 + p.2.abs_diff(next.2) as u16;
        diff >= threshold || (next == (0, 0, 0)) != (p == (0, 0, 0))
    })
}

/// Zuvor beleuchtete Lampen, die jetzt deaktiviert oder entfernt sind.
fn dropped<'a, V>(sent: &'a HashMap<String, V>, wanted: &'a [(String, Rgb)]) -> impl Iterator<Item = String> + 'a {
    sent.keys().filter(|k| !wanted.iter().any(|(w, _)| w == *k)).cloned()
}

fn send_ha_rgb(base_url: &str, token: &str, entity_id: &str, rgb: Rgb) -> Result<(), HaError> {
    let base = base_url.trim().trim_end_matches('/');
    if !base.starts_with("http://") && !base.starts_with("https://") {
        return Err(HaError::Other("Ungültige HA-URL".into()));
    }
    let max_c = rgb.0.max(rgb.1).max(rgb.2);
    let (service, body) = if max_c < 4 {
        ("turn_off", serde_json::json!({ "entity_id": entity_id }))
    } else {
        (
            "turn_on",
            serde_json::json!({
                "entity_id": entity_id,
                "rgb_color": [rgb.0, rgb.1, rgb.2],
                "brightness": max_c,
                "transition": 0.25
            }),
        )
    };
    match ureq::post(&format!("{base}/api/services/light/{service}"))
        .timeout(Duration::from_secs(2))
        .set("Authorization", &format!("Bearer {}", token.trim()))
        .send_json(body)
    {
        Ok(_) => Ok(()),
        Err(ureq::Error::Status(401 | 403, _)) => Err(HaError::Auth),
        Err(e) => Err(HaError::Other(e.to_string())),
    }
}

fn yeelight_command(rgb: Rgb) -> String {
    let max_c = rgb.0.max(rgb.1).max(rgb.2);
    if max_c < 4 {
        return "{\"id\":1,\"method\":\"set_power\",\"params\":[\"off\",\"smooth\",200]}\r\n".into();
    }
    // Ein einziger Befehl schaltet ein und blendet weich auf Farbe und Helligkeit über
    // (Farbfluss mit einem Schritt, danach bleibt der Zustand stehen)
    let val = ((rgb.0 as u32) << 16) | ((rgb.1 as u32) << 8) | (rgb.2 as u32);
    let br = ((max_c as u16 * 100) / 255).max(1);
    format!("{{\"id\":1,\"method\":\"set_scene\",\"params\":[\"cf\",1,1,\"500,1,{val},{br}\"]}}\r\n")
}

fn send_yeelight_tcp(pool: &mut HashMap<String, TcpStream>, ip: &str, rgb: Rgb) -> Result<(), String> {
    if !pool.contains_key(ip) {
        let addr = if ip.contains(':') { ip.to_string() } else { format!("{ip}:55443") };
        let sock_addr: std::net::SocketAddr = addr
            .parse()
            .or_else(|_| {
                use std::net::ToSocketAddrs;
                addr.to_socket_addrs()
                    .map_err(|e| format!("Ungültige Adresse '{ip}': {e}"))?
                    .next()
                    .ok_or_else(|| format!("Adresse '{ip}' nicht auflösbar"))
            })?;
        let s = TcpStream::connect_timeout(&sock_addr, Duration::from_millis(500))
            .map_err(|e| format!("Yeelight {ip}: {e}"))?;
        let _ = s.set_write_timeout(Some(Duration::from_millis(400)));
        pool.insert(ip.to_string(), s);
    }
    if let Some(stream) = pool.get_mut(ip) {
        if stream.write_all(yeelight_command(rgb).as_bytes()).is_err() {
            pool.remove(ip);
            return Err(format!("Yeelight {ip}: Verbindung verloren"));
        }
    }
    Ok(())
}

#[derive(Default)]
struct Worker {
    ha_sent: HashMap<String, Rgb>,
    ha_login: (String, String),
    ha_rejected: bool,
    yee_sent: HashMap<String, (Rgb, Instant)>,
    yee_pool: HashMap<String, TcpStream>,
    failures: Failures,
}

impl Worker {
    fn apply(&mut self, eng: &Engine, frame: &SlowFrame) {
        let login = (frame.ha_url.clone(), frame.ha_token.clone());
        if login != self.ha_login {
            // Neue Zugangsdaten sofort probieren
            self.ha_login = login;
            self.ha_rejected = false;
            self.failures.0.retain(|k, _| !k.starts_with("ha:"));
            eng.set_smarthome_notice(None);
        }

        if !frame.ha_token.trim().is_empty() && !self.ha_rejected {
            let mut targets: Vec<(String, Rgb)> = frame.ha.clone();
            targets.extend(dropped(&self.ha_sent, &frame.ha).map(|id| (id, (0, 0, 0))));
            for (id, c) in targets {
                let key = format!("ha:{id}");
                if self.failures.blocked(&key) || !changed(self.ha_sent.get(&id).copied(), c, 12) {
                    continue;
                }
                match send_ha_rgb(&frame.ha_url, &frame.ha_token, &id, c) {
                    Ok(()) => {
                        self.failures.0.remove(&key);
                        if frame.ha.iter().any(|(w, _)| w == &id) {
                            self.ha_sent.insert(id, c);
                        } else {
                            self.ha_sent.remove(&id);
                        }
                    }
                    Err(HaError::Auth) => {
                        // Nicht wiederholen: Home Assistant sperrt nach vielen Fehlversuchen die Adresse
                        self.ha_rejected = true;
                        logger::warn(HA_AUTH_HINT);
                        eng.set_smarthome_notice(Some(HA_AUTH_HINT.into()));
                        break;
                    }
                    Err(HaError::Other(e)) => self.failures.record(&key, &format!("Home Assistant ({id}): {e}")),
                }
            }
        }

        let mut targets: Vec<(String, Rgb)> = frame.yeelights.clone();
        targets.extend(dropped(&self.yee_sent, &frame.yeelights).map(|ip| (ip, (0, 0, 0))));
        for (ip, c) in targets {
            let key = format!("yee:{ip}");
            let prev = self.yee_sent.get(&ip).copied();
            if self.failures.blocked(&key)
                || prev.is_some_and(|(_, at)| at.elapsed() < YEELIGHT_MIN_GAP)
                || !changed(prev.map(|(p, _)| p), c, 10)
            {
                continue;
            }
            match send_yeelight_tcp(&mut self.yee_pool, &ip, c) {
                Ok(()) => {
                    self.failures.0.remove(&key);
                    if frame.yeelights.iter().any(|(w, _)| w == &ip) {
                        self.yee_sent.insert(ip, (c, Instant::now()));
                    } else {
                        self.yee_sent.remove(&ip);
                        self.yee_pool.remove(&ip);
                    }
                }
                Err(e) => self.failures.record(&key, &e),
            }
        }
    }
}

/// Liefert den Eingang des Threads. Ist er beschäftigt, verwirft `try_send` das Bild einfach.
pub fn start(eng: Arc<Engine>) -> SyncSender<SlowFrame> {
    let (tx, rx) = sync_channel::<SlowFrame>(1);
    let _ = std::thread::Builder::new().name("rgb-smarthome-slow".into()).spawn(move || {
        let mut worker = Worker::default();
        // Endet, sobald der Smart-Home-Thread seinen Sender fallen lässt
        while let Ok(frame) = rx.recv() {
            worker.apply(&eng, &frame);
        }
    });
    tx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waiting_time_grows_and_is_capped() {
        let secs: Vec<u64> = (1..=8).map(|n| backoff_delay(n).as_secs()).collect();
        assert_eq!(secs, [10, 20, 40, 80, 160, 300, 300, 300]);
    }

    #[test]
    fn disabled_lamps_are_reported_for_switching_off() {
        let sent = HashMap::from([("a".to_string(), (1, 2, 3)), ("b".to_string(), (1, 2, 3))]);
        let wanted = [("a".to_string(), (9, 9, 9))];
        assert_eq!(dropped(&sent, &wanted).collect::<Vec<_>>(), ["b"]);
    }
}
