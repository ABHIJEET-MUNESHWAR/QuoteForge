use clap::{Args, Parser, Subcommand};

/// QuoteForge: a low-latency market-making connector and quoting engine.
#[derive(Debug, Parser)]
#[command(name = "quoteforge", version, about)]
pub struct Cli {
    /// Subcommand to run.
    #[command(subcommand)]
    pub command: Command,
}

/// Top-level commands.
#[derive(Debug, Subcommand)]
pub enum Command {
    /// Run the GraphQL + metrics HTTP server.
    Serve(ServeArgs),
    /// Run a deterministic local simulation and print a summary.
    Simulate(SimulateArgs),
}

/// Arguments for the `serve` command.
#[derive(Debug, Args)]
pub struct ServeArgs {
    /// Address to bind the HTTP server to.
    #[arg(long, env = "QUOTEFORGE_LISTEN", default_value = "0.0.0.0:8080")]
    pub listen: String,
    /// Event-bus channel capacity.
    #[arg(long, env = "QUOTEFORGE_BUS_CAPACITY", default_value_t = 4096)]
    pub bus_capacity: usize,
}

/// Arguments for the `simulate` command.
#[derive(Debug, Args)]
pub struct SimulateArgs {
    /// Number of ticks to generate.
    #[arg(long, default_value_t = 1000)]
    pub ticks: usize,
    /// Venue identifier.
    #[arg(long, default_value = "sim")]
    pub venue: String,
    /// Instrument symbol.
    #[arg(long, default_value = "BTC-USD")]
    pub symbol: String,
    /// Starting mid price in ticks.
    #[arg(long, default_value_t = 30_000)]
    pub base_mid: i64,
    /// Deterministic seed.
    #[arg(long, default_value_t = 42)]
    pub seed: u64,
}
