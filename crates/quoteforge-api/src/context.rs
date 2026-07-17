use std::sync::Arc;

use quoteforge_ai::QuoteAdvisor;
use quoteforge_core::{BookRepository, QuoteEventStream, QuotingEngine};

/// Shared application state injected into every resolver.
#[derive(Clone)]
pub struct ApiContext {
    /// The market-making engine (write path).
    pub engine: QuotingEngine,
    /// The agentic quote advisor.
    pub advisor: Arc<dyn QuoteAdvisor>,
    /// Read side of the event bus (for subscriptions).
    pub events: Arc<dyn QuoteEventStream>,
    /// Read side of the book store (for queries).
    pub books: Arc<dyn BookRepository>,
}
