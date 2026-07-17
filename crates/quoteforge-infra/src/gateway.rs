use std::sync::atomic::{AtomicU64, Ordering};

use async_trait::async_trait;
use quoteforge_core::{OrderGateway, PortError};
use quoteforge_types::{Quote, Symbol, VenueId};

/// A simulated order gateway for tests and the local simulator.
///
/// It can be configured to fail the first `fail_until` attempts (to exercise
/// retry + circuit-breaker paths) or to always fail. Successful placements are
/// counted so tests can assert on order flow.
#[derive(Debug)]
pub struct SimOrderGateway {
    attempts: AtomicU64,
    placed: AtomicU64,
    fail_until: u64,
    always_fail: bool,
}

impl SimOrderGateway {
    /// A gateway that always accepts quotes.
    #[must_use]
    pub fn accepting() -> Self {
        Self {
            attempts: AtomicU64::new(0),
            placed: AtomicU64::new(0),
            fail_until: 0,
            always_fail: false,
        }
    }

    /// A gateway that fails the first `n` attempts, then accepts.
    #[must_use]
    pub fn flaky(n: u64) -> Self {
        Self {
            attempts: AtomicU64::new(0),
            placed: AtomicU64::new(0),
            fail_until: n,
            always_fail: false,
        }
    }

    /// A gateway that always rejects (drives the breaker open).
    #[must_use]
    pub fn failing() -> Self {
        Self {
            attempts: AtomicU64::new(0),
            placed: AtomicU64::new(0),
            fail_until: 0,
            always_fail: true,
        }
    }

    /// Number of successfully placed quotes.
    #[must_use]
    pub fn placed(&self) -> u64 {
        self.placed.load(Ordering::Relaxed)
    }
}

#[async_trait]
impl OrderGateway for SimOrderGateway {
    async fn place_quote(
        &self,
        _venue: &VenueId,
        _symbol: &Symbol,
        _quote: &Quote,
    ) -> Result<(), PortError> {
        let attempt = self.attempts.fetch_add(1, Ordering::Relaxed) + 1;
        if self.always_fail {
            return Err(PortError::Unavailable("sim gateway down".into()));
        }
        if attempt <= self.fail_until {
            return Err(PortError::Unavailable("sim transient failure".into()));
        }
        self.placed.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use quoteforge_types::{Price, Quantity, QuoteId};

    fn quote() -> Quote {
        Quote::new(
            QuoteId::new(1),
            Some(Price::new(100).unwrap()),
            Some(Quantity::new(1).unwrap()),
            Some(Price::new(102).unwrap()),
            Some(Quantity::new(1).unwrap()),
        )
    }

    #[tokio::test]
    async fn flaky_gateway_recovers() {
        let gw = SimOrderGateway::flaky(2);
        let v = VenueId::new("sim").unwrap();
        let s = Symbol::new("BTC-USD").unwrap();
        assert!(gw.place_quote(&v, &s, &quote()).await.is_err());
        assert!(gw.place_quote(&v, &s, &quote()).await.is_err());
        assert!(gw.place_quote(&v, &s, &quote()).await.is_ok());
        assert_eq!(gw.placed(), 1);
    }
}
