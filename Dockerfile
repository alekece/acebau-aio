# The API image; the web app has its own image, built from `web/Dockerfile`.

FROM rust:1.100-slim-trixie AS api
WORKDIR /app
COPY Cargo.toml Cargo.lock rust-toolchain.toml ./
COPY crates ./crates
RUN cargo build --locked --release --bin acebau-api

FROM debian:trixie-slim
RUN useradd --system --uid 10001 acebau
COPY --from=api /app/target/release/acebau-api /usr/local/bin/acebau-api
ENV ACEBAU_HOST=0.0.0.0
USER acebau
EXPOSE 8080
ENTRYPOINT ["acebau-api"]
CMD ["serve"]
