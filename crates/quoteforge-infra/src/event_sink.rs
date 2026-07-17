use async_trait::async_trait;
use futures::stream::{BoxStream, StreamExt};
use quoteforge_core::{EventSink, QuoteEvent, QuoteEventStream};
use tokio::sync::broadcast;
use tokio_stream::wrappers::BroadcastStream;

/// A broadcast event bus: one sender fans events out to every live subscriber.
///
/// Implements both the write port ([`EventSink`]) and the read port
/// ([`QuoteEventStream`]) so a single instance bridges the engine and the
/// GraphQL subscription resolvers (CQRS bus).
#[derive(Debug, Clone)]
pub struct BroadcastEventSink {
    tx: broadcast::Sender<QuoteEvent>,
}

impl BroadcastEventSink {
    /// Build a bus with the given channel capacity.
    #[must_use]
    pub fn new(capacity: usize) -> Self {
        let (tx, _) = broadcast::channel(capacity.max(1));
        Self { tx }
    }

    /// Number of live subscribers.
    #[must_use]
    pub fn subscriber_count(&self) -> usize {
        self.tx.receiver_count()
    }
}

impl Default for BroadcastEventSink {
    fn default() -> Self {
        Self::new(1024)
    }
}

#[async_trait]
impl EventSink for BroadcastEventSink {
    async fn publish(&self, event: QuoteEvent) {
        // Ignore send errors: no subscribers is a valid state.
        let _ = self.tx.send(event);
    }
}

impl QuoteEventStream for BroadcastEventSink {
    fn subscribe(&self) -> BoxStream<'static, QuoteEvent> {
        BroadcastStream::new(self.tx.subscribe())
            .filter_map(|r| async move { r.ok() })
            .boxed()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use quoteforge_types::{Symbol, VenueId};

    #[tokio::test]
    async fn delivers_to_subscribers() {
        let bus = BroadcastEventSink::new(8);
        let mut sub = bus.subscribe();
        bus.publish(QuoteEvent::Pulled {
            venue: VenueId::new("sim").unwrap(),
            symbol: Symbol::new("BTC-USD").unwrap(),
            reason: "test".into(),
        })
        .await;
        let ev = sub.next().await.unwrap();
        assert_eq!(ev.kind(), "pulled");
    }
}
