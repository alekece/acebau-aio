# The web app served by Caddy, which forwards API calls to the API container.

FROM node:24-slim AS build
RUN corepack enable
WORKDIR /app
COPY package.json pnpm-lock.yaml pnpm-workspace.yaml ./
RUN pnpm install --frozen-lockfile
COPY . ./
# The version shown in the app; the build has no Git history to read it from.
ARG ACEBAU_VERSION=dev
RUN pnpm build

FROM caddy:2-alpine
RUN adduser -S -D -H -u 10001 acebau && chown acebau /config /data
COPY Caddyfile /etc/caddy/Caddyfile
COPY --from=build /app/build /srv
USER acebau
EXPOSE 8080
