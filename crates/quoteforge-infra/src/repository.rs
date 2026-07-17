use std::collections::HashMap;

use async_trait::async_trait;
use parking_lot::RwLock;
use quoteforge_core::{BookRepository, PortError};
use quoteforge_types::{MarketTick, Symbol, VenueId};

/// An in-memory latest-book store keyed by `venue:symbol`.
///
/// Reads take a shared lock and writes an exclusive one, so the read-heavy
/// GraphQL side never blocks another reader.
#[derive(Debug, Default)]
pub struct MemoryBookRepository {
    inner: RwLock<HashMap<String, MarketTick>>,
}

impl MemoryBookRepository {
    /// Empty repository.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    fn key(venue: &VenueId, symbol: &Symbol) -> String {
        format!("{}:{}", venue.as_str(), symbol.as_str())
    }
}

#[async_trait]
impl BookRepository for MemoryBookRepository {
    async fn save_book(&self, tick: MarketTick) -> Result<(), PortError> {
        let key = Self::key(&tick.venue, &tick.symbol);
        self.inner.write().insert(key, tick);
        Ok(())
    }

    async fn get_book(
        &self,
        venue: &VenueId,
        symbol: &Symbol,
    ) -> Result<Option<MarketTick>, PortError> {
        Ok(self.inner.read().get(&Self::key(venue, symbol)).cloned())
    }

    async fn latest(&self) -> Result<Vec<MarketTick>, PortError> {
        Ok(self.inner.read().values().cloned().collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use quoteforge_types::{OrderBook, Price, PriceLevel, Quantity};

    fn tick() -> MarketTick {
        let book = OrderBook::new(
            vec![PriceLevel::new(
                Price::new(100).unwrap(),
                Quantity::new(1).unwrap(),
            )],
            vec![PriceLevel::new(
                Price::new(102).unwrap(),
                Quantity::new(1).unwrap(),
            )],
        )
        .unwrap();
        MarketTick::new(
            VenueId::new("sim").unwrap(),
            Symbol::new("BTC-USD").unwrap(),
            book,
            1,
            2,
        )
    }

    #[tokio::test]
    async fn round_trips_latest_book() {
        let repo = MemoryBookRepository::new();
        repo.save_book(tick()).await.unwrap();
        let v = VenueId::new("sim").unwrap();
        let s = Symbol::new("BTC-USD").unwrap();
        assert!(repo.get_book(&v, &s).await.unwrap().is_some());
        assert_eq!(repo.latest().await.unwrap().len(), 1);
    }
}
