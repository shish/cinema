FROM node:26 AS build-frontend
COPY frontend /app/frontend
WORKDIR /app/frontend
RUN npm install
RUN npm run build

FROM build-frontend AS test-frontend
RUN npm run lint && npx tsc --noEmit && npm test

FROM rust:1.101 AS build-backend
COPY backend /app/backend
WORKDIR /app/backend
RUN cargo build --release --bin cinema && \
    cp target/release/cinema /app/cinema

FROM rust:1.101 AS test-backend
COPY backend /app/backend
WORKDIR /app/backend
RUN rustup component add rustfmt clippy
RUN cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test

FROM debian:stable-slim AS production
EXPOSE 2001
HEALTHCHECK --interval=1m --timeout=3s --start-interval=1s --start-period=30s \
    CMD curl --fail http://127.0.0.1:2001/ || exit 1
RUN apt update && apt install -y curl && rm -rf /var/lib/apt/lists/*
COPY --from=build-backend /app/cinema /app/
COPY --from=build-frontend /app/frontend/dist /app/dist

WORKDIR /app
ENV RUST_LOG=info
CMD ["/app/cinema", "--spa", "/app/dist"]
