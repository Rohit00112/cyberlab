# syntax=docker/dockerfile:1
# Every Rust program of the platform. Targets: platform (API, worker, tools), docker-gate, wireguard-gate.
FROM rust:1.100-bookworm AS builder
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY migrations ./migrations
# Fewer jobs need less memory: --build-arg CARGO_BUILD_JOBS=2
ARG CARGO_BUILD_JOBS
RUN --mount=type=cache,target=/usr/local/cargo/registry --mount=type=cache,target=/src/target \
    export CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-$(nproc)} \
    && cargo build --release --locked --bins \
    && install -Dt /out target/release/cyberlab target/release/cyberlab-api target/release/cyberlab-worker \
        target/release/cyberlab-docker-gate target/release/cyberlab-wireguard-gate

FROM debian:bookworm-slim AS platform
# curl is for the health check only.
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --home-dir /app cyberlab \
    && install -d -o cyberlab -g cyberlab /app/data/research
COPY --from=builder /out/cyberlab /out/cyberlab-api /out/cyberlab-worker /usr/local/bin/
WORKDIR /app
USER cyberlab
EXPOSE 8000
CMD ["cyberlab-api"]

# The gates run as root inside the container, because the socket of the engine and `wg` belong to root.
# The compose files take away every capability that they do not need.
FROM debian:bookworm-slim AS docker-gate
COPY --from=builder /out/cyberlab-docker-gate /usr/local/bin/
HEALTHCHECK --interval=10s --timeout=3s --retries=5 CMD ["cyberlab-docker-gate", "health"]
ENTRYPOINT ["cyberlab-docker-gate"]

FROM debian:bookworm-slim AS wireguard-gate
RUN apt-get update && apt-get install -y --no-install-recommends wireguard-tools && rm -rf /var/lib/apt/lists/*
COPY --from=builder /out/cyberlab-wireguard-gate /usr/local/bin/
HEALTHCHECK --interval=10s --timeout=3s --retries=5 CMD ["cyberlab-wireguard-gate", "health"]
ENTRYPOINT ["cyberlab-wireguard-gate"]
