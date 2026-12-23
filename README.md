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

### Encryption at rest (`PSL2` v2 container)

When S3 is configured, S3 objects are encrypted at rest with chunked AEAD
(XChaCha20-Poly1305, 32-byte key) via `EncryptedMediaStore`:

* Header (**41 bytes**, all integers big-endian):
  | Offset | Field | Size | Meaning |
  |---|---:|---:|---|
  | 0 | magic | 4 B | `PSL2` |
  | 4 | version | 1 B | `0x02` |
  | 5 | `chunk_size` | 4 B | u32 plaintext chunk size; accepted range 64 KiB..=2 MiB, default 1 MiB |
  | 9 | `plaintext_len` | 8 B | u64 total plaintext length |
  | 17 | `chunk_count` | 8 B | u64 chunk count (`0` for empty plaintext, else `ceil(plaintext_len / chunk_size)`) |
  | 25 | `nonce_prefix` | 16 B | random per-object nonce prefix |
  | 41 | — | — | body starts here |
* Body: `chunk_count` independently encrypted chunks. Every non-final plaintext chunk is exactly
  `chunk_size` bytes; the final chunk is the remainder and may be shorter (or exactly `chunk_size`).
  Empty plaintext is a header-only 41-byte object.
* Nonce = `nonce_prefix` (16 B) || chunk index (u64 BE); Poly1305 tag (16 B) appended per chunk.
* AAD = `PSL2` || version || `chunk_size` || `plaintext_len` || `chunk_count` ||
  `rel_path.len()` (u32 BE) || `rel_path` || chunk index (u64 BE). This authenticates the total
  plaintext length and chunk count in addition to object key, chunk position, format version, and
  chunking parameters, so chunks cannot be moved between objects/reordered and the object cannot be
  truncated at a chunk boundary, truncated to the header, extended with trailing bytes, or have its
  length/count rewritten.
