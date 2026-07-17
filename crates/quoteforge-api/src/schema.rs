use async_graphql::Schema;

use crate::context::ApiContext;
use crate::mutation::Mutation;
use crate::query::Query;
use crate::subscription::Subscription;

/// The concrete GraphQL schema type for this service.
pub type QfSchema = Schema<Query, Mutation, Subscription>;

/// Build the schema with depth/complexity guards and shared context.
#[must_use]
pub fn build_schema(ctx: ApiContext) -> QfSchema {
    Schema::build(Query, Mutation, Subscription)
        .data(ctx)
        .limit_depth(12)
        .limit_complexity(512)
        .finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    use quoteforge_ai::HeuristicAdvisor;
    use quoteforge_core::{QuotingEngine, StrategyConfig};
    use quoteforge_infra::{BroadcastEventSink, MemoryBookRepository, SimOrderGateway};

    fn ctx() -> ApiContext {
        let books = Arc::new(MemoryBookRepository::new());
        let bus = Arc::new(BroadcastEventSink::new(64));
        let engine = QuotingEngine::new(
            Arc::new(SimOrderGateway::accepting()),
            books.clone(),
            bus.clone(),
            StrategyConfig::default(),
        );
        ApiContext {
            engine,
            advisor: Arc::new(HeuristicAdvisor),
            events: bus,
            books,
        }
    }

    #[tokio::test]
    async fn ingest_then_query_book() {
        let schema = build_schema(ctx());
        let mutation = r#"mutation {
            ingestTick(input: {
                venue: "sim", symbol: "BTC-USD",
                bids: [{price: 9990, size: 5}],
                asks: [{price: 10010, size: 5}],
                exchangeTsNanos: 1000, recvTsNanos: 1250
            }) { pulled adviceSource }
        }"#;
        let res = schema.execute(mutation).await;
        assert!(res.errors.is_empty(), "{:?}", res.errors);

        let query = r#"{ books { venue symbol midTicks } stats { trackedInstruments } }"#;
        let res = schema.execute(query).await;
        assert!(res.errors.is_empty(), "{:?}", res.errors);
    }
}
