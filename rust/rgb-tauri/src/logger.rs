use crate::state::profiles_path;
use rgb_core::sync::Mutex;
use std::collections::{HashMap, VecDeque};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const MAX_LOG_BYTES: u64 = 512 * 1024;
const RING_CAP: usize = 200;

/// Gleiche Warnungen höchstens so oft schreiben
const REPEAT_WINDOW: Duration = Duration::from_secs(60);

struct Logger {
    path: PathBuf,
    ring: Mutex<VecDeque<String>>,
    file_lock: Mutex<()>,
    repeats: Mutex<HashMap<String, Repeat>>,
}

struct Repeat {
    written: Instant,
    suppressed: u32,
}

/// `None`: nicht schreiben. Sonst die Zahl der seit dem letzten Schreiben unterdrückten Meldungen.
fn admit(repeats: &mut HashMap<String, Repeat>, msg: &str, now: Instant) -> Option<u32> {
    if let Some(r) = repeats.get_mut(msg) {
        if now.duration_since(r.written) < REPEAT_WINDOW {
            r.suppressed += 1;
            return None;
        }
        r.written = now;
        return Some(std::mem::take(&mut r.suppressed));
    }
    if repeats.len() >= 200 {
        repeats.clear();
    }
    repeats.insert(msg.to_string(), Repeat { written: now, suppressed: 0 });
    Some(0)
}

static LOGGER: OnceLock<Logger> = OnceLock::new();

fn resolve_log_path() -> PathBuf {
    let p = profiles_path().with_file_name("Lumen.log");
    if let Some(parent) = p.parent() {
        if parent.as_os_str().is_empty() || fs::create_dir_all(parent).is_ok() {
            return p;
        }
    }
    std::env::temp_dir().join("Lumen.log")
}

fn instance() -> &'static Logger {
    LOGGER.get_or_init(|| Logger {
        path: resolve_log_path(),
        ring: Mutex::new(VecDeque::with_capacity(RING_CAP)),
        file_lock: Mutex::new(()),
        repeats: Default::default(),
    })
}

/// Datum und Uhrzeit (UTC) aus Sekunden seit 1970.
fn format_timestamp(secs: u64) -> String {
    let (days, s) = (secs / 86_400, secs % 86_400);
    // Kalenderrechnung nach H. Hinnant, "civil_from_days"
    let z = days + 719_468;
    let era = z / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + u64::from(month <= 2);
    format!("{year}-{month:02}-{day:02} {:02}:{:02}:{:02} UTC", s / 3600, s / 60 % 60, s % 60)
}

fn timestamp() -> String {
    format_timestamp(SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0))
}

pub fn init() {
    let _ = instance();
    info("Lumen gestartet");
}

pub fn log(level: &str, msg: &str) {
    let inst = instance();
    let mut line = format!("[{}] [{}] {}", timestamp(), level, msg);
    if level == "ERROR" || level == "WARN" {
        let suppressed = inst.repeats.lock().map(|mut r| admit(&mut r, msg, Instant::now()));
        match suppressed {
            Ok(None) => return,
            Ok(Some(n)) if n > 0 => line.push_str(&format!(" ({n} gleiche Meldungen unterdrückt)")),
            _ => {}
        }
        eprintln!("{line}");
    }
    if let Ok(mut ring) = inst.ring.lock() {
        if ring.len() >= RING_CAP {
            ring.pop_front();
        }
        ring.push_back(line.clone());
    }
    if let Ok(_guard) = inst.file_lock.lock() {
        if let Ok(meta) = fs::metadata(&inst.path) {
            if meta.len() >= MAX_LOG_BYTES {
                let backup = inst.path.with_extension("log.1");
                let _ = fs::remove_file(&backup);
                let _ = fs::rename(&inst.path, &backup);
            }
        }
        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&inst.path) {
            let _ = writeln!(f, "{line}");
        }
    }
}

pub fn info(msg: &str) {
    log("INFO", msg);
}

pub fn warn(msg: &str) {
    log("WARN", msg);
}

#[allow(dead_code)]
pub fn error(msg: &str) {
    log("ERROR", msg);
}

pub fn recent_lines() -> Vec<String> {
    instance()
        .ring
        .lock()
        .map(|r| r.iter().cloned().collect())
        .unwrap_or_default()
}

pub fn log_path() -> PathBuf {
    instance().path.clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_and_repeats() {
        assert_eq!(format_timestamp(0), "1970-01-01 00:00:00 UTC");
        assert_eq!(format_timestamp(1_709_251_199), "2024-02-29 23:59:59 UTC");

        let (mut r, t0) = (HashMap::new(), Instant::now());
        assert_eq!(admit(&mut r, "a", t0), Some(0));
        assert_eq!(admit(&mut r, "a", t0), None);
        assert_eq!(admit(&mut r, "b", t0), Some(0));
        assert_eq!(admit(&mut r, "a", t0 + REPEAT_WINDOW), Some(1));
    }
}
