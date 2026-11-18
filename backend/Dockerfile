FROM rust:1.80-bullseye AS builder

WORKDIR /usr/src/vibecast

COPY Cargo.toml Cargo.lock* ./
RUN mkdir src && echo "fn main() {}" > src/main.rs
RUN cargo build --release || true
RUN rm -rf src

COPY . .
RUN cargo build --release

FROM debian:bullseye-slim

RUN apt-get update && apt-get install -y --no-install-recommends \
    ffmpeg \
    ca-certificates \
    curl \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app
COPY --from=builder /usr/src/vibecast/target/release/vibecast-backend /app/vibecast-backend
COPY migrations /app/migrations

ENV RUST_LOG=info
EXPOSE 8080

CMD ["/app/vibecast-backend"]
