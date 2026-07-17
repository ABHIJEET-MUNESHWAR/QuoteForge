use quoteforge_types::{MarketTick, OrderBook, Price, PriceLevel, Quantity, Symbol, VenueId};

/// A deterministic market-data feed generator.
///
/// The mid price follows a reproducible pseudo-random walk (a small LCG — **no**
/// `rand` dependency, so replays are bit-for-bit identical). Each tick yields a
/// non-crossed two-sided book with a small size imbalance, plus realistic
/// exchange/receive timestamps.
#[derive(Debug, Clone)]
pub struct SimFeed {
    venue: VenueId,
    symbol: Symbol,
    mid: i64,
    half_spread: i64,
    lot: i64,
    seq: u64,
    rng: u64,
    latency_nanos: i64,
}

impl SimFeed {
    /// Create a feed starting at `base_mid` ticks with a fixed seed.
    ///
    /// # Panics
    /// Panics if `venue`/`symbol` are not valid identifiers — callers pass
    /// static, known-good values.
    #[must_use]
    pub fn new(venue: &str, symbol: &str, base_mid: i64, seed: u64) -> Self {
        Self {
            venue: VenueId::new(venue).expect("valid venue"),
            symbol: Symbol::new(symbol).expect("valid symbol"),
            mid: base_mid,
            half_spread: 10,
            lot: 5,
            seq: 0,
            rng: seed | 1,
            latency_nanos: 250_000,
        }
    }

    fn next_rand(&mut self) -> i64 {
        // 64-bit LCG (Numerical Recipes constants), take a signed step in [-3, 3].
        self.rng = self
            .rng
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((self.rng >> 33) % 7) as i64 - 3
    }

    /// Produce the next tick, advancing the walk.
    ///
    /// # Panics
    /// Never in practice: the generated book is always valid by construction.
    #[must_use]
    pub fn next_tick(&mut self) -> MarketTick {
        self.seq += 1;
        self.mid = (self.mid + self.next_rand()).max(self.half_spread + 1);

        let imbalance = self.next_rand(); // skew the top-of-book sizes a little
        let bid_size = (self.lot + imbalance).max(1);
        let ask_size = (self.lot - imbalance).max(1);

        let book = OrderBook::new(
            vec![PriceLevel::new(
                Price::new(self.mid - self.half_spread).expect("positive bid"),
                Quantity::new(bid_size).expect("positive bid size"),
            )],
            vec![PriceLevel::new(
                Price::new(self.mid + self.half_spread).expect("positive ask"),
                Quantity::new(ask_size).expect("positive ask size"),
            )],
        )
        .expect("valid book");

        let exchange_ts = self.seq as i64 * 1_000_000;
        MarketTick::new(
            self.venue.clone(),
            self.symbol.clone(),
            book,
            exchange_ts,
            exchange_ts + self.latency_nanos,
        )
    }

    /// Collect `count` ticks.
    #[must_use]
    pub fn generate(&mut self, count: usize) -> Vec<MarketTick> {
        (0..count).map(|_| self.next_tick()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic_for_same_seed() {
        let a = SimFeed::new("sim", "BTC-USD", 10_000, 42).generate(50);
        let b = SimFeed::new("sim", "BTC-USD", 10_000, 42).generate(50);
        let mids_a: Vec<_> = a.iter().map(|t| t.book.mid_ticks()).collect();
        let mids_b: Vec<_> = b.iter().map(|t| t.book.mid_ticks()).collect();
        assert_eq!(mids_a, mids_b);
    }

    #[test]
    fn books_are_never_crossed() {
        let mut feed = SimFeed::new("sim", "BTC-USD", 10_000, 7);
        for tick in feed.generate(200) {
            assert!(tick.book.best_bid().price < tick.book.best_ask().price);
        }
    }
}
