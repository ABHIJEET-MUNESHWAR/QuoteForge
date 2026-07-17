# ---- Builder ------------------------------------------------------------------
FROM rust:1.95-bookworm AS builder

WORKDIR /app

# Cache dependencies first for faster incremental builds.
COPY Cargo.toml rust-toolchain.toml ./
COPY crates ./crates

RUN cargo build --release --bin quoteforge

# ---- Runtime ------------------------------------------------------------------
FROM debian:bookworm-slim AS runtime

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --user-group --home /nonexistent --shell /usr/sbin/nologin app

COPY --from=builder /app/target/release/quoteforge /usr/local/bin/quoteforge

USER app
EXPOSE 8080

ENV QUOTEFORGE_LISTEN=0.0.0.0:8080 \
    RUST_LOG=info

ENTRYPOINT ["/usr/local/bin/quoteforge"]
CMD ["serve"]
