use async_trait::async_trait;
use futures::stream::BoxStream;
use mockall::automock;
use quoteforge_types::{MarketTick, Quote, Symbol, VenueId};

use crate::error::PortError;
use crate::events::QuoteEvent;

/// Stores the latest normalized book per (venue, symbol). The write path is the
/// feed handler; the read path serves the GraphQL book queries.
#[automock]
#[async_trait]
pub trait BookRepository: Send + Sync {
    /// Persist the latest snapshot for an instrument.
    async fn save_book(&self, tick: MarketTick) -> Result<(), PortError>;
    /// Fetch the latest snapshot for an instrument.
    async fn get_book(
        &self,
        venue: &VenueId,
        symbol: &Symbol,
    ) -> Result<Option<MarketTick>, PortError>;
    /// All latest snapshots (newest per instrument).
    async fn latest(&self) -> Result<Vec<MarketTick>, PortError>;
}

/// Sends quotes to a venue (cancel/replace semantics are the adapter's job).
#[automock]
#[async_trait]
pub trait OrderGateway: Send + Sync {
    /// Place (or replace) a two-sided quote on the venue.
    async fn place_quote(
        &self,
        venue: &VenueId,
        symbol: &Symbol,
        quote: &Quote,
    ) -> Result<(), PortError>;
}

/// Publishes domain events to the read/subscription side.
#[automock]
#[async_trait]
pub trait EventSink: Send + Sync {
    /// Publish a single event (fire-and-forget for subscribers).
    async fn publish(&self, event: QuoteEvent);
}

/// Read side of the event bus: hands out live streams to subscribers.
pub trait QuoteEventStream: Send + Sync {
    /// Subscribe to future events.
    fn subscribe(&self) -> BoxStream<'static, QuoteEvent>;
}
