# One image serves the API and the built web app.

FROM node:24-slim AS web
RUN corepack enable
WORKDIR /app/web
COPY web/package.json web/pnpm-lock.yaml web/pnpm-workspace.yaml ./
RUN pnpm install --frozen-lockfile
COPY web ./
# The version shown in the app; the build has no Git history to read it from.
ARG ACEBAU_VERSION=dev
RUN pnpm build

FROM rust:1.100-slim-trixie AS api
WORKDIR /app
COPY Cargo.toml Cargo.lock rust-toolchain.toml ./
COPY crates ./crates
RUN cargo build --locked --release --bin acebau-api

FROM debian:trixie-slim
RUN useradd --system --uid 10001 acebau
COPY --from=api /app/target/release/acebau-api /usr/local/bin/acebau-api
COPY --from=web /app/web/build /usr/share/acebau/web
ENV ACEBAU_HOST=0.0.0.0 \
    ACEBAU_WEB_DIR=/usr/share/acebau/web
USER acebau
EXPOSE 8080
ENTRYPOINT ["acebau-api"]
CMD ["serve"]
