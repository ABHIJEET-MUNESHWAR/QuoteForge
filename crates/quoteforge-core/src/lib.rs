//! The quoting domain: the pure strategy math and the async [`QuotingEngine`]
//! that turns normalized market ticks into risk-checked two-sided quotes.
//!
//! The engine depends only on ports (traits) defined here — never on a concrete
//! feed, gateway, or database — so an in-memory simulator or a live exchange
//! adapter is a drop-in swap (hexagonal / ports-and-adapters).
#![forbid(unsafe_code)]

mod config;
mod engine;
mod error;
mod events;
mod ports;
mod quoting;

pub use config::StrategyConfig;
pub use engine::{QuoteOutcome, QuotingEngine};
pub use error::{CoreError, PortError};
pub use events::QuoteEvent;
pub use ports::{BookRepository, EventSink, OrderGateway, QuoteEventStream};
pub use quoting::{compute_quote, QuoteAdvice};

#[cfg(test)]
pub use ports::{MockBookRepository, MockEventSink, MockOrderGateway};
