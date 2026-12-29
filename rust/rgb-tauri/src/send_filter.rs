//! Filter gegen unnötige Funk- und Netzwerkpakete: gesendet wird nur bei Änderung,
//! dazu in Abständen erneut, falls ein Gerät eine Farbe verpasst oder vergisst.

use std::time::{Duration, Instant};

/// So lange bleibt eine unveränderte Farbe höchstens ungesendet (WLED fällt nach 2,5 s zurück).
pub const KEEPALIVE: Duration = Duration::from_secs(1);

pub struct SendFilter<T> {
    last: Option<(T, Instant)>,
}

impl<T> Default for SendFilter<T> {
    fn default() -> Self {
        Self { last: None }
    }
}

impl<T: PartialEq + Clone> SendFilter<T> {
    /// `true`, wenn jetzt gesendet werden soll; merkt sich den Wert dann als gesendet.
    /// `min_gap` begrenzt, wie dicht Änderungen aufeinander folgen dürfen.
    pub fn due(&mut self, value: &T, min_gap: Duration) -> bool {
        let due = match &self.last {
            None => true,
            Some((last, at)) => {
                let age = at.elapsed();
                age >= KEEPALIVE || (last != value && age >= min_gap)
            }
        };
        if due {
            self.last = Some((value.clone(), Instant::now()));
        }
        due
    }

    /// Beim nächsten Mal auf jeden Fall senden (z. B. nach einem Neuverbinden).
    pub fn reset(&mut self) {
        self.last = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sends_changes_and_keepalives_only() {
        let mut filter = SendFilter::default();
        assert!(filter.due(&1, Duration::ZERO));
        assert!(!filter.due(&1, Duration::ZERO));
        assert!(filter.due(&2, Duration::ZERO));
        assert!(!filter.due(&3, Duration::from_secs(60)), "zu dicht auf den letzten Versand");
        if let Some((_, at)) = &mut filter.last {
            *at -= KEEPALIVE;
        }
        assert!(filter.due(&2, Duration::ZERO), "Lebenszeichen ohne Änderung");
        filter.reset();
        assert!(filter.due(&2, Duration::ZERO));
    }
}
