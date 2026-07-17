//! Reusable resilience primitives: clocks, timeouts, retry with jittered
//! backoff, a circuit breaker, and a token-bucket rate limiter.
//!
//! All time-dependent components are generic over a [`Clock`] so tests can
//! drive them with a [`ManualClock`] instead of sleeping. None of them pull in
//! `rand` — jitter is derived deterministically from the wall clock.
#![forbid(unsafe_code)]

mod circuit_breaker;
mod clock;
mod rate_limiter;
mod retry;
mod timeout;

pub use circuit_breaker::{BreakerState, CircuitBreaker, CircuitError};
pub use clock::{Clock, ManualClock, SystemClock};
pub use rate_limiter::{RateLimited, RateLimiter};
pub use retry::{retry_if, RetryPolicy};
pub use timeout::{with_timeout, TimeoutError};
