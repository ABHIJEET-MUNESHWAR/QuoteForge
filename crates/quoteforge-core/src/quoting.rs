use quoteforge_types::{Bps, OrderBook, Price, Quantity, Quote, QuoteId, RiskLimits};

/// Advice that can widen (never tighten below the floor) the quoted spread.
///
/// This is the seam where an agentic risk advisor plugs in: it may ask the
/// engine to quote defensively (extra half-spread) but can **never** override
/// the hard risk limits or tighten inside the configured floor — the model
/// fails safe.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct QuoteAdvice {
    /// Additional half-spread in bps to apply on top of the configured floor.
    pub extra_half_spread_bps: Bps,
}

impl QuoteAdvice {
    /// Neutral advice (no widening).
    #[must_use]
    pub const fn neutral() -> Self {
        Self {
            extra_half_spread_bps: Bps::new(0),
        }
    }
}

/// Compute a risk-adjusted two-sided quote from the current book.
///
/// Pure and deterministic. Steps:
/// 1. Fair value = size-weighted micro-price.
/// 2. Reservation price = fair shifted against inventory (inventory skew),
///    so a long book lowers quotes to lean the fill flow toward selling.
/// 3. Bid/ask placed a half-spread around the reservation price, where the
///    half-spread is `max(floor, floor + advice)`.
/// 4. Hard inventory guards pull the side that would grow the position past
///    the limit.
///
/// Complexity: O(1).
#[must_use]
pub fn compute_quote(
    book: &OrderBook,
    inventory: i64,
    limits: &RiskLimits,
    advice: &QuoteAdvice,
    id: u64,
) -> Quote {
    let fair = book.microprice_ticks();

    // Inventory skew: shift the reservation price against the position.
    let skew_bps = limits.skew_bps_per_lot.value().saturating_mul(inventory);
    let skew_ticks = Bps::new(skew_bps).apply(fair);
    let reservation = fair - skew_ticks;

    // Half-spread floor plus any advisory widening (clamped non-negative).
    let extra = advice.extra_half_spread_bps.value().max(0);
    let half_bps = limits.min_half_spread_bps.value().max(0) + extra;
    let half_ticks = Bps::new(half_bps).apply(fair).max(1);

    let bid_ticks = reservation - half_ticks;
    let ask_ticks = reservation + half_ticks;

    let at_long = inventory >= limits.max_inventory;
    let at_short = inventory <= -limits.max_inventory;

    let (bid_price, bid_size) = if at_long {
        (None, None)
    } else {
        match Price::new(bid_ticks) {
            Ok(p) => (Some(p), Some(limits.clip)),
            Err(_) => (None, None),
        }
    };

    let (ask_price, ask_size) = if at_short {
        (None, None)
    } else {
        match Price::new(ask_ticks) {
            Ok(p) => (Some(p), Some(limits.clip)),
            Err(_) => (None, None),
        }
    };

    Quote {
        id: QuoteId(id),
        bid_price,
        bid_size,
        ask_price,
        ask_size,
    }
}

#[allow(dead_code)]
fn _assert_clip(_: Quantity) {}

#[cfg(test)]
mod tests {
    use super::*;
    use quoteforge_types::PriceLevel;

    fn px(t: i64) -> Price {
        Price::new(t).unwrap()
    }
    fn qty(l: i64) -> Quantity {
        Quantity::new(l).unwrap()
    }

    fn balanced_book() -> OrderBook {
        OrderBook::new(
            vec![PriceLevel::new(px(10_000), qty(10))],
            vec![PriceLevel::new(px(10_020), qty(10))],
        )
        .unwrap()
    }

    #[test]
    fn flat_inventory_symmetric_quote() {
        let limits = RiskLimits::sample();
        let q = compute_quote(&balanced_book(), 0, &limits, &QuoteAdvice::neutral(), 1);
        // fair = 10010, half = 5bps of 10010 ~= 5 ticks
        assert!(q.has_bid() && q.has_ask());
        let bid = q.bid_price.unwrap().ticks();
        let ask = q.ask_price.unwrap().ticks();
        assert_eq!(
            10_010 - bid,
            ask - 10_010,
            "symmetric around fair when flat"
        );
        assert!(bid < ask);
    }

    #[test]
    fn long_inventory_skews_quotes_down() {
        let limits = RiskLimits::sample();
        let flat = compute_quote(&balanced_book(), 0, &limits, &QuoteAdvice::neutral(), 1);
        let long = compute_quote(&balanced_book(), 20, &limits, &QuoteAdvice::neutral(), 2);
        assert!(long.ask_price.unwrap().ticks() < flat.ask_price.unwrap().ticks());
        assert!(long.bid_price.unwrap().ticks() < flat.bid_price.unwrap().ticks());
    }

    #[test]
    fn pulls_bid_at_long_limit() {
        let limits = RiskLimits::sample();
        let q = compute_quote(
            &balanced_book(),
            limits.max_inventory,
            &limits,
            &QuoteAdvice::neutral(),
            1,
        );
        assert!(!q.has_bid(), "must stop buying at long limit");
        assert!(q.has_ask());
    }

    #[test]
    fn pulls_ask_at_short_limit() {
        let limits = RiskLimits::sample();
        let q = compute_quote(
            &balanced_book(),
            -limits.max_inventory,
            &limits,
            &QuoteAdvice::neutral(),
            1,
        );
        assert!(!q.has_ask(), "must stop selling at short limit");
        assert!(q.has_bid());
    }

    #[test]
    fn advice_widens_spread() {
        let limits = RiskLimits::sample();
        let base = compute_quote(&balanced_book(), 0, &limits, &QuoteAdvice::neutral(), 1);
        let wide = compute_quote(
            &balanced_book(),
            0,
            &limits,
            &QuoteAdvice {
                extra_half_spread_bps: Bps::new(20),
            },
            2,
        );
        let base_spread = base.ask_price.unwrap().ticks() - base.bid_price.unwrap().ticks();
        let wide_spread = wide.ask_price.unwrap().ticks() - wide.bid_price.unwrap().ticks();
        assert!(wide_spread > base_spread);
    }
}
