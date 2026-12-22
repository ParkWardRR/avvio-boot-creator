FROM docker.io/library/rust:1-bookworm AS builder
WORKDIR /build
COPY Cargo.toml Cargo.lock* ./
COPY crates/ crates/
RUN cargo build --release

FROM docker.io/library/debian:bookworm-slim
COPY --from=builder /build/target/release/avvio /usr/local/bin/avvio
ENTRYPOINT ["avvio"]
