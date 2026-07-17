use serde::{Deserialize, Serialize};

use crate::error::InvalidInput;

/// A price expressed in integer ticks (e.g. cents). Always positive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Price(i64);

impl Price {
    /// Construct a price, rejecting non-positive values.
    ///
    /// # Errors
    /// Returns [`InvalidInput::NonPositivePrice`] when `ticks <= 0`.
    pub const fn new(ticks: i64) -> Result<Self, InvalidInput> {
        if ticks <= 0 {
            return Err(InvalidInput::NonPositivePrice(ticks));
        }
        Ok(Self(ticks))
    }

    /// The raw tick value.
    #[must_use]
    pub const fn ticks(self) -> i64 {
        self.0
    }
}

/// A size expressed in integer lots. Always positive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Quantity(i64);

impl Quantity {
    /// Construct a quantity, rejecting non-positive values.
    ///
    /// # Errors
    /// Returns [`InvalidInput::NonPositiveQuantity`] when `lots <= 0`.
    pub const fn new(lots: i64) -> Result<Self, InvalidInput> {
        if lots <= 0 {
            return Err(InvalidInput::NonPositiveQuantity(lots));
        }
        Ok(Self(lots))
    }

    /// The raw lot value.
    #[must_use]
    pub const fn lots(self) -> i64 {
        self.0
    }
}

/// Basis points (1 bp = 1/10_000). May be negative (e.g. inventory skew).
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct Bps(i64);

impl Bps {
    /// Denominator for basis-point math.
    pub const SCALE: i64 = 10_000;

    /// Construct from an integer basis-point value.
    #[must_use]
    pub const fn new(value: i64) -> Self {
        Self(value)
    }

    /// The raw basis-point value.
    #[must_use]
    pub const fn value(self) -> i64 {
        self.0
    }

    /// Apply these basis points to a tick amount, rounding to nearest.
    #[must_use]
    pub const fn apply(self, ticks: i64) -> i64 {
        let num = ticks * self.0;
        // round half away from zero
        let half = Self::SCALE / 2;
        if num >= 0 {
            (num + half) / Self::SCALE
        } else {
            (num - half) / Self::SCALE
        }
    }
}

/// A validated instrument symbol such as `BTC-USD`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Symbol(String);

impl Symbol {
    /// Construct a symbol, rejecting empty or overlong values.
    ///
    /// # Errors
    /// Returns [`InvalidInput::BadSymbol`] when length is not `1..=32`.
    pub fn new(raw: impl Into<String>) -> Result<Self, InvalidInput> {
        let raw = raw.into();
        if raw.is_empty() || raw.len() > 32 {
            return Err(InvalidInput::BadSymbol);
        }
        Ok(Self(raw))
    }

    /// Borrow the symbol string.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A validated venue identifier such as `binance`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct VenueId(String);

impl VenueId {
    /// Construct a venue id, rejecting empty or overlong values.
    ///
    /// # Errors
    /// Returns [`InvalidInput::BadVenue`] when length is not `1..=32`.
    pub fn new(raw: impl Into<String>) -> Result<Self, InvalidInput> {
        let raw = raw.into();
        if raw.is_empty() || raw.len() > 32 {
            return Err(InvalidInput::BadVenue);
        }
        Ok(Self(raw))
    }

    /// Borrow the venue string.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn price_rejects_non_positive() {
        assert!(Price::new(0).is_err());
        assert!(Price::new(-1).is_err());
        assert_eq!(Price::new(100).unwrap().ticks(), 100);
    }

    #[test]
    fn quantity_rejects_non_positive() {
        assert!(Quantity::new(0).is_err());
        assert_eq!(Quantity::new(5).unwrap().lots(), 5);
    }

    #[test]
    fn bps_apply_rounds_half_away_from_zero() {
        assert_eq!(Bps::new(5).apply(10_000), 5);
        assert_eq!(Bps::new(1).apply(15_000), 2);
        assert_eq!(Bps::new(-1).apply(15_000), -2);
    }

    #[test]
    fn symbol_and_venue_validate() {
        assert!(Symbol::new("").is_err());
        assert!(Symbol::new("BTC-USD").is_ok());
        assert!(VenueId::new("").is_err());
        assert!(VenueId::new("binance").is_ok());
    }
}
