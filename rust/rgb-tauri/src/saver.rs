//! Gesammeltes Speichern: viele Änderungen kurz hintereinander ergeben einen Schreibvorgang.

use rgb_core::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// So lange wird nach der ersten Änderung auf weitere gewartet.
const DELAY: Duration = Duration::from_millis(500);

pub struct Saver {
    dirty: AtomicBool,
    writing: Mutex<()>,
    write: Box<dyn Fn() + Send + Sync>,
}

impl Saver {
    pub fn start(write: impl Fn() + Send + Sync + 'static) -> Arc<Self> {
        let saver = Arc::new(Self { dirty: AtomicBool::new(false), writing: Mutex::new(()), write: Box::new(write) });
        let weak = Arc::downgrade(&saver);
        let _ = std::thread::Builder::new().name("rgb-saver".into()).spawn(move || loop {
            std::thread::sleep(Duration::from_millis(100));
            let Some(saver) = weak.upgrade() else { break };
            if saver.dirty.load(Ordering::Acquire) {
                std::thread::sleep(DELAY);
                let _writing = saver.writing.lock().unwrap();
                if saver.dirty.swap(false, Ordering::AcqRel) {
                    (saver.write)();
                }
            }
        });
        saver
    }

    pub fn request(&self) {
        self.dirty.store(true, Ordering::Release);
    }

    /// Schreibt Ausstehendes sofort und wartet, bis ein laufender Schreibvorgang fertig ist.
    pub fn flush(&self) {
        let _writing = self.writing.lock().unwrap();
        if self.dirty.swap(false, Ordering::AcqRel) {
            (self.write)();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicU32;

    #[test]
    fn collects_requests_and_flushes_pending_ones() {
        let writes = Arc::new(AtomicU32::new(0));
        let counted = writes.clone();
        let saver = Saver::start(move || {
            counted.fetch_add(1, Ordering::SeqCst);
        });
        for _ in 0..20 {
            saver.request();
        }
        saver.flush();
        assert_eq!(writes.load(Ordering::SeqCst), 1);
        saver.flush();
        assert_eq!(writes.load(Ordering::SeqCst), 1, "nichts offen, nichts schreiben");

        for _ in 0..20 {
            saver.request();
        }
        std::thread::sleep(DELAY + Duration::from_millis(600));
        assert_eq!(writes.load(Ordering::SeqCst), 2);
    }
}
