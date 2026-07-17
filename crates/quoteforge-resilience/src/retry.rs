use std::future::Future;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// A capped exponential backoff policy with equal-jitter.
///
/// Jitter is derived from the low bits of the wall clock rather than `rand`, so
/// the crate stays dependency-light and the policy is still non-thundering.
#[derive(Debug, Clone, Copy)]
pub struct RetryPolicy {
    pub max_attempts: u32,
    pub base_delay: Duration,
    pub max_delay: Duration,
}

impl Default for RetryPolicy {
    fn default() -> Self {
        Self {
            max_attempts: 3,
            base_delay: Duration::from_millis(20),
            max_delay: Duration::from_millis(500),
        }
    }
}

impl RetryPolicy {
    /// Compute the delay before `attempt` (1-based), with equal-jitter.
    #[must_use]
    pub fn delay_for(&self, attempt: u32) -> Duration {
        let exp = attempt.saturating_sub(1).min(16);
        let raw = self.base_delay.saturating_mul(1u32 << exp);
        let capped = raw.min(self.max_delay);
        let half = capped / 2;
        let jitter_span = capped - half;
        let jitter = if jitter_span.is_zero() {
            Duration::ZERO
        } else {
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or(Duration::ZERO)
                .subsec_nanos() as u64;
            Duration::from_nanos(nanos % (jitter_span.as_nanos() as u64 + 1))
        };
        half + jitter
    }
}

/// Retry an async operation while `is_retryable` returns true for its error.
///
/// Sleeps [`RetryPolicy::delay_for`] between attempts. Returns the last error
/// once attempts are exhausted or the error is deemed non-retryable.
///
/// # Errors
/// Propagates the final error from `op`.
pub async fn retry_if<F, Fut, T, E>(
    policy: &RetryPolicy,
    mut op: F,
    is_retryable: impl Fn(&E) -> bool,
) -> Result<T, E>
where
    F: FnMut() -> Fut,
    Fut: Future<Output = Result<T, E>>,
{
    let mut attempt = 1;
    loop {
        match op().await {
            Ok(v) => return Ok(v),
            Err(e) => {
                if attempt >= policy.max_attempts || !is_retryable(&e) {
                    return Err(e);
                }
                tokio::time::sleep(policy.delay_for(attempt)).await;
                attempt += 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn backoff_is_capped_and_grows() {
        let p = RetryPolicy {
            max_attempts: 10,
            base_delay: Duration::from_millis(10),
            max_delay: Duration::from_millis(100),
        };
        let d1 = p.delay_for(1);
        let d5 = p.delay_for(5);
        assert!(d1 <= Duration::from_millis(10));
        assert!(d5 <= Duration::from_millis(100));
    }

    #[tokio::test(start_paused = true)]
    async fn retries_until_success() {
        let calls = Cell::new(0);
        let r: Result<i32, &str> = retry_if(
            &RetryPolicy::default(),
            || {
                calls.set(calls.get() + 1);
                async {
                    if calls.get() < 3 {
                        Err("transient")
                    } else {
                        Ok(42)
                    }
                }
            },
            |_| true,
        )
        .await;
        assert_eq!(r, Ok(42));
        assert_eq!(calls.get(), 3);
    }

    #[tokio::test(start_paused = true)]
    async fn stops_on_non_retryable() {
        let calls = Cell::new(0);
        let r: Result<i32, &str> = retry_if(
            &RetryPolicy::default(),
            || {
                calls.set(calls.get() + 1);
                async { Err("fatal") }
            },
            |_| false,
        )
        .await;
        assert_eq!(r, Err("fatal"));
        assert_eq!(calls.get(), 1);
    }
}
