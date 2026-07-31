
FROM rust:slim AS builder
WORKDIR /app

RUN apt-get update && apt-get install -y pkg-config libssl-dev && rm -rf /var/lib/apt/lists/*

COPY backend/Cargo.toml backend/Cargo.toml
COPY backend/crates/api-gateway/Cargo.toml backend/crates/api-gateway/Cargo.toml
COPY backend/crates/api-gateway/src backend/crates/api-gateway/src
COPY backend/crates/document-store/Cargo.toml backend/crates/document-store/Cargo.toml
COPY backend/crates/document-store/src backend/crates/document-store/src
COPY backend/crates/indexer/Cargo.toml backend/crates/indexer/Cargo.toml
COPY backend/crates/indexer/src backend/crates/indexer/src
COPY backend/crates/ranking/Cargo.toml backend/crates/ranking/Cargo.toml
COPY backend/crates/ranking/src backend/crates/ranking/src
COPY backend/crates/semantic-client/Cargo.toml backend/crates/semantic-client/Cargo.toml
COPY backend/crates/semantic-client/src backend/crates/semantic-client/src

WORKDIR /app/backend
RUN cargo build --release -p api-gateway


FROM debian:bookworm-slim
WORKDIR /app

RUN apt-get update && apt-get install -y ca-certificates && rm -rf /var/lib/apt/lists/*

COPY --from=builder /app/backend/target/release/api-gateway /app/api-gateway

EXPOSE 8080
ENV RUST_LOG=info
ENV INDEX_PATH=/data/index
ENV SEMANTIC_SEARCH_URL=http://semantic-search:8001

CMD ["/app/api-gateway"]
