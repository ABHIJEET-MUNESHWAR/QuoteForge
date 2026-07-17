//! Domain types for QuoteForge.
//!
//! Everything on the money path is fixed-point integer math: prices are
//! expressed in integer **ticks** and sizes in integer **lots**. No floats
//! ever touch an order or a book, so a rounding drift cannot become a
//! production bug. Invariants are pushed into newtypes and validated
//! constructors so an invalid market state is unrepresentable.
#![forbid(unsafe_code)]

mod book;
mod error;
mod market;
mod quote;
mod risk;
mod units;

pub use book::{OrderBook, PriceLevel, Side};
pub use error::InvalidInput;
pub use market::MarketTick;
pub use quote::{Quote, QuoteId};
pub use risk::{InventoryState, RiskLimits};
pub use units::{Bps, Price, Quantity, Symbol, VenueId};
