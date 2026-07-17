//! Concrete adapters implementing the core ports: an in-memory book
//! repository, a broadcast event bus, a simulated order gateway, and a
//! deterministic market-data feed generator. An optional Postgres store
//! (feature `postgres`) shows partitioned persistence.
#![forbid(unsafe_code)]

mod event_sink;
mod feed;
mod gateway;
#[cfg(feature = "postgres")]
mod pg;
mod repository;

pub use event_sink::BroadcastEventSink;
pub use feed::SimFeed;
pub use gateway::SimOrderGateway;
#[cfg(feature = "postgres")]
pub use pg::PgBookStore;
pub use repository::MemoryBookRepository;
