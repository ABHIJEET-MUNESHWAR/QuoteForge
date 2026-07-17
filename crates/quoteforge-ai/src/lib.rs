//! Agentic quote-risk advisor.
//!
//! The advisor may ask the engine to quote **more defensively** (widen the
//! spread) but can never tighten inside the configured floor or override a
//! hard risk limit — safety lives in the deterministic core, the model only
//! advises. The optional LLM advisor degrades to the heuristic on any error,
//! so the network is never on the critical quoting path.
#![forbid(unsafe_code)]

mod advisor;
#[cfg(feature = "llm")]
mod llm;

pub use advisor::{AdviceSource, AdvisoryInput, HeuristicAdvisor, QuoteAdvisor};
#[cfg(feature = "llm")]
pub use llm::{LlmAdvisor, LlmConfig};
