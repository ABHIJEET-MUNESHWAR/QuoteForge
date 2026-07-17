use async_trait::async_trait;
use quoteforge_core::{BookRepository, PortError};
use quoteforge_types::{MarketTick, Symbol, VenueId};
use sqlx::postgres::PgPool;

/// A Postgres-backed latest-book store.
///
/// The `book_snapshots` table is **partitioned by hash of venue** so that
/// high-cardinality multi-venue traffic spreads across partitions and index
/// maintenance stays cheap per shard. Queries use runtime binding (not the
/// compile-time `query!` macro) so the crate builds without a live database.
#[derive(Debug, Clone)]
pub struct PgBookStore {
    pool: PgPool,
}

impl PgBookStore {
    /// Wrap an existing pool.
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    /// Create the partitioned schema if it does not exist.
    ///
    /// # Errors
    /// Propagates any DDL error from Postgres.
    pub async fn migrate(&self) -> Result<(), sqlx::Error> {
        sqlx::query(
            "CREATE TABLE IF NOT EXISTS book_snapshots (
                 venue      TEXT        NOT NULL,
                 symbol     TEXT        NOT NULL,
                 payload    JSONB       NOT NULL,
                 updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
                 PRIMARY KEY (venue, symbol)
             ) PARTITION BY HASH (venue)",
        )
        .execute(&self.pool)
        .await?;
        for i in 0..4u32 {
            let ddl = format!(
                "CREATE TABLE IF NOT EXISTS book_snapshots_p{i} PARTITION OF book_snapshots \
                 FOR VALUES WITH (MODULUS 4, REMAINDER {i})"
            );
            sqlx::query(&ddl).execute(&self.pool).await?;
        }
        Ok(())
    }

    fn map_err(e: sqlx::Error) -> PortError {
        PortError::Internal(e.to_string())
    }
}

#[async_trait]
impl BookRepository for PgBookStore {
    async fn save_book(&self, tick: MarketTick) -> Result<(), PortError> {
        let payload =
            serde_json::to_value(&tick).map_err(|e| PortError::Internal(e.to_string()))?;
        sqlx::query(
            "INSERT INTO book_snapshots (venue, symbol, payload, updated_at)
             VALUES ($1, $2, $3, now())
             ON CONFLICT (venue, symbol) DO UPDATE
                 SET payload = EXCLUDED.payload, updated_at = now()",
        )
        .bind(tick.venue.as_str())
        .bind(tick.symbol.as_str())
        .bind(payload)
        .execute(&self.pool)
        .await
        .map_err(Self::map_err)?;
        Ok(())
    }

    async fn get_book(
        &self,
        venue: &VenueId,
        symbol: &Symbol,
    ) -> Result<Option<MarketTick>, PortError> {
        let row: Option<(serde_json::Value,)> =
            sqlx::query_as("SELECT payload FROM book_snapshots WHERE venue = $1 AND symbol = $2")
                .bind(venue.as_str())
                .bind(symbol.as_str())
                .fetch_optional(&self.pool)
                .await
                .map_err(Self::map_err)?;
        match row {
            Some((payload,)) => Ok(Some(
                serde_json::from_value(payload).map_err(|e| PortError::Internal(e.to_string()))?,
            )),
            None => Ok(None),
        }
    }

    async fn latest(&self) -> Result<Vec<MarketTick>, PortError> {
        let rows: Vec<(serde_json::Value,)> =
            sqlx::query_as("SELECT payload FROM book_snapshots ORDER BY updated_at DESC")
                .fetch_all(&self.pool)
                .await
                .map_err(Self::map_err)?;
        rows.into_iter()
            .map(|(p,)| serde_json::from_value(p).map_err(|e| PortError::Internal(e.to_string())))
            .collect()
    }
}
