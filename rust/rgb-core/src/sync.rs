//! Sperren, die nach einem Absturz eines Threads benutzbar bleiben. Die Standard-Sperren gelten
//! dann als "vergiftet", und jeder weitere Zugriff mit `unwrap()` würde ebenfalls abstürzen.
//! Die Rückgabe als `Result<_, Poisoned>` (tritt nie auf) hält die Aufrufstellen gleich.

use std::ops::{Deref, DerefMut};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{MutexGuard, PoisonError, RwLockReadGuard, RwLockWriteGuard};

/// Fehlertyp der Signaturen; wird nie zurückgegeben.
#[derive(Debug)]
pub struct Poisoned;

impl std::fmt::Display for Poisoned {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Sperre nicht verfügbar")
    }
}

#[derive(Default, Debug)]
pub struct Mutex<T>(std::sync::Mutex<T>);

impl<T> Mutex<T> {
    pub const fn new(value: T) -> Self {
        Self(std::sync::Mutex::new(value))
    }

    pub fn lock(&self) -> Result<MutexGuard<'_, T>, Poisoned> {
        Ok(self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// `Err`, wenn die Sperre gerade belegt ist.
    pub fn try_lock(&self) -> Result<MutexGuard<'_, T>, ()> {
        match self.0.try_lock() {
            Ok(g) => Ok(g),
            Err(std::sync::TryLockError::Poisoned(p)) => Ok(p.into_inner()),
            Err(std::sync::TryLockError::WouldBlock) => Err(()),
        }
    }
}

#[derive(Default, Debug)]
pub struct RwLock<T>(std::sync::RwLock<T>);

impl<T> RwLock<T> {
    pub const fn new(value: T) -> Self {
        Self(std::sync::RwLock::new(value))
    }

    pub fn read(&self) -> Result<RwLockReadGuard<'_, T>, Poisoned> {
        Ok(self.0.read().unwrap_or_else(PoisonError::into_inner))
    }

    pub fn write(&self) -> Result<RwLockWriteGuard<'_, T>, Poisoned> {
        Ok(self.0.write().unwrap_or_else(PoisonError::into_inner))
    }
}

/// `RwLock`, das Schreibzugriffe zählt. So erkennen Leser ohne Sperre, ob sich etwas geändert hat.
pub struct Versioned<T> {
    lock: RwLock<T>,
    version: AtomicU64,
}

impl<T> Versioned<T> {
    pub const fn new(value: T) -> Self {
        Self { lock: RwLock::new(value), version: AtomicU64::new(0) }
    }

    pub fn version(&self) -> u64 {
        self.version.load(Ordering::Acquire)
    }

    pub fn read(&self) -> Result<RwLockReadGuard<'_, T>, Poisoned> {
        self.lock.read()
    }

    pub fn write(&self) -> Result<VersionedGuard<'_, T>, Poisoned> {
        Ok(VersionedGuard { guard: self.lock.write()?, version: &self.version })
    }
}

pub struct VersionedGuard<'a, T> {
    guard: RwLockWriteGuard<'a, T>,
    version: &'a AtomicU64,
}

impl<T> Deref for VersionedGuard<'_, T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.guard
    }
}

impl<T> DerefMut for VersionedGuard<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        &mut self.guard
    }
}

impl<T> Drop for VersionedGuard<'_, T> {
    // Läuft, während die Sperre noch gehalten wird
    fn drop(&mut self) {
        self.version.fetch_add(1, Ordering::Release);
    }
}

/// `Condvar::wait_timeout`, das auch nach einem Absturz weiterläuft.
pub fn wait_timeout<'a, T>(
    cond: &std::sync::Condvar,
    guard: MutexGuard<'a, T>,
    dur: std::time::Duration,
) -> (MutexGuard<'a, T>, std::sync::WaitTimeoutResult) {
    cond.wait_timeout(guard, dur).unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stays_usable_after_a_panic_while_locked() {
        let m = std::sync::Arc::new(RwLock::new(1));
        let m2 = m.clone();
        let _ = std::thread::spawn(move || {
            let _g = m2.write().unwrap();
            panic!("absichtlich");
        })
        .join();
        *m.write().unwrap() += 1;
        assert_eq!(*m.read().unwrap(), 2);
    }
}
