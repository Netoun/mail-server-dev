# syntax=docker/dockerfile:1

# ---- Web UI ----
# The UI is static output, so it is built once on the build platform, not under emulation.
FROM --platform=$BUILDPLATFORM oven/bun:1.4.4 AS web
WORKDIR /app
ENV HUSKY=0
COPY package.json bun.lock bunfig.toml ./
COPY packages/web/package.json packages/web/
RUN --mount=type=cache,target=/root/.bun/install/cache \
    bun install --frozen-lockfile --filter web
COPY packages/web packages/web
RUN bun run --filter web build

# ---- Server (static musl binary) ----
FROM rust:1.94-alpine AS server
WORKDIR /app
RUN apk add --no-cache musl-dev
# Install the toolchain pinned in rust-toolchain.toml in its own cached layer.
COPY rust-toolchain.toml ./
RUN rustup show active-toolchain
COPY Cargo.toml Cargo.lock ./
COPY packages/server packages/server
ARG TARGETPLATFORM
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,id=cargo-target-$TARGETPLATFORM,target=/app/target \
    cargo build --release --locked -p server && \
    cp target/release/server /app/server-binary

# ---- Runtime ----
FROM scratch
LABEL org.opencontainers.image.title="mail-server-dev" \
      org.opencontainers.image.description="Local SMTP server and web inbox for catching the mail your app sends in development" \
      org.opencontainers.image.source="https://github.com/Netoun/mail-server-dev" \
      org.opencontainers.image.licenses="MIT"
WORKDIR /app
COPY --from=server /app/server-binary /app/server
COPY --from=web /app/packages/web/dist /app/public
ENV STATIC_DIR=/app/public \
    API_PORT=1080 \
    SMTP_PORT=1025
EXPOSE 1080 1025
HEALTHCHECK --interval=10s --timeout=5s --retries=3 CMD ["/app/server", "healthcheck"]
CMD ["/app/server"]
