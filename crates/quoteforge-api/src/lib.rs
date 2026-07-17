//! GraphQL API surface (async-graphql).
//!
//! GraphQL is chosen over REST because the read side exposes well over five
//! related resources (books, inventory, breaker state, stats) plus live
//! subscriptions — a single typed schema beats a sprawl of REST endpoints.
#![forbid(unsafe_code)]

mod context;
mod model;
mod mutation;
mod query;
mod schema;
mod subscription;

pub use context::ApiContext;
pub use model::{
    GqlBook, GqlEvent, GqlLevel, GqlQuote, GqlSide, IngestTickInput, LevelInput, QuoteOutcomeGql,
    Stats,
};
pub use mutation::Mutation;
pub use query::Query;
pub use schema::{build_schema, QfSchema};
pub use subscription::Subscription;

/// Convert any displayable error into a GraphQL error.
pub(crate) fn to_err(e: impl std::fmt::Display) -> async_graphql::Error {
    async_graphql::Error::new(e.to_string())
}
