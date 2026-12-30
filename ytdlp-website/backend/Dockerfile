# Stage 1: Build Rust binary
FROM rust:1-slim-bookworm AS builder

WORKDIR /app

COPY Cargo.toml Cargo.lock ./
RUN mkdir src && echo "fn main() {}" > src/main.rs \
    && cargo build --release -j 1 \
    && rm -rf src

COPY src ./src
RUN touch src/main.rs && cargo build --release -j 1

# Stage 2: Runtime
FROM debian:bookworm-slim

RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    curl \
    ffmpeg \
    python3 \
    python3-pip \
    unzip \
    nodejs \
    && curl -fsSL https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp \
       -o /usr/local/bin/yt-dlp \
    && chmod a+rx /usr/local/bin/yt-dlp \
    && python3 -m pip install --break-system-packages \
       bgutil-ytdlp-pot-provider==2.0.2 \
    && curl -fsSL https://deno.land/install.sh | DENO_INSTALL=/usr/local sh `
    && rm -rf /var/lib/apt/lists/*

COPY yt-dlp.conf /etc/yt-dlp.conf

WORKDIR /app
COPY --from=builder /app/target/release/ytdlp-backend /usr/local/bin/ytdlp-backend

ENV HOST=0.0.0.0 \
    PORT=8080 \
    MAX_CONCURRENT_JOBS=4 \
    JOB_TTL_SECS=1800

EXPOSE 8080

CMD ["ytdlp-backend"]
