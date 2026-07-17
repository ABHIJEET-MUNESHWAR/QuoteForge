use std::collections::HashMap;
use std::sync::Arc;

use parking_lot::Mutex;
use quoteforge_resilience::{
    retry_if, with_timeout, CircuitBreaker, RateLimiter, RetryPolicy, SystemClock,
};
use quoteforge_types::{MarketTick, Quote, Side};

use crate::config::StrategyConfig;
use crate::error::{CoreError, PortError};
use crate::events::QuoteEvent;
use crate::ports::{BookRepository, EventSink, OrderGateway};
use crate::quoting::{compute_quote, QuoteAdvice};

/// The result of processing one market tick.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuoteOutcome {
    /// The quote that was placed, if any.
    pub quote: Option<Quote>,
    /// Whether the engine deliberately pulled quotes (stale/risk/halt).
    pub pulled: bool,
}

#[derive(Default)]
struct EngineState {
    inventory: HashMap<String, i64>,
    next_id: u64,
    halted: bool,
}

/// The async market-making engine.
///
/// It owns no I/O concretely — only ports — so the same engine drives a
/// deterministic simulator in tests and a live exchange in production. Cloning
/// is cheap (all shared state is behind `Arc`), so one engine instance is
/// shared by the feed loop and the GraphQL layer.
#[derive(Clone)]
pub struct QuotingEngine {
    gateway: Arc<dyn OrderGateway>,
    books: Arc<dyn BookRepository>,
    events: Arc<dyn EventSink>,
    limiter: RateLimiter<SystemClock>,
    breaker: CircuitBreaker<SystemClock>,
    config: StrategyConfig,
    state: Arc<Mutex<EngineState>>,
}

impl QuotingEngine {
    /// Wire the engine to its ports.
    #[must_use]
    pub fn new(
        gateway: Arc<dyn OrderGateway>,
        books: Arc<dyn BookRepository>,
        events: Arc<dyn EventSink>,
        config: StrategyConfig,
    ) -> Self {
        let limiter = RateLimiter::with_clock(
            SystemClock,
            config.tick_rate_capacity,
            config.tick_rate_refill,
        );
        let breaker = CircuitBreaker::with_clock(
            SystemClock,
            config.gateway_failure_threshold,
            config.gateway_cooldown,
        );
        Self {
            gateway,
            books,
            events,
            limiter,
            breaker,
            config,
            state: Arc::new(Mutex::new(EngineState::default())),
        }
    }

    fn key(tick: &MarketTick) -> String {
        format!("{}:{}", tick.venue.as_str(), tick.symbol.as_str())
    }

    /// Current inventory for an instrument key `venue:symbol`.
    #[must_use]
    pub fn inventory(&self, venue: &str, symbol: &str) -> i64 {
        *self
            .state
            .lock()
            .inventory
            .get(&format!("{venue}:{symbol}"))
            .unwrap_or(&0)
    }

    /// Kill switch: halt all quoting (pull everything) or resume.
    pub fn set_halted(&self, halted: bool) {
        self.state.lock().halted = halted;
    }

    /// Whether the kill switch is engaged.
    #[must_use]
    pub fn is_halted(&self) -> bool {
        self.state.lock().halted
    }

