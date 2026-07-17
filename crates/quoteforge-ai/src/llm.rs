use std::time::Duration;

use async_trait::async_trait;
use quoteforge_core::QuoteAdvice;
use quoteforge_resilience::{retry_if, with_timeout, RetryPolicy};
use quoteforge_types::Bps;

use crate::advisor::{AdviceSource, AdvisoryInput, HeuristicAdvisor, QuoteAdvisor};

/// Configuration for the optional LLM advisor.
#[derive(Debug, Clone)]
pub struct LlmConfig {
    pub endpoint: String,
    pub model: String,
    pub api_key: String,
    pub timeout: Duration,
    pub max_retries: u32,
    /// Hard cap on how much extra half-spread the model may request.
    pub max_extra_bps: i64,
}

impl Default for LlmConfig {
    fn default() -> Self {
        Self {
            endpoint: "https://api.openai.com/v1/chat/completions".to_string(),
            model: "gpt-4o-mini".to_string(),
            api_key: String::new(),
            timeout: Duration::from_secs(4),
            max_retries: 2,
            max_extra_bps: 30,
        }
    }
}

impl LlmConfig {
    /// Load config from `QUOTEFORGE_LLM_*` environment variables.
    #[must_use]
    pub fn from_env() -> Self {
        let mut cfg = Self::default();
        if let Ok(v) = std::env::var("QUOTEFORGE_LLM_ENDPOINT") {
            cfg.endpoint = v;
        }
        if let Ok(v) = std::env::var("QUOTEFORGE_LLM_MODEL") {
            cfg.model = v;
        }
        if let Ok(v) = std::env::var("QUOTEFORGE_LLM_API_KEY") {
            cfg.api_key = v;
        }
        cfg
    }

    /// Whether the advisor is actually enabled (has an API key).
    #[must_use]
    pub fn is_enabled(&self) -> bool {
        !self.api_key.is_empty()
    }
}

/// An LLM-backed advisor that **always** falls back to the heuristic on any
/// error (missing key, timeout, bad response). The network is never on the
/// critical path: a failure just yields the deterministic recommendation.
#[derive(Debug, Clone)]
pub struct LlmAdvisor {
    config: LlmConfig,
    client: reqwest::Client,
}

impl LlmAdvisor {
    /// Build an advisor from config.
    #[must_use]
    pub fn new(config: LlmConfig) -> Self {
        Self {
            config,
            client: reqwest::Client::new(),
        }
    }

    async fn query(&self, input: AdvisoryInput) -> Result<i64, String> {
        if !self.config.is_enabled() {
            return Err("llm disabled".to_string());
        }
        let prompt = format!(
            "You are a market-making risk advisor. Given spread_bps={}, \
             feed_latency_ns={}, inventory={}, max_inventory={}, reply with ONLY an \
             integer number of extra basis points of half-spread to quote (0..{}).",
            input.spread_bps,
            input.feed_latency_nanos,
            input.inventory,
            input.max_inventory,
            self.config.max_extra_bps,
        );
        let body = serde_json::json!({
            "model": self.config.model,
            "messages": [{"role": "user", "content": prompt}],
            "temperature": 0,
        });

        let policy = RetryPolicy {
            max_attempts: self.config.max_retries.max(1),
            ..RetryPolicy::default()
        };
        let text = retry_if(
            &policy,
            || async {
                match with_timeout(
                    self.config.timeout,
                    self.client
                        .post(&self.config.endpoint)
                        .bearer_auth(&self.config.api_key)
                        .json(&body)
                        .send(),
                )
                .await
                {
                    Ok(Ok(resp)) => resp.text().await.map_err(|e| e.to_string()),
                    Ok(Err(e)) => Err(e.to_string()),
                    Err(_) => Err("timeout".to_string()),
                }
            },
            |_e: &String| true,
        )
        .await?;

        let value: serde_json::Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
        let content = value["choices"][0]["message"]["content"]
            .as_str()
            .ok_or_else(|| "no content".to_string())?;
        let n: i64 = content
            .split_whitespace()
            .next()
            .and_then(|s| s.parse().ok())
            .ok_or_else(|| "unparseable".to_string())?;
        Ok(n.clamp(0, self.config.max_extra_bps))
    }
}

#[async_trait]
impl QuoteAdvisor for LlmAdvisor {
    async fn advise(&self, input: AdvisoryInput) -> (QuoteAdvice, AdviceSource) {
        match self.query(input).await {
            Ok(extra) => (
                QuoteAdvice {
                    extra_half_spread_bps: Bps::new(extra),
                },
                AdviceSource::Llm,
            ),
            Err(reason) => {
                tracing::debug!(reason, "llm advisor fell back to heuristic");
                (HeuristicAdvisor::score(input), AdviceSource::LlmFallback)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn disabled_llm_falls_back_to_heuristic() {
        let advisor = LlmAdvisor::new(LlmConfig::default()); // no api key
        let (_, src) = advisor
            .advise(AdvisoryInput {
                spread_bps: 10,
                feed_latency_nanos: 40_000_000,
                inventory: 90,
                max_inventory: 100,
            })
            .await;
        assert_eq!(src, AdviceSource::LlmFallback);
    }
}
