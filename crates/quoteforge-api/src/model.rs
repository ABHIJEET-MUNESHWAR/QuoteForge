use async_graphql::{Enum, InputObject, SimpleObject};
use quoteforge_core::QuoteEvent;
use quoteforge_types::{MarketTick, PriceLevel, Quote, Side};

/// Book side (GraphQL enum).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Enum)]
pub enum GqlSide {
    Bid,
    Ask,
}

impl From<GqlSide> for Side {
    fn from(s: GqlSide) -> Self {
        match s {
            GqlSide::Bid => Self::Bid,
            GqlSide::Ask => Self::Ask,
        }
    }
}

impl From<Side> for GqlSide {
    fn from(s: Side) -> Self {
        match s {
            Side::Bid => Self::Bid,
            Side::Ask => Self::Ask,
        }
    }
}

/// A single price level.
#[derive(Debug, Clone, SimpleObject)]
pub struct GqlLevel {
    pub price: i64,
    pub size: i64,
}

impl From<PriceLevel> for GqlLevel {
    fn from(l: PriceLevel) -> Self {
        Self {
            price: l.price.ticks(),
            size: l.size.lots(),
        }
    }
}

/// A normalized book snapshot with derived analytics.
#[derive(Debug, Clone, SimpleObject)]
pub struct GqlBook {
    pub venue: String,
    pub symbol: String,
    pub bids: Vec<GqlLevel>,
    pub asks: Vec<GqlLevel>,
    pub mid_ticks: i64,
    pub microprice_ticks: i64,
    pub spread_bps: i64,
    pub feed_latency_nanos: i64,
}

impl From<MarketTick> for GqlBook {
    fn from(t: MarketTick) -> Self {
        Self {
            venue: t.venue.as_str().to_string(),
            symbol: t.symbol.as_str().to_string(),
            bids: t.book.bids().iter().copied().map(Into::into).collect(),
            asks: t.book.asks().iter().copied().map(Into::into).collect(),
            mid_ticks: t.book.mid_ticks(),
            microprice_ticks: t.book.microprice_ticks(),
            spread_bps: t.book.spread_bps(),
            feed_latency_nanos: t.feed_latency_nanos(),
        }
    }
}

/// A two-sided quote.
#[derive(Debug, Clone, SimpleObject)]
pub struct GqlQuote {
    pub id: u64,
    pub bid_price: Option<i64>,
    pub bid_size: Option<i64>,
    pub ask_price: Option<i64>,
    pub ask_size: Option<i64>,
}

impl From<Quote> for GqlQuote {
    fn from(q: Quote) -> Self {
        Self {
            id: q.id.value(),
            bid_price: q.bid_price.map(|p| p.ticks()),
            bid_size: q.bid_size.map(|s| s.lots()),
            ask_price: q.ask_price.map(|p| p.ticks()),
            ask_size: q.ask_size.map(|s| s.lots()),
        }
    }
}

/// The outcome of ingesting a tick.
#[derive(Debug, Clone, SimpleObject)]
pub struct QuoteOutcomeGql {
    pub quote: Option<GqlQuote>,
    pub pulled: bool,
    pub advice_source: String,
    pub extra_half_spread_bps: i64,
}

/// A domain event, flattened for the wire.
#[derive(Debug, Clone, SimpleObject)]
pub struct GqlEvent {
    pub kind: String,
    pub venue: String,
    pub symbol: String,
    pub reason: Option<String>,
    pub mid_ticks: Option<i64>,
    pub feed_latency_nanos: Option<i64>,
    pub side: Option<GqlSide>,
    pub size: Option<i64>,
    pub position: Option<i64>,
    pub quote: Option<GqlQuote>,
}

impl From<QuoteEvent> for GqlEvent {
    fn from(e: QuoteEvent) -> Self {
        let kind = e.kind().to_string();
        match e {
            QuoteEvent::Quoted {
                venue,
                symbol,
                quote,
                mid_ticks,
                feed_latency_nanos,
            } => Self {
                kind,
                venue: venue.as_str().to_string(),
                symbol: symbol.as_str().to_string(),
                reason: None,
                mid_ticks: Some(mid_ticks),
                feed_latency_nanos: Some(feed_latency_nanos),
                side: None,
                size: None,
                position: None,
                quote: Some(quote.into()),
            },
            QuoteEvent::Pulled {
                venue,
                symbol,
                reason,
            } => Self {
                kind,
                venue: venue.as_str().to_string(),
                symbol: symbol.as_str().to_string(),
                reason: Some(reason),
                mid_ticks: None,
                feed_latency_nanos: None,
                side: None,
                size: None,
                position: None,
                quote: None,
            },
            QuoteEvent::Filled {
                venue,
                symbol,
                side,
                size,
                position,
            } => Self {
                kind,
                venue: venue.as_str().to_string(),
                symbol: symbol.as_str().to_string(),
                reason: None,
                mid_ticks: None,
                feed_latency_nanos: None,
                side: Some(side.into()),
                size: Some(size),
                position: Some(position),
                quote: None,
            },
            QuoteEvent::Rejected {
                venue,
                symbol,
                reason,
            } => Self {
                kind,
                venue: venue.as_str().to_string(),
                symbol: symbol.as_str().to_string(),
                reason: Some(reason),
                mid_ticks: None,
                feed_latency_nanos: None,
                side: None,
                size: None,
                position: None,
                quote: None,
            },
        }
    }
}

/// Aggregate service stats.
#[derive(Debug, Clone, SimpleObject)]
pub struct Stats {
    pub tracked_instruments: usize,
    pub breaker_state: String,
    pub halted: bool,
}

/// One side level for tick ingestion.
#[derive(Debug, Clone, InputObject)]
pub struct LevelInput {
    pub price: i64,
    pub size: i64,
}

/// Input for ingesting a market tick.
#[derive(Debug, Clone, InputObject)]
pub struct IngestTickInput {
    pub venue: String,
    pub symbol: String,
    pub bids: Vec<LevelInput>,
    pub asks: Vec<LevelInput>,
    pub exchange_ts_nanos: i64,
    pub recv_ts_nanos: i64,
}
