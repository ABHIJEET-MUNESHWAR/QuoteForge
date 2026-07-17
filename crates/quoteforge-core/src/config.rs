use std::time::Duration;

use quoteforge_types::RiskLimits;

/// Strategy and resilience configuration for the quoting engine.
#[derive(Debug, Clone)]
pub struct StrategyConfig {
    /// Per-instrument risk guard rails.
    pub limits: RiskLimits,
    /// Maximum feed-handler latency (ns) before quotes are pulled as stale.
    pub max_feed_latency_nanos: i64,
    /// Inbound tick rate-limit capacity (tokens).
    pub tick_rate_capacity: f64,
    /// Inbound tick rate-limit refill (tokens/sec).
    pub tick_rate_refill: f64,
    /// Consecutive gateway failures before the breaker opens.
    pub gateway_failure_threshold: u32,
    /// Breaker open cooldown.
    pub gateway_cooldown: Duration,
    /// Per-order-send timeout.
    pub order_timeout: Duration,
    /// Max gateway send attempts.
    pub max_order_attempts: u32,
}

impl Default for StrategyConfig {
    fn default() -> Self {
        Self {
            limits: RiskLimits::sample(),
            max_feed_latency_nanos: 50_000_000, // 50ms
            tick_rate_capacity: 100_000.0,
            tick_rate_refill: 100_000.0,
            gateway_failure_threshold: 5,
            gateway_cooldown: Duration::from_secs(2),
            order_timeout: Duration::from_millis(200),
            max_order_attempts: 3,
        }
    }
}
