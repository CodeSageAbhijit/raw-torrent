# Multi-stage build for the RawTorrent aggregator service.
# Free-tier friendly: the final image is small (static-ish, no runtime deps beyond the binary).
FROM rust:1.83-slim AS build
WORKDIR /app

# Cache dependencies first for faster rebuilds.
COPY Cargo.toml Cargo.lock* ./
RUN mkdir src && echo "fn main() {}" > src/main.rs && echo "" > src/lib.rs \
    && cargo build --release 2>/dev/null || true

# Real sources.
COPY src ./src
RUN touch src/main.rs src/lib.rs && cargo build --release

FROM debian:bookworm-slim AS runtime
WORKDIR /app
# ca-certificates needed for HTTPS calls to torrent sources.
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*
COPY --from=build /app/target/release/aggregator-server /usr/local/bin/aggregator-server

ENV PORT=3000
EXPOSE 3000
# Non-root user.
RUN useradd -r aggregator && chown aggregator /usr/local/bin/aggregator-server
USER aggregator
CMD ["aggregator-server"]