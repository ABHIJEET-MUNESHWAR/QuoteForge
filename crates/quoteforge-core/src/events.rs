use quoteforge_types::{Quote, Side, Symbol, VenueId};
use serde::{Deserialize, Serialize};

/// Domain events emitted by the quoting engine, for the read/subscription side
/// (CQRS): the write path mutates inventory + sends orders, the read path
/// projects these events to clients and metrics.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum QuoteEvent {
    /// A fresh two-sided quote was placed.
    Quoted {
        venue: VenueId,
        symbol: Symbol,
        quote: Quote,
        mid_ticks: i64,
        feed_latency_nanos: i64,
    },
    /// One or both sides were pulled (stale feed, risk limit, kill switch).
    Pulled {
        venue: VenueId,
        symbol: Symbol,
        reason: String,
    },
    /// A fill updated our inventory.
    Filled {
        venue: VenueId,
        symbol: Symbol,
        side: Side,
        size: i64,
        position: i64,
    },
    /// The engine rejected a tick.
    Rejected {
        venue: VenueId,
        symbol: Symbol,
        reason: String,
    },
}

impl QuoteEvent {
    /// Discriminant name for metrics/logging.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Quoted { .. } => "quoted",
            Self::Pulled { .. } => "pulled",
            Self::Filled { .. } => "filled",
            Self::Rejected { .. } => "rejected",
        }
    }
}
