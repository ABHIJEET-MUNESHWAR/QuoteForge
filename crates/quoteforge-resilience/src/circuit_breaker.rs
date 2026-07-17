use std::sync::Arc;
use std::time::Duration;

use parking_lot::Mutex;
use thiserror::Error;

use crate::clock::{Clock, SystemClock};

/// Observable breaker state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BreakerState {
    Closed,
    Open,
    HalfOpen,
}

impl BreakerState {
    /// Human/metric-friendly name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Closed => "closed",
            Self::Open => "open",
            Self::HalfOpen => "half_open",
        }
    }
}

/// Raised when a call is rejected because the breaker is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("circuit breaker is open")]
pub struct CircuitError;

#[derive(Debug)]
struct Inner {
    state: BreakerState,
    consecutive_failures: u32,
    opened_at_nanos: i64,
}

/// A classic three-state circuit breaker, generic over its [`Clock`].
///
/// After `failure_threshold` consecutive failures it opens for
/// `open_cooldown`; the first probe afterwards moves it to half-open, and a
/// success closes it again. Guards a flaky downstream (exchange gateway) from
/// a retry storm.
#[derive(Debug, Clone)]
pub struct CircuitBreaker<C: Clock = SystemClock> {
    inner: Arc<Mutex<Inner>>,
    clock: C,
    failure_threshold: u32,
    open_cooldown: Duration,
}

impl<C: Clock> CircuitBreaker<C> {
    /// Build a breaker with an explicit clock.
    #[must_use]
    pub fn with_clock(clock: C, failure_threshold: u32, open_cooldown: Duration) -> Self {
        Self {
            inner: Arc::new(Mutex::new(Inner {
                state: BreakerState::Closed,
                consecutive_failures: 0,
                opened_at_nanos: 0,
            })),
            clock,
            failure_threshold,
            open_cooldown,
        }
    }

    /// Current state (resolving an elapsed cooldown to half-open).
    #[must_use]
    pub fn state(&self) -> BreakerState {
        let mut inner = self.inner.lock();
        self.resolve(&mut inner);
        inner.state
    }

    /// Try to acquire permission to make a call.
    ///
    /// # Errors
    /// Returns [`CircuitError`] when the breaker is open.
    pub fn acquire(&self) -> Result<(), CircuitError> {
        let mut inner = self.inner.lock();
        self.resolve(&mut inner);
        match inner.state {
            BreakerState::Open => Err(CircuitError),
            _ => Ok(()),
        }
    }

    /// Record a successful call.
    pub fn on_success(&self) {
        let mut inner = self.inner.lock();
        inner.consecutive_failures = 0;
        inner.state = BreakerState::Closed;
    }

    /// Record a failed call.
    pub fn on_failure(&self) {
        let mut inner = self.inner.lock();
        inner.consecutive_failures += 1;
        if inner.consecutive_failures >= self.failure_threshold {
            inner.state = BreakerState::Open;
            inner.opened_at_nanos = self.clock.now_nanos();
        }
    }

    fn resolve(&self, inner: &mut Inner) {
        if inner.state == BreakerState::Open {
            let elapsed = self.clock.now_nanos() - inner.opened_at_nanos;
            if elapsed >= self.open_cooldown.as_nanos() as i64 {
                inner.state = BreakerState::HalfOpen;
            }
        }
    }
}

impl Default for CircuitBreaker<SystemClock> {
    fn default() -> Self {
        Self::with_clock(SystemClock, 5, Duration::from_secs(2))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::ManualClock;

    #[test]
    fn opens_after_threshold_and_recovers() {
        let clock = ManualClock::new(0);
        let cb = CircuitBreaker::with_clock(clock.clone(), 3, Duration::from_millis(100));
        assert_eq!(cb.state(), BreakerState::Closed);
        for _ in 0..3 {
            cb.on_failure();
        }
        assert_eq!(cb.state(), BreakerState::Open);
        assert!(cb.acquire().is_err());
        clock.advance(Duration::from_millis(150));
        assert_eq!(cb.state(), BreakerState::HalfOpen);
        assert!(cb.acquire().is_ok());
        cb.on_success();
        assert_eq!(cb.state(), BreakerState::Closed);
    }
}
