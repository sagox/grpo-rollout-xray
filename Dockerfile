FROM rust:1-slim AS builder
WORKDIR /src
COPY Cargo.toml ./
COPY crates ./crates
RUN cargo build --release --bin grpo-rollout-xray

FROM debian:bookworm-slim
COPY --from=builder /src/target/release/grpo-rollout-xray /usr/local/bin/grpo-rollout-xray
USER nobody
ENTRYPOINT ["grpo-rollout-xray", "mcp"]
