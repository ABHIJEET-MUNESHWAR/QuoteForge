use serde::{Deserialize, Serialize};

use crate::book::OrderBook;
use crate::units::{Symbol, VenueId};

/// A normalized market-data update: a full L2 snapshot for one instrument on
/// one venue, stamped with the venue's event time and our local receive time
/// (both in nanoseconds since the Unix epoch).
///
/// Keeping both timestamps is what makes latency-path analysis possible: the
/// gap between `exchange_ts_nanos` and `recv_ts_nanos` is the feed-handler
/// latency the engine reacts to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarketTick {
    pub venue: VenueId,
    pub symbol: Symbol,
    pub book: OrderBook,
    pub exchange_ts_nanos: i64,
    pub recv_ts_nanos: i64,
}

impl MarketTick {
    /// Construct a tick.
    #[must_use]
    pub const fn new(
        venue: VenueId,
        symbol: Symbol,
        book: OrderBook,
        exchange_ts_nanos: i64,
        recv_ts_nanos: i64,
    ) -> Self {
        Self {
            venue,
            symbol,
            book,
            exchange_ts_nanos,
            recv_ts_nanos,
        }
    }

    /// Feed-handler latency in nanoseconds (`recv - exchange`), clamped at 0.
    #[must_use]
    pub const fn feed_latency_nanos(&self) -> i64 {
        let d = self.recv_ts_nanos - self.exchange_ts_nanos;
        if d < 0 {
            0
        } else {
            d
        }
    }
}
