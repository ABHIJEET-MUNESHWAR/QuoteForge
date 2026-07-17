use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use parking_lot::Mutex;

/// A monotonic-ish wall clock abstraction so time-dependent resilience
/// primitives can be tested deterministically.
pub trait Clock: Send + Sync {
    /// Nanoseconds since the Unix epoch.
    fn now_nanos(&self) -> i64;
}

/// The real system clock.
#[derive(Debug, Clone, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now_nanos(&self) -> i64 {
        let d = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or(Duration::ZERO);
        d.as_nanos() as i64
    }
}

/// A manually advanced clock for tests.
#[derive(Debug, Clone)]
pub struct ManualClock {
    nanos: Arc<Mutex<i64>>,
}

impl ManualClock {
    /// Start at the given nanosecond offset.
    #[must_use]
    pub fn new(start_nanos: i64) -> Self {
        Self {
            nanos: Arc::new(Mutex::new(start_nanos)),
        }
    }

    /// Advance the clock by a duration.
    pub fn advance(&self, by: Duration) {
        *self.nanos.lock() += by.as_nanos() as i64;
    }
}

impl Default for ManualClock {
    fn default() -> Self {
        Self::new(0)
    }
}

impl Clock for ManualClock {
    fn now_nanos(&self) -> i64 {
        *self.nanos.lock()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manual_clock_advances() {
        let c = ManualClock::new(0);
        assert_eq!(c.now_nanos(), 0);
        c.advance(Duration::from_millis(5));
        assert_eq!(c.now_nanos(), 5_000_000);
    }

    #[test]
    fn system_clock_is_positive() {
        assert!(SystemClock.now_nanos() > 0);
    }
}
