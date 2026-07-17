use metrics_exporter_prometheus::{PrometheusBuilder, PrometheusHandle};
use tracing_subscriber::{fmt, prelude::*, EnvFilter};

/// Install the JSON tracing subscriber. Idempotent-safe for tests (ignores a
/// second install).
pub fn init_tracing() {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,quoteforge=debug"));
    let _ = tracing_subscriber::registry()
        .with(filter)
        .with(fmt::layer().json().with_current_span(true))
        .try_init();
}

/// Install the global Prometheus recorder and return its render handle.
///
/// # Errors
/// Returns an error if a recorder is already installed.
pub fn init_metrics() -> Result<PrometheusHandle, String> {
    PrometheusBuilder::new()
        .install_recorder()
        .map_err(|e| e.to_string())
}

/// Build a Prometheus handle **without** installing it globally — used by tests
/// that must not clash with the process-wide recorder.
#[must_use]
pub fn build_recorder() -> PrometheusHandle {
    PrometheusBuilder::new().build_recorder().handle()
}
