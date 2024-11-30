FROM rust:1.80.1 AS builder

WORKDIR /usr/rovhul
COPY Cargo.toml Cargo.toml
COPY Cargo.lock Cargo.lock
COPY src src
COPY .cargo .cargo

RUN cargo build --release

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y libc6 && rm -rf /var/lib/apt/lists/*
COPY --from=builder /usr/rovhul/target/release/rovhul /usr/local/bin/rovhul
ENTRYPOINT ["rovhul"]

