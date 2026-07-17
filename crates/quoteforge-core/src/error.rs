use quoteforge_types::InvalidInput;
use thiserror::Error;

/// Failure returned by an outbound port (gateway, repository, event sink).
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PortError {
    #[error("downstream unavailable: {0}")]
    Unavailable(String),
    #[error("downstream timed out")]
    Timeout,
    #[error("internal port error: {0}")]
    Internal(String),
}

impl PortError {
    /// Whether the engine should retry on this error.
    #[must_use]
    pub const fn is_retryable(&self) -> bool {
        matches!(self, Self::Unavailable(_) | Self::Timeout)
    }
}

/// Top-level domain error surfaced by the engine.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum CoreError {
    #[error("invalid market input: {0}")]
    Invalid(#[from] InvalidInput),
    #[error("inbound throttled")]
    Throttled,
    #[error("gateway circuit open")]
    CircuitOpen,
    #[error(transparent)]
    Port(#[from] PortError),
}

impl CoreError {
    /// Stable machine-readable code.
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::Invalid(e) => e.code(),
            Self::Throttled => "throttled",
            Self::CircuitOpen => "circuit_open",
            Self::Port(PortError::Unavailable(_)) => "port_unavailable",
            Self::Port(PortError::Timeout) => "port_timeout",
            Self::Port(PortError::Internal(_)) => "port_internal",
        }
    }
}
