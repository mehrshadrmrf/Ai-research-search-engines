
FROM rust:slim AS builder
WORKDIR /app

RUN apt-get update && apt-get install -y pkg-config libssl-dev && rm -rf /var/lib/apt/lists/*

COPY crawler/Cargo.toml crawler/Cargo.toml
COPY crawler/src crawler/src

WORKDIR /app/crawler
RUN cargo build --release


FROM debian:bookworm-slim
WORKDIR /app

RUN apt-get update && apt-get install -y ca-certificates && rm -rf /var/lib/apt/lists/*

COPY --from=builder /app/crawler/target/release/crawler /app/crawler

ENV RUST_LOG=info
ENV CRAWLER_USER_AGENT="AIResearchSearchEngineBot/0.1 (+https://example.com/bot-info)"

ENTRYPOINT ["/bin/sh", "-c", "/app/crawler seed && exec /app/crawler run"]
