FROM rust:1.88-slim-bookworm AS builder

WORKDIR /app

RUN apt-get update \
    && apt-get install -y --no-install-recommends pkg-config \
    && rm -rf /var/lib/apt/lists/*

COPY Cargo.toml Cargo.lock ./
COPY src ./src
COPY benches ./benches

RUN cargo build --release --locked
RUN strip target/release/cex

FROM debian:bookworm-slim AS runtime

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates tini \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd --system --gid 1000 cex \
    && useradd --system --uid 1000 --gid cex --create-home --home-dir /app cex

WORKDIR /app

COPY --from=builder --chown=cex:cex /app/target/release/cex /usr/local/bin/cex
COPY --chown=cex:cex web ./web

ENV CEX_BIND_ADDR=0.0.0.0:8088 \
    CEX_WEB_DIR=/app/web \
    RUST_LOG=info,cex=info

USER cex

EXPOSE 8088

ENTRYPOINT ["/usr/bin/tini", "--"]
CMD ["cex"]