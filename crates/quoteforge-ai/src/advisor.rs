use async_trait::async_trait;
use quoteforge_core::QuoteAdvice;
use quoteforge_types::Bps;

/// Signals the advisor reasons over to recommend a defensive spread.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdvisoryInput {
    /// Current quoted spread of the venue book, in bps.
    pub spread_bps: i64,
    /// Feed-handler latency in nanoseconds.
    pub feed_latency_nanos: i64,
    /// Current signed inventory.
    pub inventory: i64,
    /// Absolute inventory limit.
    pub max_inventory: i64,
}

/// Where a piece of advice came from (for observability).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdviceSource {
    Heuristic,
    Llm,
    LlmFallback,
}

impl AdviceSource {
    /// Metric/log name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Heuristic => "heuristic",
            Self::Llm => "llm",
            Self::LlmFallback => "llm_fallback",
        }
    }
}

/// Produces spread advice for the engine.
#[async_trait]
pub trait QuoteAdvisor: Send + Sync {
    /// Recommend how much extra half-spread (bps) to quote.
    async fn advise(&self, input: AdvisoryInput) -> (QuoteAdvice, AdviceSource);
}

/// Deterministic, always-available advisor.
///
/// Widens the spread when the feed is getting stale or inventory is close to
/// the limit — the two situations where a market maker most wants a cushion.
#[derive(Debug, Clone, Default)]
pub struct HeuristicAdvisor;

impl HeuristicAdvisor {
    /// The pure scoring rule, exposed for reuse by the LLM fallback.
    #[must_use]
    pub fn score(input: AdvisoryInput) -> QuoteAdvice {
        let mut extra = 0i64;

        // Latency cushion: +2 bps per 10ms of feed latency, capped at 20.
        let latency_ms = input.feed_latency_nanos / 1_000_000;
        extra += (latency_ms / 10 * 2).min(20);

        // Inventory cushion: as |inventory| approaches the limit, widen up to 15 bps.
        if input.max_inventory > 0 {
            let util = input.inventory.unsigned_abs() as i64 * 100 / input.max_inventory;
            if util >= 50 {
                extra += ((util - 50) * 15 / 50).min(15);
            }
        }

        QuoteAdvice {
            extra_half_spread_bps: Bps::new(extra),
        }
    }
}

#[async_trait]
impl QuoteAdvisor for HeuristicAdvisor {
    async fn advise(&self, input: AdvisoryInput) -> (QuoteAdvice, AdviceSource) {
        (Self::score(input), AdviceSource::Heuristic)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn neutral_when_calm() {
        let a = HeuristicAdvisor;
        let (advice, src) = a
            .advise(AdvisoryInput {
                spread_bps: 10,
                feed_latency_nanos: 0,
                inventory: 0,
                max_inventory: 100,
            })
            .await;
        assert_eq!(advice.extra_half_spread_bps.value(), 0);
        assert_eq!(src, AdviceSource::Heuristic);
    }

    #[tokio::test]
    async fn widens_on_latency_and_inventory() {
        let calm = HeuristicAdvisor::score(AdvisoryInput {
            spread_bps: 10,
            feed_latency_nanos: 0,
            inventory: 0,
            max_inventory: 100,
        });
        let stressed = HeuristicAdvisor::score(AdvisoryInput {
            spread_bps: 10,
            feed_latency_nanos: 40_000_000,
            inventory: 90,
            max_inventory: 100,
        });
        assert!(stressed.extra_half_spread_bps.value() > calm.extra_half_spread_bps.value());
    }
}
