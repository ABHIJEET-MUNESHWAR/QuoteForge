use serde::{Deserialize, Serialize};

use crate::error::InvalidInput;
use crate::units::{Price, Quantity};

/// Book side.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    Bid,
    Ask,
}

impl Side {
    /// Stable wire code.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Bid => "bid",
            Self::Ask => "ask",
        }
    }
}

/// A single aggregated price level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PriceLevel {
    pub price: Price,
    pub size: Quantity,
}

impl PriceLevel {
    /// Construct a level.
    #[must_use]
    pub const fn new(price: Price, size: Quantity) -> Self {
        Self { price, size }
    }
}

/// An L2 order-book snapshot for one instrument on one venue.
///
/// Bids are stored descending (best first), asks ascending (best first).
/// The constructor enforces both orderings and that the book is not crossed,
/// so downstream quoting math can trust the top of book unconditionally.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrderBook {
    bids: Vec<PriceLevel>,
    asks: Vec<PriceLevel>,
}

impl OrderBook {
    /// Build a validated book.
    ///
    /// # Errors
    /// - [`InvalidInput::BadBook`] if a side is empty or mis-sorted.
    /// - [`InvalidInput::CrossedBook`] if best bid >= best ask.
    pub fn new(bids: Vec<PriceLevel>, asks: Vec<PriceLevel>) -> Result<Self, InvalidInput> {
        if bids.is_empty() || asks.is_empty() {
            return Err(InvalidInput::BadBook);
        }
        if !is_sorted(&bids, Side::Bid) || !is_sorted(&asks, Side::Ask) {
            return Err(InvalidInput::BadBook);
        }
        let bid = bids[0].price.ticks();
        let ask = asks[0].price.ticks();
        if bid >= ask {
            return Err(InvalidInput::CrossedBook { bid, ask });
        }
        Ok(Self { bids, asks })
    }

    /// Best (highest) bid level.
    #[must_use]
    pub fn best_bid(&self) -> PriceLevel {
        self.bids[0]
    }

    /// Best (lowest) ask level.
    #[must_use]
    pub fn best_ask(&self) -> PriceLevel {
        self.asks[0]
    }

    /// All bid levels, best first.
    #[must_use]
    pub fn bids(&self) -> &[PriceLevel] {
        &self.bids
    }

    /// All ask levels, best first.
    #[must_use]
    pub fn asks(&self) -> &[PriceLevel] {
        &self.asks
    }

    /// Arithmetic mid price in ticks, rounded to nearest.
    #[must_use]
    pub fn mid_ticks(&self) -> i64 {
        let b = self.best_bid().price.ticks();
        let a = self.best_ask().price.ticks();
        (b + a + 1) / 2
    }

    /// Size-weighted micro-price in ticks (Gatheral micro-price approximation).
    ///
    /// `microprice = (bid_px * ask_sz + ask_px * bid_sz) / (bid_sz + ask_sz)`.
    /// Heavier size on the bid pulls the fair value toward the ask and vice
    /// versa, capturing short-term order-flow pressure. Pure integer math with
    /// round-to-nearest.
    #[must_use]
    pub fn microprice_ticks(&self) -> i64 {
        let bid = self.best_bid();
        let ask = self.best_ask();
        let bp = bid.price.ticks();
        let ap = ask.price.ticks();
        let bs = bid.size.lots();
        let as_ = ask.size.lots();
        let num = bp * as_ + ap * bs;
        let den = bs + as_;
        (num + den / 2) / den
    }

    /// Quoted spread in basis points of the mid, rounded to nearest.
    #[must_use]
    pub fn spread_bps(&self) -> i64 {
        let spread = self.best_ask().price.ticks() - self.best_bid().price.ticks();
        let mid = self.mid_ticks();
        (spread * crate::units::Bps::SCALE + mid / 2) / mid
    }
}

fn is_sorted(levels: &[PriceLevel], side: Side) -> bool {
    levels.windows(2).all(|w| match side {
        Side::Bid => w[0].price >= w[1].price,
        Side::Ask => w[0].price <= w[1].price,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn px(t: i64) -> Price {
        Price::new(t).unwrap()
    }
    fn qty(l: i64) -> Quantity {
        Quantity::new(l).unwrap()
    }

    fn book() -> OrderBook {
        OrderBook::new(
            vec![
                PriceLevel::new(px(100), qty(10)),
                PriceLevel::new(px(99), qty(5)),
            ],
            vec![
                PriceLevel::new(px(102), qty(10)),
                PriceLevel::new(px(103), qty(5)),
            ],
        )
        .unwrap()
    }

    #[test]
    fn rejects_crossed_and_unsorted() {
        // crossed
        assert!(matches!(
            OrderBook::new(
                vec![PriceLevel::new(px(105), qty(1))],
                vec![PriceLevel::new(px(102), qty(1))]
            ),
            Err(InvalidInput::CrossedBook { .. })
        ));
        // unsorted bids
        assert!(OrderBook::new(
            vec![
                PriceLevel::new(px(99), qty(1)),
                PriceLevel::new(px(100), qty(1))
            ],
            vec![PriceLevel::new(px(102), qty(1))]
        )
        .is_err());
        // empty
        assert!(OrderBook::new(vec![], vec![PriceLevel::new(px(102), qty(1))]).is_err());
    }

    #[test]
    fn mid_and_microprice() {
        let b = book();
        assert_eq!(b.mid_ticks(), 101); // (100+102)/2
                                        // microprice: (100*10 + 102*10)/(10+10) = 101
        assert_eq!(b.microprice_ticks(), 101);
    }

    #[test]
    fn microprice_skews_with_imbalance() {
        let b = OrderBook::new(
            vec![PriceLevel::new(px(100), qty(30))],
            vec![PriceLevel::new(px(102), qty(10))],
        )
        .unwrap();
        // (100*10 + 102*30)/40 = (1000+3060)/40 = 4060/40 = 101.5 -> 102
        assert_eq!(b.microprice_ticks(), 102);
    }

    #[test]
    fn spread_bps_computed() {
        let b = book();
        // spread 2 ticks, mid 101 -> 2*10000/101 ~= 198
        assert_eq!(b.spread_bps(), 198);
    }
}
