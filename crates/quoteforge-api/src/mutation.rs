use async_graphql::{Context, Object, Result};
use quoteforge_ai::AdvisoryInput;
use quoteforge_types::{MarketTick, OrderBook, Price, PriceLevel, Quantity, Symbol, VenueId};

use crate::context::ApiContext;
use crate::model::{GqlSide, IngestTickInput, LevelInput, QuoteOutcomeGql};
use crate::to_err;

/// Write-side root: ingest ticks, apply fills, toggle the kill switch.
pub struct Mutation;

fn build_levels(levels: &[LevelInput]) -> Result<Vec<PriceLevel>> {
    levels
        .iter()
        .map(|l| {
            Ok(PriceLevel::new(
                Price::new(l.price).map_err(to_err)?,
                Quantity::new(l.size).map_err(to_err)?,
            ))
        })
        .collect()
}

#[Object]
impl Mutation {
    /// Ingest a market tick: runs the advisor, then the quoting engine.
    async fn ingest_tick(
        &self,
        ctx: &Context<'_>,
        input: IngestTickInput,
    ) -> Result<QuoteOutcomeGql> {
        let c = ctx.data::<ApiContext>()?;
        let venue = VenueId::new(&input.venue).map_err(to_err)?;
        let symbol = Symbol::new(&input.symbol).map_err(to_err)?;
        let book = OrderBook::new(build_levels(&input.bids)?, build_levels(&input.asks)?)
            .map_err(to_err)?;
        let tick = MarketTick::new(
            venue,
            symbol,
            book,
            input.exchange_ts_nanos,
            input.recv_ts_nanos,
        );

        let advisory = AdvisoryInput {
            spread_bps: tick.book.spread_bps(),
            feed_latency_nanos: tick.feed_latency_nanos(),
            inventory: c.engine.inventory(&input.venue, &input.symbol),
            max_inventory: c.engine.max_inventory(),
        };
        let (advice, source) = c.advisor.advise(advisory).await;
        let extra = advice.extra_half_spread_bps.value();

        let outcome = c.engine.on_tick(tick, advice).await.map_err(to_err)?;
        Ok(QuoteOutcomeGql {
            quote: outcome.quote.map(Into::into),
            pulled: outcome.pulled,
            advice_source: source.name().to_string(),
            extra_half_spread_bps: extra,
        })
    }

    /// Apply a fill and update inventory.
    async fn apply_fill(
        &self,
        ctx: &Context<'_>,
        venue: String,
        symbol: String,
        side: GqlSide,
        size: i64,
    ) -> Result<i64> {
        let c = ctx.data::<ApiContext>()?;
        let v = VenueId::new(&venue).map_err(to_err)?;
        let s = Symbol::new(&symbol).map_err(to_err)?;
        c.engine.apply_fill(&v, &s, side.into(), size).await;
        Ok(c.engine.inventory(&venue, &symbol))
    }

    /// Engage or release the kill switch.
    async fn set_halted(&self, ctx: &Context<'_>, halted: bool) -> Result<bool> {
        let c = ctx.data::<ApiContext>()?;
        c.engine.set_halted(halted);
        Ok(c.engine.is_halted())
    }
}
