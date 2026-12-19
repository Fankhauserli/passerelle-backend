# Multi-stage build for passerelle-backend (minimal non-root distroless image)
FROM rust:1.97-bookworm AS builder

WORKDIR /src

# Cache dependency compilation
COPY Cargo.toml Cargo.lock* ./
RUN mkdir -p src/bin \
    && echo "fn main() {}" > src/main.rs \
    && echo "fn main() {}" > src/bin/passerelle_sync.rs \
    && echo "" > src/lib.rs \
    && cargo build --release --locked 2>/dev/null || cargo build --release \
    && rm -rf src

COPY migrations ./migrations
COPY src ./src

# Touch source files so cargo rebuilds the real binaries cleanly
RUN touch src/lib.rs src/main.rs src/bin/passerelle_sync.rs \
    && cargo build --release --bins

# Prepare writable mountpoint owned by nonroot (65532:65532)
RUN mkdir -p /data/media/audio /data/media/diagrams \
    && chown -R 65532:65532 /data

FROM gcr.io/distroless/cc-debian12:nonroot

COPY --from=builder /src/target/release/passerelle-backend /usr/local/bin/passerelle-backend
COPY --from=builder /src/target/release/passerelle-sync /usr/local/bin/passerelle-sync
COPY --from=builder --chown=65532:65532 /data /data

USER 65532:65532
EXPOSE 8080
ENV PORT=8080
ENV MEDIA_ROOT=/data/media

ENTRYPOINT ["/usr/local/bin/passerelle-backend"]
