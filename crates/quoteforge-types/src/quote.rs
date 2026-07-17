use serde::{Deserialize, Serialize};

use crate::units::{Price, Quantity};

/// Monotonic quote identifier assigned by the engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct QuoteId(pub u64);

impl QuoteId {
    /// Construct a quote id.
    #[must_use]
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    /// The raw id value.
    #[must_use]
    pub const fn value(self) -> u64 {
        self.0
    }
}

/// A two-sided quote the engine wants resting in the book.
///
/// Both sides are optional so the engine can pull one side under inventory
/// pressure (e.g. stop bidding when long past the limit) while keeping the
/// other live.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Quote {
    pub id: QuoteId,
    pub bid_price: Option<Price>,
    pub bid_size: Option<Quantity>,
    pub ask_price: Option<Price>,
    pub ask_size: Option<Quantity>,
}

impl Quote {
    /// Construct a two-sided quote.
    #[must_use]
    pub const fn new(
        id: QuoteId,
        bid_price: Option<Price>,
        bid_size: Option<Quantity>,
        ask_price: Option<Price>,
        ask_size: Option<Quantity>,
    ) -> Self {
        Self {
            id,
            bid_price,
            bid_size,
            ask_price,
            ask_size,
        }
    }

    /// Whether the quote has a live bid.
    #[must_use]
    pub const fn has_bid(&self) -> bool {
        self.bid_price.is_some() && self.bid_size.is_some()
    }

    /// Whether the quote has a live ask.
    #[must_use]
    pub const fn has_ask(&self) -> bool {
        self.ask_price.is_some() && self.ask_size.is_some()
    }

    /// Whether the quote is fully pulled (no live side).
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        !self.has_bid() && !self.has_ask()
    }
}
