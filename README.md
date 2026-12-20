# passerelle-backend

Backend API, content sync engine, media Range streaming, and Zitadel OIDC BFF/JWT auth for the Passerelle 2027 study platform (Rust / Axum / SQLx / PostgreSQL).

See [GLOSSARY.md](./GLOSSARY.md) for the ubiquitous Passerelle domain vocabulary.

## Media security

### Architecture (no public S3 route)

```
Browser / mobile app
        │  authenticated HTTP (RequireUser session/JWT)
        ▼
Rust backend  /api/media/audio/{filename}
              /api/media/diagrams/{filename}
        │  MediaStore (EncryptedMediaStore → LocalMediaStore | S3MediaStore)
        ▼
Private SeaweedFS S3 bucket (not publicly routed)
```

* Media is fetched **only** through the authenticated Rust routes `/api/media/audio/{filename}` and
  `/api/media/diagrams/{filename}`. The S3 bucket must stay private: never expose it via a public
  ingress route, anonymous bucket policy, or presigned URLs.
* The client never receives S3 URLs, ciphertext, or direct object access. Authorization comes from
  the `RequireUser` extractor, ETag/304 handling uses the plaintext SHA-256 from `media_assets`, and
  responses keep `Content-Length`, `Content-Range`, `Accept-Ranges: bytes`, `ETag`,
  `Cache-Control: private`, and `X-Content-Type-Options: nosniff`.
* Every write path (`POST /api/admin/sync/media/{kind}/{filename}` from `passerelle-sync` or the
  sync API) goes through `state.media_store.put_object`; there are no direct S3 writers in the
  application.

### Encryption at rest (`PSL1` container)

When S3 is configured, S3 objects are encrypted at rest with chunked AEAD
(XChaCha20-Poly1305, 32-byte key) via `EncryptedMediaStore`:

* Header (25 bytes): magic `PSL1` | version `0x01` | `chunk_size` u32 BE (1 MiB default) |
  16-byte random per-object nonce prefix.
* Body: independently encrypted chunks; nonce = `nonce_prefix` || chunk index (u64 BE);
  Poly1305 tag (16 bytes) appended per chunk.
* AAD binds magic, format version, chunk size, object key (`storage_rel_path`, e.g.
  `audio/EP01_...mp3`), and chunk index, so chunks cannot be moved between objects or reordered.
* S3 `Content-Type` is uniformly `application/octet-stream`; filenames/MIME types live only in
  PostgreSQL.
* Existing plaintext objects (without the `PSL1` magic) are still detected and served unchanged
  while a warning/counter (`media_legacy_plaintext_served_total`) is emitted, so migration is safe.

Range reads are plaintext-transparent: the store probes only the header/size (tiny S3 Range GET),
parses the client `Range` against the **plaintext** length, maps it to the minimal encrypted chunk
span, fetches only those bytes via S3 Range GETs, authenticates/decrypts each chunk, and slices the
exact requested bytes. Full-file GETs and ranges above 1 MiB stream lazily (up to 4 chunks per S3
fetch, ~4 MiB bounded memory). Invalid ranges return `416` with `Content-Range: bytes */<plaintext_len>`.

### Configuration and key contract

* `MEDIA_ENCRYPTION_KEY`: 64 hex characters = 32 bytes, e.g. `openssl rand -hex 32`.
  Inject from a Kubernetes secret as an environment variable of the same name. Treat it as
  persistent: changing the key makes existing encrypted objects unreadable (no online key-rotation
  endpoint yet).
* **Fail closed:** when the full S3 configuration is present (`S3_ENDPOINT`, `S3_BUCKET`,
  `S3_ACCESS_KEY_ID`, `S3_SECRET_ACCESS_KEY`), startup refuses to proceed if
  `MEDIA_ENCRYPTION_KEY` is missing, empty, or not valid 32-byte hex. An explicitly set invalid key
  also fails startup for local mode.
* Local development without S3 may omit `MEDIA_ENCRYPTION_KEY`; `LocalMediaStore` then stays
  plaintext. If the key is set, local storage is wrapped and encrypted (`local+encrypted`).
* Media backend reporting reflects encryption (`s3+encrypted` in sync media/content responses).

### Migrating existing plaintext S3 objects

Deploy the new backend with `MEDIA_ENCRYPTION_KEY` first, then run the admin-sync protected,
idempotent migration endpoint once (bounded concurrency 2; skips objects that already carry the
`PSL1` magic):

```bash
curl -sS -X POST \
  -H "X-Sync-Token: $SYNC_ADMIN_TOKEN" \
  https://passerelle.voyagera.ch/api/admin/sync/media/encrypt-existing
```

It iterates `media_assets.storage_rel_path`, reads each legacy object, encrypts it in memory, and
replaces the S3 object with a single PUT (no plaintext temp files). Response counts:
`scanned`, `encrypted`, `already_encrypted`, `failed`, `plaintext_bytes_encrypted`,
`ciphertext_bytes_written`, `media_backend`, and up to 20 `errors`. Re-running is safe.
