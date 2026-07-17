use anyhow::Context as _;

use quoteforge_ai::AdvisoryInput;
use quoteforge_core::QuoteAdvice;
use quoteforge_infra::SimFeed;

use crate::config::{Cli, Command, ServeArgs, SimulateArgs};
use crate::startup::{build_app, build_context, run_server};
use crate::telemetry;

/// Dispatch a parsed CLI to its command handler.
///
/// # Errors
/// Propagates server or simulation failures.
pub async fn run(cli: Cli) -> anyhow::Result<()> {
    telemetry::init_tracing();
    match cli.command {
        Command::Serve(args) => serve(args).await,
        Command::Simulate(args) => {
            simulate(args).await;
            Ok(())
        }
    }
}

async fn serve(args: ServeArgs) -> anyhow::Result<()> {
    let metrics = telemetry::init_metrics()
        .map_err(|e| anyhow::anyhow!(e))
        .context("installing prometheus recorder")?;
    let components = build_context(args.bus_capacity);
    let schema = quoteforge_api::build_schema(components.api_context());
    let app = build_app(schema, metrics);
    run_server(&args.listen, app).await
}

async fn simulate(args: SimulateArgs) {
    let components = build_context(1024);
    let mut feed = SimFeed::new(&args.venue, &args.symbol, args.base_mid, args.seed);

    let mut quoted = 0u64;
    let mut pulled = 0u64;
    for tick in feed.generate(args.ticks) {
        // Heuristic-only advice keeps the simulation deterministic and offline.
        let advice = QuoteAdvice::neutral();
        let _ = AdvisoryInput {
            spread_bps: tick.book.spread_bps(),
            feed_latency_nanos: tick.feed_latency_nanos(),
            inventory: 0,
            max_inventory: components.engine.max_inventory(),
        };
        match components.engine.on_tick(tick, advice).await {
            Ok(outcome) if outcome.pulled => pulled += 1,
            Ok(_) => quoted += 1,
            Err(e) => tracing::warn!(error = %e, "tick failed"),
        }
    }

    tracing::info!(ticks = args.ticks, quoted, pulled, "simulation complete");
    println!(
        "simulate: ticks={} quoted={} pulled={} breaker={}",
        args.ticks,
        quoted,
        pulled,
        components.engine.breaker_state()
    );
}
