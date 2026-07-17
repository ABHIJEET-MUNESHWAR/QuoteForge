use thiserror::Error;

/// Validation failures for constructing domain values.
///
/// Every variant carries a stable [`InvalidInput::code`] so callers (GraphQL,
/// metrics, logs) can branch on the machine-readable reason rather than the
/// human string.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum InvalidInput {
    #[error("price must be positive, got {0}")]
    NonPositivePrice(i64),
    #[error("quantity must be positive, got {0}")]
    NonPositiveQuantity(i64),
    #[error("symbol must be 1..=32 non-empty chars")]
    BadSymbol,
    #[error("venue id must be 1..=32 non-empty chars")]
    BadVenue,
    #[error("order book crossed: best bid {bid} >= best ask {ask}")]
    CrossedBook { bid: i64, ask: i64 },
    #[error("order book side must be sorted and non-empty")]
    BadBook,
}

impl InvalidInput {
    /// Stable, machine-readable code for this error.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::NonPositivePrice(_) => "non_positive_price",
            Self::NonPositiveQuantity(_) => "non_positive_quantity",
            Self::BadSymbol => "bad_symbol",
            Self::BadVenue => "bad_venue",
            Self::CrossedBook { .. } => "crossed_book",
            Self::BadBook => "bad_book",
        }
    }
}
