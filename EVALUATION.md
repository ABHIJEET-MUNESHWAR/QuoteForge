# QuoteForge — Engineering Guideline Self-Evaluation

Legend: ✅ fully addressed · 🟡 partial / demonstrated in a slice · ⬜ out of scope

| # | Guideline | Status | Where / How |
|---|---|:--:|---|
| 1 | SOLID design | ✅ | Ports-and-adapters; single-responsibility crates; engine depends on trait ports, not concretes |
| 2 | Microservices patterns | ✅ | CQRS write/read split (engine mutates + emits events; GraphQL projects them); hexagonal boundaries |
| 3 | DB partitioning / sharding | ✅ | `PgBookStore` table `PARTITION BY HASH (venue)` with 4 partitions (feature `postgres`) |
| 4 | Timeouts / retries / fault tolerance | ✅ | `with_timeout`, `retry_if` (equal-jitter), applied to every gateway call |
| 5 | Rate limiting / circuit breaker | ✅ | `RateLimiter<C>` token bucket on tick path; `CircuitBreaker<C>` on order gateway |
| 6 | Robust error handling | ✅ | `thiserror` enums (`InvalidInput`, `PortError`, `CoreError`), stable `code()`, `is_retryable()`; no `unwrap` on runtime paths |
| 7 | GraphQL over REST (>5 endpoints) | ✅ | 7 queries + 3 mutations + 1 subscription; depth/complexity limits |
| 8 | 100% meaningful test coverage | 🟡 | 36 tests across all crates: unit, engine pipeline, resilience (paused clock), GraphQL e2e |
| 9 | Structure & composability | ✅ | Cargo workspace, 7 layered crates, dependencies point inward |
| 10 | Idiomatic Rust | ✅ | Newtypes, enums, `#[forbid(unsafe_code)]`, `From`/`Into`, iterator pipelines |
| 11 | Canonical crate stack | ✅ | tokio, async-graphql, axum, tower, thiserror, serde, metrics, tracing, mockall, criterion |
| 12 | Generative / Agentic AI | ✅ | `QuoteAdvisor` trait; `LlmAdvisor` (feature `llm`) with retry+timeout and **graceful heuristic fallback** |
| 13 | Modular reusable components | ✅ | `quoteforge-resilience` is a standalone, I/O-free toolkit generic over `Clock` |
| 14 | Generics & trait bounds | ✅ | `CircuitBreaker<C: Clock>`, `RateLimiter<C: Clock>`; `Arc<dyn Port>` seams |
| 15 | README with setup | ✅ | [README.md](README.md): TOC, badges, mermaid, complexity + test tables |
| 16 | Performance discipline | ✅ | Fixed-point integer math; O(1) hot paths; `RwLock` read-heavy repo |
| 17 | Tokio async | ✅ | Async engine + ports; axum server; graceful shutdown on Ctrl-C/SIGTERM |
| 18 | Parallel / concurrent / batch | 🟡 | `broadcast` fan-out; `simulate` batch loop; parking_lot locking |
| 19 | Logging & observability | ✅ | JSON tracing, Prometheus metrics, health endpoints, Grafana/alerts in `monitoring/` |
| 20 | Recovery & edge cases | ✅ | Stale-feed pull, kill switch, crossed-book rejection, breaker open, throttle |
| 21 | Event-driven / CQRS | ✅ | `QuoteEvent` bus (`broadcast`) drives subscriptions and metrics |
| 22 | Clean interfaces | ✅ | Narrow async traits (`BookRepository`, `OrderGateway`, `EventSink`, `QuoteEventStream`) |
| 23 | Compile-time safety | ✅ | Validated newtypes; a crossed/mis-sorted book cannot be constructed |
| 24 | Benchmarks & complexity | ✅ | Criterion benches; complexity table in README |
| 25 | CI/CD | ✅ | [.github/workflows/ci.yml](.github/workflows/ci.yml): fmt, clippy `-D warnings`, test, audit |
| 26 | Docker | ✅ | Multi-stage [Dockerfile](Dockerfile) (rust:1.95 → debian slim, non-root) + [docker-compose.yml](docker-compose.yml) |
| 27 | Postman collection | ✅ | [postman_collection.json](postman_collection.json): health, metrics, all GraphQL ops |
| 28 | Self-evaluation | ✅ | This document |
| 29 | Deterministic reproducibility | ✅ | Seeded `SimFeed` (LCG, no `rand`); `ManualClock` for time-based tests |
| 30 | Security hygiene | ✅ | `#[forbid(unsafe_code)]` workspace-wide; rustls; non-root container; `cargo audit` in CI |

## Notes & Honest Gaps

- **Coverage (8):** critical logic — quoting math, engine pipeline, resilience,
  and GraphQL — is covered; exhaustive line coverage (e.g. every LLM/Postgres
  branch against a live backend) is left to integration environments.
- **Live venue connectivity:** the `OrderGateway` / feed are simulated. The port
  seam is exactly where a real FIX/WebSocket adapter drops in without touching
  the core.
- **Persistence:** the default store is in-memory; `PgBookStore` demonstrates the
  partitioned schema behind the `postgres` feature.
