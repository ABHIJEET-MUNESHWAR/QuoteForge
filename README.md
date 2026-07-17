# QuoteForge

[![CI](https://img.shields.io/badge/CI-fmt%20%7C%20clippy%20%7C%20test%20%7C%20audit-brightgreen)](.github/workflows/ci.yml)
[![Rust](https://img.shields.io/badge/rust-1.95-orange)](rust-toolchain.toml)
[![Edition](https://img.shields.io/badge/edition-2021-blue)](Cargo.toml)
[![License: MIT](https://img.shields.io/badge/license-MIT-yellow)](LICENSE)
[![Tests](https://img.shields.io/badge/tests-36%20passing-brightgreen)](#test-results)
[![unsafe](https://img.shields.io/badge/unsafe-forbidden-success)](Cargo.toml)

> A low-latency **market-making connector and quoting engine** in Rust. QuoteForge
> normalizes L2 market data, computes inventory-skewed micro-price quotes, and
> drives them to a venue behind a full stack of resilience primitives — with an
> agentic risk advisor, a GraphQL control plane, and first-class observability.

---

## Table of Contents

- [Why QuoteForge](#why-quoteforge)
- [Architecture](#architecture)
- [Quoting Pipeline](#quoting-pipeline)
- [Crate Layout](#crate-layout)
- [Domain Model](#domain-model)
- [Resilience](#resilience)
- [Agentic Quote Advisor](#agentic-quote-advisor)
- [GraphQL API](#graphql-api)
- [Getting Started](#getting-started)
- [Configuration](#configuration)
- [Observability](#observability)
- [Complexity](#complexity)
- [Test Results](#test-results)
- [Benchmarks](#benchmarks)
- [Docker & Compose](#docker--compose)
- [Design Guideline Coverage](#design-guideline-coverage)
- [License](#license)

---

## Why QuoteForge

Market making on a CeFi venue is a latency- and risk-sensitive loop: ingest a
book, decide where to quote, send orders, and pull instantly when the feed goes
stale or inventory gets dangerous. QuoteForge implements that loop with
production discipline:

- **No floating point on the money path.** Prices are integer ticks, sizes are
  integer lots, spreads are basis points — all fixed-point integer math with
  round-half-away-from-zero.
- **Fail-safe by construction.** The deterministic core owns every hard risk
  limit; the model advisor can only *widen* spreads, never override guards.
- **Every I/O boundary is resilient.** Rate limiting, retries with jitter,
  circuit breaking, and timeouts guard the order gateway.
- **Deterministic simulation.** A seeded feed generator (no `rand`) reproduces
  runs bit-for-bit for tests and demos.

## Architecture

Hexagonal / ports-and-adapters. Dependencies point inward; the domain crates
(`types`, `core`) know nothing about axum, GraphQL, or a database.

```mermaid
flowchart LR
    Feed[Market data feed] -->|MarketTick| Engine
    subgraph Core[quoteforge-core domain]
      Engine[QuotingEngine] --> Quoting[compute_quote pure]
      Engine --> Ports{{Ports}}
    end
    Advisor[quoteforge-ai advisor] -.advice.-> Engine
    Ports -->|OrderGateway| GW[Order gateway]
    Ports -->|BookRepository| Repo[(Book store)]
    Ports -->|EventSink| Bus[(Event bus)]
    Bus --> API[quoteforge-api GraphQL]
    API --> Clients[Clients / dashboards]
    Engine --- Resil[quoteforge-resilience: rate limit / retry / breaker / timeout]
```

## Quoting Pipeline

```mermaid
sequenceDiagram
    participant F as Feed
    participant E as QuotingEngine
    participant A as Advisor
    participant G as OrderGateway
    participant B as Event bus
    F->>E: on_tick(MarketTick)
    E->>E: rate limit (token bucket)
    E->>E: save book
    alt halted or stale feed or risk limit
      E->>B: Pulled(reason)
    else quote
      A-->>E: extra half-spread (bps)
      E->>E: compute_quote (micro-price - inventory skew +/- half spread)
      E->>G: place_quote (breaker + retry + timeout)
      G-->>E: ack
      E->>B: Quoted(quote, mid, latency)
    end
```

## Crate Layout

| Crate | Responsibility | I/O deps |
|---|---|---|
| `quoteforge-types` | Domain types: `Price`, `Quantity`, `Bps`, `OrderBook`, `Quote`, `RiskLimits` | none |
| `quoteforge-resilience` | `Clock`, timeout, retry (equal-jitter), circuit breaker, rate limiter | none |
| `quoteforge-core` | `QuotingEngine`, pure `compute_quote`, ports, events (CQRS) | none (traits only) |
| `quoteforge-ai` | `QuoteAdvisor` heuristic + optional LLM with graceful fallback | `reqwest` (feature) |
| `quoteforge-infra` | In-memory repo, broadcast bus, sim gateway, deterministic feed, optional Postgres | `tokio`, `sqlx` (feature) |
| `quoteforge-api` | async-graphql schema: Query / Mutation / Subscription | `async-graphql` |
| `quoteforge-node` | Composition root, CLI, telemetry, axum server, benches | everything |

## Domain Model

- **`Price(i64)`** — integer ticks, always positive, validated.
- **`Quantity(i64)`** — integer lots, always positive.
- **`Bps(i64)`** — basis points with `apply()` doing round-half-away-from-zero.
- **`OrderBook`** — bids descending, asks ascending; the constructor rejects
  crossed or mis-sorted books, so downstream math trusts the top of book.
  Exposes `mid_ticks`, `microprice_ticks` (Gatheral size-weighted micro-price),
  and `spread_bps`.
- **`RiskLimits`** — `max_inventory`, `min_half_spread_bps`, `skew_bps_per_lot`,
  `clip`. Consulted on every tick.

`compute_quote` is pure and O(1): fair value = micro-price, reservation price =
fair shifted against inventory, bid/ask placed a `max(floor, floor + advice)`
half-spread around it, with hard inventory guards that pull the growing side.

## Resilience

`quoteforge-resilience` is a dependency-light toolkit, all generic over a
`Clock` trait so time is injectable in tests:

- **`RateLimiter<C>`** — token bucket protecting the inbound tick path.
- **`retry_if`** — bounded retries with **equal-jitter** backoff computed from
  the system clock (no `rand` dependency).
- **`CircuitBreaker<C>`** — Closed → Open → HalfOpen around the order gateway.
- **`with_timeout`** — deadline on every gateway call.

The engine composes them: `breaker.acquire()` → `retry_if(place with timeout)` →
`on_success` / `on_failure`.

## Agentic Quote Advisor

`quoteforge-ai` exposes a `QuoteAdvisor` trait returning extra half-spread bps.

- **`HeuristicAdvisor`** (default, always available) widens on feed latency and
  inventory utilization — deterministic and offline.
- **`LlmAdvisor`** (feature `llm`) asks an LLM for a defensive spread and
  **always falls back to the heuristic** on any error (missing key, timeout,
  unparseable answer). The network is never on the critical path, and the model
  can never tighten inside the risk floor.

## GraphQL API

GraphQL is chosen over REST because the read surface exposes well over five
related resources plus live subscriptions.

- **Query**: `apiVersion`, `book`, `books`, `inventory`, `breakerState`,
  `isHalted`, `stats`
- **Mutation**: `ingestTick`, `applyFill`, `setHalted`
- **Subscription**: `quoteEvents`

The schema is depth- (12) and complexity- (512) limited. A GraphQL Playground is
served at `GET /graphql`.

## Getting Started

```bash
# Build everything
cargo build --workspace

# Run the full test suite (all features)
cargo test --workspace --all-features

# Deterministic offline simulation
cargo run --bin quoteforge -- simulate --ticks 1000

# Start the server (GraphQL + metrics)
cargo run --bin quoteforge -- serve --listen 127.0.0.1:8080
```

Then open <http://127.0.0.1:8080/graphql> for the Playground, or:

```bash
curl -s localhost:8080/health/ready
curl -s -X POST localhost:8080/graphql -H 'content-type: application/json' \
  -d '{"query":"{ apiVersion stats { trackedInstruments breakerState } }"}'
```

Optional features:

```bash
cargo run --features llm --bin quoteforge -- serve       # LLM advisor
cargo build --features postgres                          # Postgres book store
```

## Configuration

Copy [.env.example](.env.example) to `.env`. Key variables: `QUOTEFORGE_LISTEN`,
`QUOTEFORGE_BUS_CAPACITY`, `RUST_LOG`, and (feature-gated) `QUOTEFORGE_LLM_*`,
`DATABASE_URL`. CLI flags override environment variables.

## Observability

- **Structured tracing** in JSON via `tracing` + `tracing-subscriber`.
- **Prometheus metrics** at `GET /metrics`:
  `quoteforge_ticks_total`, `quoteforge_quotes_placed_total`,
  `quoteforge_quotes_pulled_total`, `quoteforge_gateway_failures_total`,
  `quoteforge_fills_total`.
- **Health**: `GET /health/live`, `GET /health/ready`.
- Ready-to-load Prometheus rules, Alertmanager routes, and a Grafana dashboard
  live in [`monitoring/`](monitoring).

## Complexity

| Operation | Time | Space |
|---|---|---|
| `OrderBook::mid_ticks` / `microprice_ticks` / `spread_bps` | O(1) | O(1) |
| `compute_quote` | O(1) | O(1) |
| `QuotingEngine::on_tick` | O(1) amortized (+ port I/O) | O(1) |
| `RateLimiter::try_acquire` | O(1) | O(1) |
| `CircuitBreaker::acquire` | O(1) | O(1) |
| `SimFeed::next_tick` | O(1) | O(1) |
| `MemoryBookRepository::latest` | O(n) instruments | O(n) |

## Test Results

`cargo test --workspace --all-features` — **36 passing, 0 failing**.

| Crate | Tests | Focus |
|---|---:|---|
| `quoteforge-types` | 8 | unit validation, book ordering, micro-price, bps rounding |
| `quoteforge-resilience` | 9 | breaker transitions, token bucket, retry (paused clock) |
| `quoteforge-core` | 10 | quoting math, engine pipeline (happy / stale / halt / failure / fills) |
| `quoteforge-ai` | 3 | heuristic scoring, LLM fallback |
| `quoteforge-infra` | 5 | repo round-trip, broadcast delivery, flaky gateway, deterministic feed |
| `quoteforge-api` | 1 | end-to-end GraphQL ingest + query |
| **Total** | **36** | |

## Benchmarks

Criterion benches live in
[`crates/quoteforge-node/benches/quote_bench.rs`](crates/quoteforge-node/benches/quote_bench.rs):

```bash
cargo bench -p quoteforge-node
```

They measure the hot pure paths `compute_quote` and `microprice_ticks`.

## Docker & Compose

```bash
docker build -t quoteforge .
docker compose up quoteforge                 # service only
docker compose --profile monitoring up       # + Prometheus/Alertmanager/Grafana
docker compose --profile postgres up         # + Postgres
```

The image is a multi-stage build on `rust:1.95-bookworm` → `debian:bookworm-slim`
running as a non-root user (uid 10001).

## Design Guideline Coverage

See [EVALUATION.md](EVALUATION.md) for a point-by-point self-assessment against
the 30 engineering guidelines.

## License

MIT — see [LICENSE](LICENSE).
