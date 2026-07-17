use async_graphql::{Context, Object, Result};
use quoteforge_types::{Symbol, VenueId};

use crate::context::ApiContext;
use crate::model::{GqlBook, Stats};
use crate::to_err;

/// Read-side root. Exposes books, inventory, and operational health.
pub struct Query;

#[Object]
impl Query {
    /// The running API version.
    async fn api_version(&self) -> &'static str {
        env!("CARGO_PKG_VERSION")
    }

    /// The latest book for one instrument.
    async fn book(
        &self,
        ctx: &Context<'_>,
        venue: String,
        symbol: String,
    ) -> Result<Option<GqlBook>> {
        let c = ctx.data::<ApiContext>()?;
        let v = VenueId::new(&venue).map_err(to_err)?;
        let s = Symbol::new(&symbol).map_err(to_err)?;
        Ok(c.books
            .get_book(&v, &s)
            .await
            .map_err(to_err)?
            .map(Into::into))
    }

    /// All tracked books.
    async fn books(&self, ctx: &Context<'_>) -> Result<Vec<GqlBook>> {
        let c = ctx.data::<ApiContext>()?;
        Ok(c.books
            .latest()
            .await
            .map_err(to_err)?
            .into_iter()
            .map(Into::into)
            .collect())
    }

    /// Signed inventory for one instrument.
    async fn inventory(&self, ctx: &Context<'_>, venue: String, symbol: String) -> Result<i64> {
        let c = ctx.data::<ApiContext>()?;
        Ok(c.engine.inventory(&venue, &symbol))
    }

    /// Gateway circuit-breaker state.
    async fn breaker_state(&self, ctx: &Context<'_>) -> Result<String> {
        let c = ctx.data::<ApiContext>()?;
        Ok(c.engine.breaker_state().to_string())
    }

    /// Whether the kill switch is engaged.
    async fn is_halted(&self, ctx: &Context<'_>) -> Result<bool> {
        let c = ctx.data::<ApiContext>()?;
        Ok(c.engine.is_halted())
    }

    /// Aggregate service stats.
    async fn stats(&self, ctx: &Context<'_>) -> Result<Stats> {
        let c = ctx.data::<ApiContext>()?;
        let tracked = c.books.latest().await.map_err(to_err)?.len();
        Ok(Stats {
            tracked_instruments: tracked,
            breaker_state: c.engine.breaker_state().to_string(),
            halted: c.engine.is_halted(),
        })
    }
}
