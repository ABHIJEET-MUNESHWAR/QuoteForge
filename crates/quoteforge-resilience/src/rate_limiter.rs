use std::sync::Arc;

use parking_lot::Mutex;
use thiserror::Error;

use crate::clock::{Clock, SystemClock};

/// Raised when a request is throttled by the limiter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("rate limited")]
pub struct RateLimited;

#[derive(Debug)]
struct Inner {
    tokens: f64,
    last_refill_nanos: i64,
}

/// A token-bucket rate limiter, generic over its [`Clock`].
///
/// `capacity` tokens accrue at `refill_per_sec`; each admitted request costs
/// one token. Smooths bursty inbound market-data or outbound order flow so a
/// downstream is never overwhelmed.
#[derive(Debug, Clone)]
pub struct RateLimiter<C: Clock = SystemClock> {
    inner: Arc<Mutex<Inner>>,
    clock: C,
    capacity: f64,
    refill_per_sec: f64,
}

impl<C: Clock> RateLimiter<C> {
    /// Build a limiter with an explicit clock.
    #[must_use]
    pub fn with_clock(clock: C, capacity: f64, refill_per_sec: f64) -> Self {
        let now = clock.now_nanos();
        Self {
            inner: Arc::new(Mutex::new(Inner {
                tokens: capacity,
                last_refill_nanos: now,
            })),
            clock,
            capacity,
            refill_per_sec,
        }
    }

    /// Try to admit a single request.
    ///
    /// # Errors
    /// Returns [`RateLimited`] when no token is available.
    pub fn try_acquire(&self) -> Result<(), RateLimited> {
        self.try_acquire_n(1.0)
    }

    /// Try to admit `n` token-units at once.
    ///
    /// # Errors
    /// Returns [`RateLimited`] when fewer than `n` tokens are available.
    pub fn try_acquire_n(&self, n: f64) -> Result<(), RateLimited> {
        let mut inner = self.inner.lock();
        let now = self.clock.now_nanos();
        let elapsed = (now - inner.last_refill_nanos).max(0) as f64 / 1e9;
        inner.tokens = (inner.tokens + elapsed * self.refill_per_sec).min(self.capacity);
        inner.last_refill_nanos = now;
        if inner.tokens >= n {
            inner.tokens -= n;
            Ok(())
        } else {
            Err(RateLimited)
        }
    }
}

impl Default for RateLimiter<SystemClock> {
    fn default() -> Self {
        Self::with_clock(SystemClock, 1000.0, 1000.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::ManualClock;
    use std::time::Duration;

    #[test]
    fn throttles_then_refills() {
        let clock = ManualClock::new(0);
        let rl = RateLimiter::with_clock(clock.clone(), 2.0, 10.0);
        assert!(rl.try_acquire().is_ok());
        assert!(rl.try_acquire().is_ok());
        assert!(rl.try_acquire().is_err());
        clock.advance(Duration::from_millis(100)); // +1 token at 10/s
        assert!(rl.try_acquire().is_ok());
    }
}