* Exact encrypted object size = `41 + plaintext_len + 16 * chunk_count`. Readers verify the actual
  object size (from the probe Range response's `Content-Range` total) against this exact value
  before serving any bytes. Chunk sizes outside 64 KiB..=2 MiB are rejected and the probe reads at
  most 41 bytes, so a tampered header cannot drive oversized pre-auth allocations or reads.
* S3 `Content-Type` is uniformly `application/octet-stream`; filenames/MIME types live only in
  PostgreSQL.

### Strict fail-closed reads (no plaintext/v1 fallback)

* `get_object` accepts **only** authenticated `PSL2` v2 objects. Legacy plaintext objects (any
  non-`PSL2` bytes, including `PSL1` v1 containers) fail closed with an error log and HTTP 500 —
  there is no raw storage passthrough. Deploying this version therefore requires running the
  migration below immediately; pre-v2 objects are not served until migrated.
* `serve_media` additionally compares the decrypted plaintext `total_length` against
  `media_assets.byte_size` and fails closed (with a warning) on mismatch. ETag/304 handling still
  uses the plaintext SHA-256 from `media_assets`.
* Range reads are plaintext-transparent: the store probes only the header/size (tiny S3 Range GET),
  parses the client `Range` against the **plaintext** length, maps it to the minimal encrypted chunk
  span, fetches only those bytes via S3 Range GETs, authenticates/decrypts each chunk, and slices the
  exact requested bytes. Full-file GETs and ranges above 1 MiB stream lazily (up to 4 chunks per S3
  fetch, ~4 MiB bounded memory). Invalid ranges return `416` with
  `Content-Range: bytes */<plaintext_total_len>`; S3 416 responses preserve the backend's real
  total when present (no legacy `bytes */0`).
* Legacy `PSL1` v1 objects are decrypted only by the crate-private migration-only `legacy_v1`
  helper in `src/media/crypto.rs`, which is not reachable from `get_object` or media routes.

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

### Migrating existing objects to `PSL2` v2 (`POST /api/admin/sync/media/encrypt-existing`)

After deploying the new backend with the existing `MEDIA_ENCRYPTION_KEY`, run the admin-sync
protected, idempotent migration endpoint immediately:

```bash
curl -sS -X POST \
  -H "X-Sync-Token: $SYNC_ADMIN_TOKEN" \
  https://passerelle.voyagera.ch/api/admin/sync/media/encrypt-existing
```

The endpoint iterates `media_assets.storage_rel_path` with bounded concurrency 2 and, per object:

* legacy plaintext object → encrypted as `PSL2` v2, counted in `encrypted`;
* legacy `PSL1` v1 object → decrypted via the migration-only v1 reader and re-encrypted as `PSL2`
  v2, counted in `upgraded`;
* already-`PSL2` v2 object → validated (header/size/`byte_size`) and skipped, counted in
  `already_encrypted`;
* any plaintext recovered from storage is verified against `media_assets.byte_size` and
  `media_assets.sha256_hex` before a single replacement PUT; mismatches or decryption/tamper errors
  fail the object (`failed`) without overwriting it. No plaintext temp files are written; reads are
  bounded (64 MiB plaintext, 66 MiB stored v1).

Race safety: each object's read/encrypt/PUT (migration) and PUT/DB-upsert (upload) run inside a
PostgreSQL transaction holding `pg_advisory_xact_lock(hashtextextended('passerelle:media:' ||
storage_rel_path, 0))`. The per-object lock is shared by `PUT /api/admin/sync/media/{kind}/{filename}`
and the migration, held only around that object, and released on commit/rollback, so a migration
cannot overwrite a concurrent newer upload.

Response JSON:
`scanned`, `encrypted`, `upgraded`, `already_encrypted`, `failed`,
`plaintext_bytes_encrypted` (total plaintext bytes of encrypted + upgraded objects),
`ciphertext_bytes_written`, `media_backend`, and up to 20 `errors` entries
(`{"rel_path": ..., "error": ...}`). Re-running is safe: the live bucket's 83 objects are
already all `PSL2` v2, so a run reports `scanned=83`, `encrypted=0`, `upgraded=0`,
`already_encrypted=83`, `failed=0` (the one-time migration from legacy `PSL1` v1 reported
`scanned=83`, `upgraded=83`). Repeating the call is a no-op: any `PSL2` v2 object is validated
and skipped.

## Account, legal consent & data-subject rights (Swiss revFADP / EU GDPR)

Authenticated account endpoints live under `/api/me`:

* `GET /api/me` returns the profile plus `legal_consent`:
  `{ "required_version": "2026-12-23", "accepted": bool, "accepted_at": ... }`.
  Acceptance is persisted in `user_consents` (migration `0005_legal_privacy.sql`); the latest row
  for key `terms_privacy_age` decides `accepted`, which is true only for the current required
  version.
* `PATCH /api/me` updates `preferred_lang` / `theme` and returns the same `MeResponse`.
* `POST /api/me/consent` with `{ "age_confirmed": true }` records acceptance of the current legal
  consent version idempotently and returns the updated `MeResponse`. `age_confirmed: false` is
  rejected with HTTP 422 (`VALIDATION_ERROR`).
* `GET /api/me/export` returns a JSON data export (`format_version: 1`, `exported_at`, `profile`,
  `consents`, plus arrays for every user-scoped study/gamification table) with
  `Cache-Control: no-store` and `Content-Disposition: attachment; filename="passerelle-datenexport.json"`.
  Session tokens and credential hashes are never included.
* `DELETE /api/me` deletes the user row in a transaction (all user-scoped tables and sessions
  cascade via `ON DELETE CASCADE`), clears the session cookie, and returns
  `{ "ok": true, "deleted": true, "logout_url": ... }`.

`/api/me`, `/api/me/consent`, and `/api/me/export` stay reachable without current legal consent so
existing users can review their status and accept. Every other `/api/` route requires a stored
consent matching the current required version, otherwise `RequireUser` rejects the request with
HTTP 403 (`FORBIDDEN`, `"legal consent required"`). Unauthenticated requests still return 401, and
role-denied requests still return 403 before any consent lookup/write. `/auth/logout` and non-API
routes are outside the consent gate.

## Content sync

`passerelle-sync --vault <vault> --supplements content/supplements --api-url <url> --token <token>`
parses the vault and idempotently uploads changed media plus a content batch to
`POST /api/admin/sync/content`. Documents whose `content_hash` matches the stored hash are skipped;
pass `--force` (sets `force_resync` in the payload) after parser changes such as the math-aware
table splitter so every document's stored `structured_json` is regenerated. Media uploads remain
diffed by SHA-256 and are skipped when unchanged.
