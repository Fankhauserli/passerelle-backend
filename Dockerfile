# Multi-stage build for passerelle-backend (minimal non-root distroless image, digest-pinned)
FROM rust:1.97-bookworm@sha256:0e2bcaef56d041a486784e54104a81aebe0da44bd03019bd70bc0401e42e4a97 AS builder

WORKDIR /src

# Cache dependency compilation strictly locked to Cargo.lock
COPY Cargo.toml Cargo.lock ./
RUN mkdir -p src/bin \
    && echo "fn main() {}" > src/main.rs \
    && echo "fn main() {}" > src/bin/passerelle_sync.rs \
    && echo "" > src/lib.rs \
    && cargo build --release --locked \
    && rm -rf src

COPY migrations ./migrations
COPY src ./src

# Rebuild real binaries strictly locked to Cargo.lock
RUN touch src/lib.rs src/main.rs src/bin/passerelle_sync.rs \
    && cargo build --release --locked --bins

# Prepare writable mountpoint owned by nonroot (65532:65532)
RUN mkdir -p /data/media/audio /data/media/diagrams \
    && chown -R 65532:65532 /data

FROM gcr.io/distroless/cc-debian12:nonroot@sha256:9dac0a79194e45a7da0158a9c6da57b217585af0786db3845d1f0ec1a0dd182f

COPY --from=builder /src/target/release/passerelle-backend /usr/local/bin/passerelle-backend
COPY --from=builder /src/target/release/passerelle-sync /usr/local/bin/passerelle-sync
COPY --from=builder --chown=65532:65532 /data /data

USER 65532:65532
EXPOSE 8080 9090
ENV PORT=8080
ENV METRICS_PORT=9090
ENV MEDIA_ROOT=/data/media

ENTRYPOINT ["/usr/local/bin/passerelle-backend"]
