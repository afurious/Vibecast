FROM rust:1-bookworm AS builder

WORKDIR /usr/src/vibecast

COPY Cargo.toml Cargo.lock* ./
RUN mkdir src && echo "fn main() {}" > src/main.rs
RUN cargo build --release || true
RUN rm -rf src

COPY . .
RUN sed -i '68s/\.recv_expect(/\.recv_expect::<()>(/' \
    /usr/local/cargo/registry/src/*/sqlx-postgres-0.7.4/src/connection/executor.rs && \
    sed -i '280s/\.recv_expect(/\.recv_expect::<()>(/; 314s/\.recv_expect(/\.recv_expect::<()>(/; 350s/\.recv_expect(/\.recv_expect::<()>(/; 351s/\.recv_expect(/\.recv_expect::<()>(/' \
    /usr/local/cargo/registry/src/*/sqlx-postgres-0.7.4/src/copy.rs
RUN cargo build --release

FROM debian:bookworm-slim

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
