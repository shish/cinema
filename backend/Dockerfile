FROM rust:1.99 AS base
COPY Cargo.toml Cargo.lock /app/
WORKDIR /app

FROM base AS test
COPY src /app/src
RUN rustup component add clippy && cargo test && cargo clippy -- -D warnings

FROM base AS production
RUN mkdir src && echo "fn main() {println!(\"stub\")}" > /app/src/main.rs && cargo build --release && rm -rf src target/release/deps/cinema*
COPY src /app/src
RUN cargo build --release
ENV RUST_LOG=info
CMD ["/app/target/release/cinema"]
