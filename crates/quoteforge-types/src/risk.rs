use serde::{Deserialize, Serialize};

use crate::units::{Bps, Quantity};

/// Operational-risk limits for a single instrument's quoting.
///
/// These are the fail-safe guard rails a market maker lives or dies by: a
/// bounded inventory, a minimum spread we will never quote inside of, and a
/// per-side clip size. The engine consults them on every tick before it emits
/// an order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RiskLimits {
    /// Maximum absolute inventory (in lots) before a side is pulled.
    pub max_inventory: i64,
    /// Minimum half-spread (bps of mid) we will quote around fair value.
    pub min_half_spread_bps: Bps,
    /// Inventory-skew sensitivity: bps of skew per lot of inventory.
    pub skew_bps_per_lot: Bps,
    /// Quote clip size per side.
    pub clip: Quantity,
}

impl RiskLimits {
    /// A sensible default for tests and demos.
    #[must_use]
    pub fn sample() -> Self {
        Self {
            max_inventory: 100,
            min_half_spread_bps: Bps::new(5),
            skew_bps_per_lot: Bps::new(1),
            clip: Quantity::new(5).expect("positive"),
        }
    }
}

/// Live inventory state for one instrument. Positive is long, negative short.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct InventoryState {
    pub position: i64,
    pub realized_pnl_ticks: i64,
}

impl InventoryState {
    /// Whether we are at or beyond the long limit.
    #[must_use]
    pub const fn at_long_limit(&self, limits: &RiskLimits) -> bool {
        self.position >= limits.max_inventory
    }

    /// Whether we are at or beyond the short limit.
    #[must_use]
    pub const fn at_short_limit(&self, limits: &RiskLimits) -> bool {
        self.position <= -limits.max_inventory
    }
}