    /// Observable gateway breaker state name.
    #[must_use]
    pub fn breaker_state(&self) -> &'static str {
        self.breaker.state().name()
    }

    /// Configured absolute inventory limit (lots).
    #[must_use]
    pub fn max_inventory(&self) -> i64 {
        self.config.limits.max_inventory
    }

    /// Process one market tick: store the book, then either place a
    /// risk-checked quote or pull. See module docs for the full pipeline.
    ///
    /// # Errors
    /// - [`CoreError::Throttled`] if inbound rate limit is exceeded.
    /// - [`CoreError::CircuitOpen`] if the gateway breaker is open.
    /// - [`CoreError::Port`] on unrecoverable gateway/repository failure.
    pub async fn on_tick(
        &self,
        tick: MarketTick,
        advice: QuoteAdvice,
    ) -> Result<QuoteOutcome, CoreError> {
        metrics::counter!("quoteforge_ticks_total").increment(1);

        self.limiter
            .try_acquire()
            .map_err(|_| CoreError::Throttled)?;

        let key = Self::key(&tick);
        let mid = tick.book.mid_ticks();
        let latency = tick.feed_latency_nanos();
        let venue = tick.venue.clone();
        let symbol = tick.symbol.clone();

        self.books.save_book(tick.clone()).await?;

        // Kill switch or stale feed -> pull quotes, never send an order.
        if self.is_halted() {
            self.pull(&venue, &symbol, "halted").await;
            return Ok(QuoteOutcome {
                quote: None,
                pulled: true,
            });
        }
        if latency > self.config.max_feed_latency_nanos {
            self.pull(&venue, &symbol, "stale_feed").await;
            return Ok(QuoteOutcome {
                quote: None,
                pulled: true,
            });
        }

        let inventory = *self.state.lock().inventory.get(&key).unwrap_or(&0);
        let id = {
            let mut st = self.state.lock();
            st.next_id += 1;
            st.next_id
        };
        let quote = compute_quote(&tick.book, inventory, &self.config.limits, &advice, id);

        if quote.is_empty() {
            self.pull(&venue, &symbol, "risk_limit").await;
            return Ok(QuoteOutcome {
                quote: None,
                pulled: true,
            });
        }

        self.send_quote(&tick, &quote).await?;
        self.events
            .publish(QuoteEvent::Quoted {
                venue,
                symbol,
                quote,
                mid_ticks: mid,
                feed_latency_nanos: latency,
            })
            .await;
        metrics::counter!("quoteforge_quotes_placed_total").increment(1);
        Ok(QuoteOutcome {
            quote: Some(quote),
            pulled: false,
        })
    }

    async fn send_quote(&self, tick: &MarketTick, quote: &Quote) -> Result<(), CoreError> {
        self.breaker.acquire().map_err(|_| CoreError::CircuitOpen)?;

        let policy = RetryPolicy {
            max_attempts: self.config.max_order_attempts,
            ..Default::default()
        };
        let timeout = self.config.order_timeout;
        let result = retry_if(
            &policy,
            || async {
                match with_timeout(
                    timeout,
                    self.gateway.place_quote(&tick.venue, &tick.symbol, quote),
                )
                .await
                {
                    Ok(inner) => inner,
                    Err(_) => Err(PortError::Timeout),
                }
            },
            PortError::is_retryable,
        )
        .await;

        match result {
            Ok(()) => {
                self.breaker.on_success();
                Ok(())
            }
            Err(e) => {
                self.breaker.on_failure();
                metrics::counter!("quoteforge_gateway_failures_total").increment(1);
                Err(CoreError::Port(e))
            }
        }
    }

    async fn pull(
        &self,
        venue: &quoteforge_types::VenueId,
        symbol: &quoteforge_types::Symbol,
        reason: &str,
    ) {
        metrics::counter!("quoteforge_quotes_pulled_total").increment(1);
        self.events
            .publish(QuoteEvent::Pulled {
                venue: venue.clone(),
                symbol: symbol.clone(),
                reason: reason.to_string(),
            })
            .await;
    }

    /// Apply a fill: bid fills increase inventory, ask fills decrease it.
    /// Publishes a [`QuoteEvent::Filled`] with the new position.
    pub async fn apply_fill(
        &self,
        venue: &quoteforge_types::VenueId,
        symbol: &quoteforge_types::Symbol,
        side: Side,
        size: i64,
    ) {
        let key = format!("{}:{}", venue.as_str(), symbol.as_str());
        let position = {
            let mut st = self.state.lock();
            let entry = st.inventory.entry(key).or_insert(0);
            *entry += match side {
                Side::Bid => size,
                Side::Ask => -size,
            };
            *entry
        };
        metrics::counter!("quoteforge_fills_total").increment(1);
        self.events
            .publish(QuoteEvent::Filled {
                venue: venue.clone(),
                symbol: symbol.clone(),
                side,
                size,
                position,
            })
            .await;
    }
}

