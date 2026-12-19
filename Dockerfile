# The API image, which also holds the MCP server; the web app has its own image, built from `web/Dockerfile`.

FROM rust:1.100-slim-trixie AS chef
RUN cargo install --locked cargo-chef@0.1.78
WORKDIR /app

# The dependencies build in their own layer, reused until a manifest or the lockfile changes.
FROM chef AS planner
COPY Cargo.toml Cargo.lock rust-toolchain.toml ./
COPY crates ./crates
RUN cargo chef prepare --recipe-path recipe.json

FROM chef AS api
COPY rust-toolchain.toml ./
COPY --from=planner /app/recipe.json ./
RUN cargo chef cook --locked --release --recipe-path recipe.json --bin acebau-api --bin acebau-mcp
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
RUN cargo build --locked --release --bin acebau-api --bin acebau-mcp

FROM debian:trixie-slim
# The MCP server's HTTP client refuses to start without the system's certificate authorities.
RUN apt-get update \
    && apt-get install --yes --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*
RUN useradd --system --uid 10001 acebau \
    && install --directory --owner acebau /var/lib/acebau/storage
COPY --from=api /app/target/release/acebau-api /app/target/release/acebau-mcp /usr/local/bin/
ENV ACEBAU_HOST=0.0.0.0 ACEBAU_MCP_HOST=0.0.0.0 ACEBAU_STORAGE_DIR=/var/lib/acebau/storage
USER acebau
EXPOSE 8080
ENTRYPOINT ["acebau-api"]
CMD ["serve"]
