use clap::Parser;

use quoteforge_node::{run, Cli};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Load .env if present; ignore if absent.
    let _ = dotenvy::dotenv();
    let cli = Cli::parse();
    run(cli).await
}