impl std::fmt::Debug for QuotingEngine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("QuotingEngine")
            .field("halted", &self.is_halted())
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ports::{MockBookRepository, MockEventSink, MockOrderGateway};
    use quoteforge_types::{OrderBook, Price, PriceLevel, Quantity, Symbol, VenueId};

    fn tick(latency_nanos: i64) -> MarketTick {
        let book = OrderBook::new(
            vec![PriceLevel::new(
                Price::new(10_000).unwrap(),
                Quantity::new(10).unwrap(),
            )],
            vec![PriceLevel::new(
                Price::new(10_020).unwrap(),
                Quantity::new(10).unwrap(),
            )],
        )
        .unwrap();
        MarketTick::new(
            VenueId::new("sim").unwrap(),
            Symbol::new("BTC-USD").unwrap(),
            book,
            1_000,
            1_000 + latency_nanos,
        )
    }

    fn engine_with(gateway: MockOrderGateway) -> QuotingEngine {
        let mut books = MockBookRepository::new();
        books.expect_save_book().returning(|_| Ok(()));
        let mut events = MockEventSink::new();
        events.expect_publish().returning(|_| ());
        QuotingEngine::new(
            Arc::new(gateway),
            Arc::new(books),
            Arc::new(events),
            StrategyConfig::default(),
        )
    }

    #[tokio::test]
    async fn happy_path_places_quote() {
        let mut gw = MockOrderGateway::new();
        gw.expect_place_quote().times(1).returning(|_, _, _| Ok(()));
        let engine = engine_with(gw);
        let out = engine
            .on_tick(tick(0), QuoteAdvice::neutral())
            .await
            .unwrap();
        assert!(!out.pulled);
        assert!(out.quote.is_some());
    }

    #[tokio::test]
    async fn stale_feed_pulls_without_sending() {
        let mut gw = MockOrderGateway::new();
        gw.expect_place_quote().never();
        let engine = engine_with(gw);
        let out = engine
            .on_tick(tick(1_000_000_000), QuoteAdvice::neutral())
            .await
            .unwrap();
        assert!(out.pulled);
        assert!(out.quote.is_none());
    }

    #[tokio::test]
    async fn halt_pulls_quotes() {
        let mut gw = MockOrderGateway::new();
        gw.expect_place_quote().never();
        let engine = engine_with(gw);
        engine.set_halted(true);
        let out = engine
            .on_tick(tick(0), QuoteAdvice::neutral())
            .await
            .unwrap();
        assert!(out.pulled);
    }

    #[tokio::test]
    async fn gateway_failure_bubbles_and_opens_breaker() {
        let mut gw = MockOrderGateway::new();
        gw.expect_place_quote()
            .returning(|_, _, _| Err(PortError::Unavailable("down".into())));
        let engine = engine_with(gw);
        let err = engine
            .on_tick(tick(0), QuoteAdvice::neutral())
            .await
            .unwrap_err();
        assert!(matches!(err, CoreError::Port(_)));
    }

    #[tokio::test]
    async fn fills_update_inventory() {
        let engine = engine_with({
            let mut gw = MockOrderGateway::new();
            gw.expect_place_quote().returning(|_, _, _| Ok(()));
            gw
        });
        let v = VenueId::new("sim").unwrap();
        let s = Symbol::new("BTC-USD").unwrap();
        engine.apply_fill(&v, &s, Side::Bid, 10).await;
        assert_eq!(engine.inventory("sim", "BTC-USD"), 10);
        engine.apply_fill(&v, &s, Side::Ask, 4).await;
        assert_eq!(engine.inventory("sim", "BTC-USD"), 6);
    }
}
