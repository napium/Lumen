use crate::state::profiles_path;
use std::collections::VecDeque;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_LOG_BYTES: u64 = 512 * 1024;
const RING_CAP: usize = 200;

struct Logger {
    path: PathBuf,
    ring: Mutex<VecDeque<String>>,
    file_lock: Mutex<()>,
}

static LOGGER: OnceLock<Logger> = OnceLock::new();

fn resolve_log_path() -> PathBuf {
    let p = profiles_path().with_file_name("SpectraSync.log");
    if let Some(parent) = p.parent() {
        if parent.as_os_str().is_empty() || fs::create_dir_all(parent).is_ok() {
            return p;
        }
    }
    std::env::temp_dir().join("SpectraSync.log")
}

fn instance() -> &'static Logger {
    LOGGER.get_or_init(|| Logger {
        path: resolve_log_path(),
        ring: Mutex::new(VecDeque::with_capacity(RING_CAP)),
        file_lock: Mutex::new(()),
    })
}

fn timestamp_hms() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let s = secs % 60;
    let m = (secs / 60) % 60;
    let h = (secs / 3600) % 24;
    format!("{h:02}:{m:02}:{s:02} UTC")
}

pub fn init() {
    let _ = instance();
    info("SpectraSync gestartet");
}

pub fn log(level: &str, msg: &str) {
    let inst = instance();
    let line = format!("[{}] [{}] {}", timestamp_hms(), level, msg);
    if level == "ERROR" || level == "WARN" {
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
