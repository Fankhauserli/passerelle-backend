//! Transparent chunked-AEAD media-at-rest wrapper around any [`MediaStore`].
//!
//! Reads probe only the object header/size (a tiny Range GET) and serve **only**
//! authenticated `PSL2` v2 containers. Legacy plaintext objects and legacy `PSL1` v1
//! containers fail closed (no raw storage passthrough, no v1 serving). The admin
//! migration path (`migrate_object`) is the only code allowed to read v1 objects: it
//! decrypts them through the crate-private `legacy_v1` helper and immediately
//! re-encrypts them as `PSL2` v2.
//!
//! For `PSL2` objects the exact encrypted size is verified against the authenticated
//! header (`HEADER_LEN + plaintext_len + 16 * chunk_count`) before any bytes are served;
//! plaintext byte ranges are mapped onto the minimal set of encrypted chunks, which are
//! authenticated/decrypted before exposing any plaintext.

use crate::error::{AppError, AppResult};
use crate::media::crypto::{
    is_encrypted_magic, legacy_v1, parse_header, EncryptedHeader, Layout, MediaCipher,
    MediaEncryptionKey, DEFAULT_CHUNK_SIZE, HEADER_LEN, MAX_CHUNK_SIZE, MIN_CHUNK_SIZE, TAG_LEN,
};
use crate::media::{
    parse_range_header, validate_storage_rel_path, ByteRange, EncryptObjectOutcome,
    ExpectedPlaintext, MediaStore, MediaStream,
};
use anyhow::anyhow;
use async_trait::async_trait;
use axum::body::{to_bytes, Body, Bytes};
use futures::StreamExt;
use sha2::{Digest, Sha256};
use std::io;
use std::sync::Arc;
use subtle::ConstantTimeEq;

/// Maximum plaintext range size decrypted eagerly (so authentication failures surface
/// as `get_object` errors). Larger ranges and full-file GETs stream chunk-by-chunk.
pub const EAGER_RANGE_LIMIT: u64 = 1024 * 1024;

/// Maximum legacy plaintext object accepted by the migration helper (matches upload cap).
pub const MAX_MIGRATION_PLAINTEXT_BYTES: u64 = 64 * 1024 * 1024;

/// Upper bound for a legacy stored object read during migration (v1 ciphertext overhead
/// plus header, with headroom for small legacy chunks).
const MAX_MIGRATION_STORED_BYTES: u64 = MAX_MIGRATION_PLAINTEXT_BYTES + 2 * 1024 * 1024;

/// Number of encrypted chunks fetched per Range GET while streaming.
const STREAM_BATCH_CHUNKS: u64 = 4;

#[derive(Clone)]
pub struct EncryptedMediaStore {
    inner: Arc<dyn MediaStore>,
    cipher: MediaCipher,
    chunk_size: u32,
    backend_name: &'static str,
}

impl EncryptedMediaStore {
    /// Encrypt with the production default 1 MiB chunks.
    pub fn new(inner: Arc<dyn MediaStore>, key: MediaEncryptionKey) -> Self {
        Self::with_chunk_size(inner, key, DEFAULT_CHUNK_SIZE)
            .expect("default media chunk size is valid")
    }

    /// Construct with an explicit chunk size (64 KiB..=2 MiB); primarily for tests.
    pub fn with_chunk_size(
        inner: Arc<dyn MediaStore>,
        key: MediaEncryptionKey,
        chunk_size: u32,
    ) -> anyhow::Result<Self> {
        if !(MIN_CHUNK_SIZE..=MAX_CHUNK_SIZE).contains(&chunk_size) {
            return Err(anyhow!(
                "media chunk size must be between {MIN_CHUNK_SIZE} and {MAX_CHUNK_SIZE} bytes"
            ));
        }
        let backend_name = match inner.backend_name() {
            "s3" => "s3+encrypted",
            "local" => "local+encrypted",
            _ => "encrypted",
        };
        Ok(Self {
            inner,
            cipher: MediaCipher::new(key),
            chunk_size,
            backend_name,
        })
    }

    async fn serve_encrypted(
        &self,
        rel_path: &str,
        layout: Layout,
        range_header: Option<&str>,
    ) -> AppResult<MediaStream> {
        let requested = match range_header {
            Some(raw) => parse_range_header(raw, layout.plaintext_len)?,
            None => None,
        };

        match requested {
            Some(range) => {
                let content_range = format!(
                    "bytes {}-{}/{}",
                    range.start, range.end, layout.plaintext_len
                );
                let content_length = range.len();
                let body = if content_length <= EAGER_RANGE_LIMIT {
                    let bytes = self.read_decrypted_range(rel_path, &layout, range).await?;
                    Body::from(bytes)
                } else {
                    self.build_stream(rel_path, layout, range).await?
                };
                Ok(MediaStream {
                    body,
                    is_partial: true,
                    content_length,
                    content_range: Some(content_range),
                    total_length: layout.plaintext_len,
                })
            }
            None => {
                let content_length = layout.plaintext_len;
                if content_length == 0 {
                    return Ok(MediaStream {
                        body: Body::empty(),
                        is_partial: false,
                        content_length: 0,
                        content_range: None,
                        total_length: 0,
                    });
                }
                let range = ByteRange {
                    start: 0,
                    end: content_length - 1,
                };
                let body = self.build_stream(rel_path, layout, range).await?;
                Ok(MediaStream {
                    body,
                    is_partial: false,
                    content_length,
                    content_range: None,
                    total_length: layout.plaintext_len,
                })
            }
        }
    }

    async fn read_decrypted_range(
        &self,
        rel_path: &str,
        layout: &Layout,
        range: ByteRange,
    ) -> AppResult<Vec<u8>> {
        let (first_chunk, last_chunk) = layout
            .chunk_range_for_plaintext(range.start, range.end)
            .ok_or_else(|| AppError::Internal(anyhow!("invalid plaintext media range")))?;
        let span = fetch_encrypted_span(
            self.inner.as_ref(),
            rel_path,
            layout,
            first_chunk,
            last_chunk,
        )
        .await?;
        let expected_len = usize::try_from(range.len())
            .map_err(|_| AppError::Internal(anyhow!("requested media range too large")))?;
        let mut out = Vec::with_capacity(expected_len);
        for chunk_index in first_chunk..=last_chunk {
            let plaintext = decrypt_chunk_from_span(
                &self.cipher,
                &layout.header,
                layout,
                rel_path,
                &span,
                first_chunk,
                chunk_index,
            )?;
            let part = slice_for_range(layout, chunk_index, &plaintext, range.start, range.end);
            out.extend_from_slice(&part);
        }
        if out.len() != expected_len {
            return Err(AppError::Internal(anyhow!(
                "decrypted media range length mismatch"
            )));
        }
        Ok(out)
    }

    async fn build_stream(
        &self,
        rel_path: &str,
        layout: Layout,
        range: ByteRange,
    ) -> AppResult<Body> {
        let (first_chunk, last_chunk) = layout
            .chunk_range_for_plaintext(range.start, range.end)
            .ok_or_else(|| AppError::Internal(anyhow!("invalid plaintext media range")))?;
        let state = StreamState {
            store: self.inner.clone(),
            cipher: self.cipher.clone(),
            header: layout.header,
            layout,
            rel_path: rel_path.to_string(),
            next_chunk: first_chunk,
            last_chunk,
            range_start: range.start,
            range_end: range.end,
            pending: Vec::new(),
            pending_first: 0,
            pending_last: 0,
            has_pending: false,
            failed: false,
        };

        let stream = futures::stream::unfold(state, |mut st| async move {
            loop {
                if st.failed || st.next_chunk > st.last_chunk {
                    return None;
                }
                let chunk_index = st.next_chunk;
                let needs_fetch = !st.has_pending
                    || chunk_index < st.pending_first
                    || chunk_index > st.pending_last;
                if needs_fetch {
                    let batch_last = st
                        .last_chunk
                        .min(chunk_index.saturating_add(STREAM_BATCH_CHUNKS - 1));
                    let store = st.store.clone();
                    let rel_path = st.rel_path.clone();
                    let layout = st.layout;
                    match fetch_encrypted_span(
                        store.as_ref(),
                        &rel_path,
                        &layout,
                        chunk_index,
                        batch_last,
                    )
                    .await
                    {
                        Ok(buf) => {
                            st.pending = buf;
                            st.pending_first = chunk_index;
                            st.pending_last = batch_last;
                            st.has_pending = true;
                        }
                        Err(e) => {
                            st.failed = true;
                            return Some((Err(io::Error::other(e.to_string())), st));
                        }
                    }
                }

                match decrypt_chunk_from_span(
                    &st.cipher,
                    &st.header,
                    &st.layout,
                    &st.rel_path,
                    &st.pending,
                    st.pending_first,
                    chunk_index,
                ) {
                    Ok(plaintext) => {
                        let part = slice_for_range(
                            &st.layout,
                            chunk_index,
                            &plaintext,
                            st.range_start,
                            st.range_end,
                        );
                        st.next_chunk += 1;
                        if chunk_index == st.pending_last {
                            st.pending.clear();
                            st.has_pending = false;
                        }
                        if part.is_empty() {
                            continue;
                        }
                        return Some((Ok(Bytes::from(part)), st));
                    }
                    Err(e) => {
                        st.failed = true;
                        return Some((Err(io::Error::other(e.to_string())), st));
                    }
                }
            }
        });

        Ok(Body::from_stream(stream))
    }

    fn encrypt_v2(&self, rel_path: &str, plaintext: &[u8]) -> AppResult<(u64, Vec<u8>)> {
        let encrypted = self
            .cipher
            .encrypt_object(rel_path, plaintext, self.chunk_size)
            .map_err(|e| {
                tracing::error!(%rel_path, error = %e, "media encryption failed during migration");
                AppError::Internal(anyhow!("media encryption failed"))
            })?;
        let ciphertext_bytes = u64::try_from(encrypted.len())
            .map_err(|_| AppError::Internal(anyhow!("encrypted media size overflow")))?;
        Ok((ciphertext_bytes, encrypted))
    }

    async fn store_migrated_v2(
        &self,
        rel_path: &str,
        plaintext: &[u8],
        outcome_kind: MigratedKind,
    ) -> AppResult<EncryptObjectOutcome> {
        let (ciphertext_bytes, ciphertext) = self.encrypt_v2(rel_path, plaintext)?;
        let plaintext_bytes = u64::try_from(plaintext.len())
            .map_err(|_| AppError::Internal(anyhow!("media plaintext size overflow")))?;
        self.inner
            .put_object(rel_path, "application/octet-stream", &ciphertext)
            .await?;
        match outcome_kind {
            MigratedKind::Plaintext => {
                tracing::info!(
                    %rel_path,
                    plaintext_bytes,
                    ciphertext_bytes,
                    "encrypted legacy plaintext media object as PSL2 v2"
                );
                Ok(EncryptObjectOutcome::Encrypted {
                    plaintext_bytes,
                    ciphertext_bytes,
                })
            }
            MigratedKind::LegacyV1 => {
                tracing::info!(
                    %rel_path,
                    plaintext_bytes,
                    ciphertext_bytes,
                    "upgraded legacy PSL1 media object to PSL2 v2"
                );
                Ok(EncryptObjectOutcome::Upgraded {
                    plaintext_bytes,
                    ciphertext_bytes,
                })
            }
        }
    }
}

enum MigratedKind {
    Plaintext,
    LegacyV1,
}

#[async_trait]
impl MediaStore for EncryptedMediaStore {
    fn backend_name(&self) -> &'static str {
        self.backend_name
    }

    fn encryption_at_rest_enabled(&self) -> bool {
        true
    }

    async fn put_object(&self, rel_path: &str, _content_type: &str, bytes: &[u8]) -> AppResult<()> {
        validate_storage_rel_path(rel_path)?;
        let encrypted = self
            .cipher
            .encrypt_object(rel_path, bytes, self.chunk_size)
            .map_err(|e| {
                tracing::error!(%rel_path, error = %e, "media encryption failed");
                AppError::Internal(anyhow!("media encryption failed"))
            })?;
        // Do not store original MIME/filename metadata in S3: uniform octet-stream only.
        self.inner
            .put_object(rel_path, "application/octet-stream", &encrypted)
            .await
    }

    /// Strict fail-closed read path: only authenticated `PSL2` v2 objects are served.
    /// Plaintext and legacy `PSL1` v1 objects are rejected until migrated.
    async fn get_object(
        &self,
        rel_path: &str,
        range_header: Option<&str>,
    ) -> AppResult<MediaStream> {
        validate_storage_rel_path(rel_path)?;
        let probe = probe_object(self.inner.as_ref(), rel_path).await?;

        if probe.total_len < HEADER_LEN as u64 || !is_encrypted_magic(&probe.prefix) {
            let legacy_v1_object = legacy_v1::is_legacy_magic(&probe.prefix);
            tracing::error!(
                %rel_path,
                total_len = probe.total_len,
                legacy_v1 = legacy_v1_object,
                "refusing to serve media object that is not a PSL2 v2 encrypted container"
            );
            return Err(AppError::Internal(anyhow!(
                "media object is not encrypted in the supported PSL2 v2 format"
            )));
        }

        let header = parse_header(&probe.prefix).map_err(|e| {
            tracing::error!(%rel_path, error = %e, "invalid encrypted media header");
            AppError::Internal(anyhow!("encrypted media header invalid"))
        })?;
        let layout =
            Layout::from_header_and_encrypted_size(header, probe.total_len).map_err(|e| {
                tracing::error!(
                    %rel_path,
                    total_len = probe.total_len,
                    error = %e,
                    "invalid encrypted media layout (truncated or extended object)"
                );
                AppError::Internal(anyhow!("encrypted media layout invalid"))
            })?;
        self.serve_encrypted(rel_path, layout, range_header).await
    }

    /// Migration-only entry point: encrypt legacy plaintext objects to `PSL2` v2, upgrade
    /// legacy `PSL1` v1 objects to `PSL2` v2, and skip objects already in `PSL2` v2.
    ///
    /// Plaintext recovered from storage is verified against `media_assets.byte_size` and
    /// `media_assets.sha256_hex` (`expected`) before writing; mismatches fail without PUT.
    async fn migrate_object(
        &self,
        rel_path: &str,
        expected: &ExpectedPlaintext,
    ) -> AppResult<EncryptObjectOutcome> {
        validate_storage_rel_path(rel_path)?;
        let probe = probe_object(self.inner.as_ref(), rel_path).await?;

        if probe.total_len >= 4 && is_encrypted_magic(&probe.prefix) {
            let layout = validate_header_prefix(&probe.prefix, probe.total_len)?;
            verify_expected_length(rel_path, &layout, expected)?;
            return Ok(EncryptObjectOutcome::AlreadyEncrypted);
        }

        if probe.total_len >= 4 && legacy_v1::is_legacy_magic(&probe.prefix) {
            let raw =
                read_object_bounded(self.inner.as_ref(), rel_path, MAX_MIGRATION_STORED_BYTES)
                    .await?;
            self.upgrade_legacy_v1_bytes(rel_path, &raw, expected).await
        } else {
            // Legacy plaintext object (including empty objects).
            let plaintext =
                read_object_bounded(self.inner.as_ref(), rel_path, MAX_MIGRATION_PLAINTEXT_BYTES)
                    .await?;
            // A writer external to the advisory-lock protocol could have replaced the
            // object between probe and read; classify the actually read bytes.
            if plaintext.len() >= 4 && is_encrypted_magic(&plaintext) {
                if plaintext.len() < HEADER_LEN {
                    return Err(AppError::Internal(anyhow!(
                        "encrypted media header truncated"
                    )));
                }
                let layout =
                    validate_header_prefix(&plaintext[..HEADER_LEN], plaintext.len() as u64)?;
                verify_expected_length(rel_path, &layout, expected)?;
                return Ok(EncryptObjectOutcome::AlreadyEncrypted);
            }
            if plaintext.len() >= 4 && legacy_v1::is_legacy_magic(&plaintext) {
                return self
                    .upgrade_legacy_v1_bytes(rel_path, &plaintext, expected)
                    .await;
            }
            verify_expected_plaintext(rel_path, &plaintext, expected)?;
            self.store_migrated_v2(rel_path, &plaintext, MigratedKind::Plaintext)
                .await
        }
    }
}

impl EncryptedMediaStore {
    async fn upgrade_legacy_v1_bytes(
        &self,
        rel_path: &str,
        raw: &[u8],
        expected: &ExpectedPlaintext,
    ) -> AppResult<EncryptObjectOutcome> {
        let plaintext = legacy_v1::decrypt_object(&self.cipher, rel_path, raw).map_err(|e| {
            tracing::error!(%rel_path, error = %e, "failed decrypting legacy PSL1 media object during migration");
            AppError::Internal(anyhow!(
                "failed to decrypt legacy PSL1 media object during migration"
            ))
        })?;
        verify_expected_plaintext(rel_path, &plaintext, expected)?;
        self.store_migrated_v2(rel_path, &plaintext, MigratedKind::LegacyV1)
            .await
    }
}

fn verify_expected_plaintext(
    rel_path: &str,
    plaintext: &[u8],
    expected: &ExpectedPlaintext,
) -> AppResult<()> {
    let actual_len = u64::try_from(plaintext.len())
        .map_err(|_| AppError::Internal(anyhow!("media plaintext size overflow")))?;
    if actual_len != expected.byte_size {
        tracing::warn!(
            %rel_path,
            expected = expected.byte_size,
            actual = actual_len,
            "media plaintext length does not match media_assets.byte_size; refusing to migrate"
        );
        return Err(AppError::Internal(anyhow!(
            "media plaintext length does not match media_assets.byte_size"
        )));
    }
    let actual_sha = hex::encode(Sha256::digest(plaintext));
    let expected_sha = expected
        .sha256_hex
        .trim()
        .trim_matches('"')
        .to_ascii_lowercase();
    let matches: bool = actual_sha.as_bytes().ct_eq(expected_sha.as_bytes()).into();
    if !matches {
        tracing::warn!(
            %rel_path,
            "media plaintext sha256 does not match media_assets.sha256_hex; refusing to migrate"
        );
        return Err(AppError::Internal(anyhow!(
            "media plaintext sha256 does not match media_assets.sha256_hex"
        )));
    }
    Ok(())
}

fn verify_expected_length(
    rel_path: &str,
    layout: &Layout,
    expected: &ExpectedPlaintext,
) -> AppResult<()> {
    if layout.plaintext_len != expected.byte_size {
        tracing::warn!(
            %rel_path,
            expected = expected.byte_size,
            actual = layout.plaintext_len,
            "encrypted media plaintext length does not match media_assets.byte_size"
        );
        return Err(AppError::Internal(anyhow!(
            "encrypted media plaintext length does not match media_assets.byte_size"
        )));
    }
    Ok(())
}

fn validate_header_prefix(prefix: &[u8], total_len: u64) -> AppResult<Layout> {
    if total_len < HEADER_LEN as u64 {
        return Err(AppError::Internal(anyhow!(
            "encrypted media header truncated"
        )));
    }
    let header = parse_header(prefix)
        .map_err(|e| AppError::Internal(anyhow!("invalid encrypted media header: {e}")))?;
    Layout::from_header_and_encrypted_size(header, total_len)
        .map_err(|e| AppError::Internal(anyhow!("invalid encrypted media layout: {e}")))
}

struct ObjectProbe {
    total_len: u64,
    prefix: Vec<u8>,
}

fn parse_content_range(value: &str) -> Option<(u64, u64, u64)> {
    let rest = value.trim().strip_prefix("bytes ")?;
    let (range_part, total_part) = rest.split_once('/')?;
    if total_part == "*" {
        return None;
    }
    let total = total_part.parse::<u64>().ok()?;
    let (start_s, end_s) = range_part.split_once('-')?;
    let start = start_s.parse::<u64>().ok()?;
    let end = end_s.parse::<u64>().ok()?;
    Some((start, end, total))
}

/// Fetch up to the first `HEADER_LEN` bytes plus the object's total size using a tiny Range GET.
async fn probe_object(store: &dyn MediaStore, rel_path: &str) -> AppResult<ObjectProbe> {
    let probe_range = format!("bytes=0-{}", HEADER_LEN - 1);
    let stream = match store.get_object(rel_path, Some(&probe_range)).await {
        Ok(stream) => stream,
        Err(AppError::RangeNotSatisfiable(_)) => {
            // Some S3 implementations answer 416 for a Range request on a zero-byte object.
            return Ok(ObjectProbe {
                total_len: 0,
                prefix: Vec::new(),
            });
        }
        Err(e) => return Err(e),
    };

    let total_len = if let Some(cr) = stream.content_range.as_deref() {
        parse_content_range(cr)
            .map(|(_, _, total)| total)
            .ok_or_else(|| {
                AppError::ServiceUnavailable("media store returned invalid Content-Range".into())
            })?
    } else if stream.is_partial {
        return Err(AppError::ServiceUnavailable(
            "media store range response missing Content-Range".into(),
        ));
    } else {
        // Backend ignored Range and returned the whole object with Content-Length.
        stream.content_length
    };

    let want = (HEADER_LEN as u64).min(total_len) as usize;
    let prefix = if stream.is_partial || total_len <= HEADER_LEN as u64 {
        // Bounded probe read: never buffer a full object for header inspection.
        let bytes = to_bytes(stream.body, HEADER_LEN + 1).await.map_err(|e| {
            AppError::ServiceUnavailable(format!("media store probe read failed: {e}"))
        })?;
        if bytes.len() < want {
            return Err(AppError::ServiceUnavailable(
                "media store probe returned a short body".into(),
            ));
        }
        bytes[..want].to_vec()
    } else {
        read_stream_prefix(stream.body, want).await?
    };

    Ok(ObjectProbe { total_len, prefix })
}

/// Read only the first `want` bytes from a body, dropping the rest of the response.
async fn read_stream_prefix(body: Body, want: usize) -> AppResult<Vec<u8>> {
    let mut out = Vec::with_capacity(want);
    let mut data = body.into_data_stream();
    while out.len() < want {
        match data.next().await {
            Some(Ok(chunk)) => {
                let take = (want - out.len()).min(chunk.len());
                out.extend_from_slice(&chunk[..take]);
            }
            Some(Err(e)) => {
                return Err(AppError::ServiceUnavailable(format!(
                    "media store probe read failed: {e}"
                )));
            }
            None => break,
        }
    }
    if out.len() < want {
        return Err(AppError::ServiceUnavailable(
            "media store probe returned a short body".into(),
        ));
    }
    Ok(out)
}

async fn read_object_bounded(
    store: &dyn MediaStore,
    rel_path: &str,
    max_bytes: u64,
) -> AppResult<Vec<u8>> {
    let stream = store.get_object(rel_path, None).await?;
    if stream.total_length > max_bytes {
        return Err(AppError::PayloadTooLarge(format!(
            "media object exceeds {max_bytes} byte migration limit"
        )));
    }
    read_body_bounded(stream.body, max_bytes).await
}

async fn read_body_bounded(body: Body, max_bytes: u64) -> AppResult<Vec<u8>> {
    let mut out = Vec::new();
    let mut data = body.into_data_stream();
    while let Some(chunk) = data.next().await {
        let chunk = chunk.map_err(|e| {
            AppError::ServiceUnavailable(format!("media store body read failed: {e}"))
        })?;
        let new_len = (out.len() as u64)
            .checked_add(chunk.len() as u64)
            .ok_or_else(|| AppError::PayloadTooLarge("media object too large".into()))?;
        if new_len > max_bytes {
            return Err(AppError::PayloadTooLarge(format!(
                "media object exceeds {max_bytes} byte limit"
            )));
        }
        out.extend_from_slice(&chunk);
    }
    Ok(out)
}

/// Fetch an exact validated encrypted byte range from the inner store.
async fn fetch_raw_range(
    store: &dyn MediaStore,
    rel_path: &str,
    start: u64,
    end: u64,
) -> AppResult<Vec<u8>> {
    if end < start {
        return Err(AppError::Internal(anyhow!(
            "invalid encrypted media byte range"
        )));
    }
    let expected = end - start + 1;
    let range = format!("bytes={start}-{end}");
    let stream = match store.get_object(rel_path, Some(&range)).await {
        Ok(stream) => stream,
        Err(AppError::RangeNotSatisfiable(_)) => {
            return Err(AppError::Internal(anyhow!(
                "encrypted media object changed size during read"
            )));
        }
        Err(e) => return Err(e),
    };
    if !stream.is_partial {
        return Err(AppError::ServiceUnavailable(
            "media store ignored validated encrypted byte range".into(),
        ));
    }
    let content_range = stream.content_range.as_deref().ok_or_else(|| {
        AppError::ServiceUnavailable("media store range response missing Content-Range".into())
    })?;
    let (resp_start, resp_end, _total) = parse_content_range(content_range).ok_or_else(|| {
        AppError::ServiceUnavailable("media store returned invalid Content-Range".into())
    })?;
    if resp_start != start || resp_end != end {
        return Err(AppError::ServiceUnavailable(format!(
            "media store returned byte range {resp_start}-{resp_end} for requested {start}-{end}"
        )));
    }

    let limit = usize::try_from(expected)
        .ok()
        .and_then(|v| v.checked_add(1))
        .ok_or_else(|| AppError::Internal(anyhow!("encrypted media range too large")))?;
    let bytes = to_bytes(stream.body, limit).await.map_err(|e| {
        AppError::ServiceUnavailable(format!("media store encrypted range read failed: {e}"))
    })?;
    if bytes.len() as u64 != expected {
        return Err(AppError::ServiceUnavailable(
            "media store encrypted range returned unexpected length".into(),
        ));
    }
    Ok(bytes.to_vec())
}

async fn fetch_encrypted_span(
    store: &dyn MediaStore,
    rel_path: &str,
    layout: &Layout,
    first_chunk: u64,
    last_chunk: u64,
) -> AppResult<Vec<u8>> {
    let first_off = layout.encrypted_chunk_offset(first_chunk).ok_or_else(|| {
        AppError::Internal(anyhow!("invalid encrypted chunk index {first_chunk}"))
    })?;
    let last_off = layout
        .encrypted_chunk_offset(last_chunk)
        .ok_or_else(|| AppError::Internal(anyhow!("invalid encrypted chunk index {last_chunk}")))?;
    let last_len = layout
        .encrypted_chunk_len(last_chunk)
        .ok_or_else(|| AppError::Internal(anyhow!("invalid encrypted chunk index {last_chunk}")))?;
    let end_off = last_off
        .checked_add(last_len)
        .and_then(|v| v.checked_sub(1))
        .ok_or_else(|| AppError::Internal(anyhow!("encrypted chunk offset overflow")))?;
    fetch_raw_range(store, rel_path, first_off, end_off).await
}

#[allow(clippy::too_many_arguments)]
fn decrypt_chunk_from_span(
    cipher: &MediaCipher,
    header: &EncryptedHeader,
    layout: &Layout,
    rel_path: &str,
    span: &[u8],
    span_first_chunk: u64,
    chunk_index: u64,
) -> AppResult<Vec<u8>> {
    let relative_index = chunk_index
        .checked_sub(span_first_chunk)
        .ok_or_else(|| AppError::Internal(anyhow!("encrypted chunk outside fetched span")))?;
    let full_chunk_enc = header.chunk_size as u64 + TAG_LEN as u64;
    let offset = relative_index
        .checked_mul(full_chunk_enc)
        .and_then(|v| usize::try_from(v).ok())
        .ok_or_else(|| AppError::Internal(anyhow!("encrypted chunk span offset overflow")))?;
    let enc_len = layout
        .encrypted_chunk_len(chunk_index)
        .and_then(|v| usize::try_from(v).ok())
        .ok_or_else(|| AppError::Internal(anyhow!("invalid encrypted chunk length")))?;
    let end = offset
        .checked_add(enc_len)
        .ok_or_else(|| AppError::Internal(anyhow!("encrypted chunk span end overflow")))?;
    let encrypted_chunk = span
        .get(offset..end)
        .ok_or_else(|| AppError::Internal(anyhow!("encrypted chunk span too short")))?;
    let expected_plain_len = layout
        .plaintext_chunk_len(chunk_index)
        .ok_or_else(|| AppError::Internal(anyhow!("invalid encrypted chunk index")))?;

    let plaintext = cipher
        .decrypt_chunk(header, rel_path, chunk_index, encrypted_chunk)
        .map_err(|e| {
            tracing::error!(
                %rel_path,
                chunk_index,
                error = %e,
                "media chunk authentication failed"
            );
            AppError::Internal(anyhow!("encrypted media chunk authentication failed"))
        })?;
    if plaintext.len() as u64 != expected_plain_len {
        tracing::error!(
            %rel_path,
            chunk_index,
            expected = expected_plain_len,
            actual = plaintext.len(),
            "media chunk plaintext length mismatch"
        );
        return Err(AppError::Internal(anyhow!(
            "encrypted media chunk length mismatch"
        )));
    }
    Ok(plaintext)
}

fn slice_for_range(
    layout: &Layout,
    chunk_index: u64,
    plaintext: &[u8],
    range_start: u64,
    range_end: u64,
) -> Vec<u8> {
    if plaintext.is_empty() {
        return Vec::new();
    }
    let chunk_size = layout.header.chunk_size as u64;
    let chunk_plain_start = chunk_index * chunk_size;
    let chunk_plain_end = chunk_plain_start + plaintext.len() as u64 - 1;
    let from = range_start.max(chunk_plain_start) - chunk_plain_start;
    let to = range_end.min(chunk_plain_end) - chunk_plain_start;
    plaintext[from as usize..=to as usize].to_vec()
}

struct StreamState {
    store: Arc<dyn MediaStore>,
    cipher: MediaCipher,
    header: EncryptedHeader,
    layout: Layout,
    rel_path: String,
    next_chunk: u64,
    last_chunk: u64,
    range_start: u64,
    range_end: u64,
    pending: Vec<u8>,
    pending_first: u64,
    pending_last: u64,
    has_pending: bool,
    failed: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::media::crypto::{legacy_v1, FORMAT_VERSION};
    use http_body_util::BodyExt;
    use std::collections::HashMap;
    use std::sync::Mutex;

    const TEST_CHUNK: u32 = MIN_CHUNK_SIZE;

    #[derive(Clone)]
    struct MockStore {
        objects: Arc<Mutex<HashMap<String, Vec<u8>>>>,
        range_requests: Arc<Mutex<Vec<String>>>,
        put_count: Arc<Mutex<usize>>,
        backend: &'static str,
    }

    impl MockStore {
        fn new(backend: &'static str) -> Self {
            Self {
                objects: Arc::new(Mutex::new(HashMap::new())),
                range_requests: Arc::new(Mutex::new(Vec::new())),
                put_count: Arc::new(Mutex::new(0)),
                backend,
            }
        }

        fn raw_put(&self, rel_path: &str, bytes: impl Into<Vec<u8>>) {
            self.objects
                .lock()
                .unwrap()
                .insert(rel_path.to_string(), bytes.into());
        }

        fn raw_get(&self, rel_path: &str) -> Option<Vec<u8>> {
            self.objects.lock().unwrap().get(rel_path).cloned()
        }

        fn clear_range_requests(&self) {
            self.range_requests.lock().unwrap().clear();
        }

        fn recorded_ranges(&self) -> Vec<String> {
            self.range_requests.lock().unwrap().clone()
        }

        fn put_count(&self) -> usize {
            *self.put_count.lock().unwrap()
        }
    }

    #[async_trait]
    impl MediaStore for MockStore {
        fn backend_name(&self) -> &'static str {
            self.backend
        }

        async fn put_object(
            &self,
            rel_path: &str,
            _content_type: &str,
            bytes: &[u8],
        ) -> AppResult<()> {
            validate_storage_rel_path(rel_path)?;
            *self.put_count.lock().unwrap() += 1;
            self.raw_put(rel_path, bytes.to_vec());
            Ok(())
        }

        async fn get_object(
            &self,
            rel_path: &str,
            range_header: Option<&str>,
        ) -> AppResult<MediaStream> {
            validate_storage_rel_path(rel_path)?;
            self.range_requests
                .lock()
                .unwrap()
                .push(range_header.unwrap_or("FULL").to_string());
            let data = self
                .raw_get(rel_path)
                .ok_or_else(|| AppError::NotFound("media object not found".into()))?;
            let total_len = data.len() as u64;
            let range_opt = match range_header {
                Some(raw) => parse_range_header(raw, total_len)?,
                None => None,
            };
            match range_opt {
                Some(range) => {
                    let slice = data[range.start as usize..=range.end as usize].to_vec();
                    Ok(MediaStream {
                        body: Body::from(slice),
                        is_partial: true,
                        content_length: range.len(),
                        content_range: Some(format!(
                            "bytes {}-{}/{}",
                            range.start, range.end, total_len
                        )),
                        total_length: total_len,
                    })
                }
                None => Ok(MediaStream {
                    body: Body::from(data),
                    is_partial: false,
                    content_length: total_len,
                    content_range: None,
                    total_length: total_len,
                }),
            }
        }
    }

    fn test_key() -> MediaEncryptionKey {
        MediaEncryptionKey::from_hex(&"11".repeat(32)).unwrap()
    }

    fn other_key() -> MediaEncryptionKey {
        MediaEncryptionKey::from_hex(&"22".repeat(32)).unwrap()
    }

    fn wrapped(inner: &MockStore, chunk_size: u32) -> EncryptedMediaStore {
        EncryptedMediaStore::with_chunk_size(Arc::new(inner.clone()), test_key(), chunk_size)
            .unwrap()
    }

    fn expected_for(plaintext: &[u8]) -> ExpectedPlaintext {
        ExpectedPlaintext {
            byte_size: plaintext.len() as u64,
            sha256_hex: hex::encode(Sha256::digest(plaintext)),
        }
    }

    async fn get_full(store: &EncryptedMediaStore, rel_path: &str) -> Vec<u8> {
        let stream = store.get_object(rel_path, None).await.unwrap();
        stream.body.collect().await.unwrap().to_bytes().to_vec()
    }

    #[tokio::test]
    async fn roundtrip_small_multichunk_and_empty_payloads_encrypted_at_rest() {
        let inner = MockStore::new("s3");
        let store = wrapped(&inner, TEST_CHUNK);
        assert_eq!(store.backend_name(), "s3+encrypted");
        assert!(store.encryption_at_rest_enabled());
        let c = TEST_CHUNK as usize;

        // Small payload
        let small = b"ID3\x04 small plaintext audio bytes".to_vec();
        store
            .put_object("audio/small.mp3", "audio/mpeg", &small)
            .await
            .unwrap();
        let raw = inner.raw_get("audio/small.mp3").unwrap();
        assert_eq!(&raw[..4], b"PSL2");
        assert_eq!(
            raw.len() as u64,
            Layout::encrypted_size_for(small.len() as u64, TEST_CHUNK).unwrap()
        );
        let header = parse_header(&raw).unwrap();
        assert_eq!(header.version, FORMAT_VERSION);
        assert_eq!(header.plaintext_len, small.len() as u64);
        assert_eq!(header.chunk_count, 1);
        assert!(!raw.windows(small.len()).any(|w| w == small.as_slice()));
        let stream = store.get_object("audio/small.mp3", None).await.unwrap();
        assert!(!stream.is_partial);
        assert_eq!(stream.content_length, small.len() as u64);
        assert_eq!(stream.total_length, small.len() as u64);
        assert!(stream.content_range.is_none());
        assert_eq!(
            stream.body.collect().await.unwrap().to_bytes().to_vec(),
            small
        );

        // Multi-chunk payload (3 chunks, last partial)
        let multi: Vec<u8> = (0..(c * 2 + 123)).map(|i| (i % 251) as u8).collect();
        store
            .put_object("audio/multi.mp3", "audio/mpeg", &multi)
            .await
            .unwrap();
        let raw = inner.raw_get("audio/multi.mp3").unwrap();
        let header = parse_header(&raw).unwrap();
        let layout = Layout::from_header_and_encrypted_size(header, raw.len() as u64).unwrap();
        assert_eq!(layout.plaintext_len, multi.len() as u64);
        assert_eq!(layout.chunk_count, 3);
        let stream = store.get_object("audio/multi.mp3", None).await.unwrap();
        assert_eq!(stream.content_length, multi.len() as u64);
        assert_eq!(stream.total_length, multi.len() as u64);
        assert_eq!(
            stream.body.collect().await.unwrap().to_bytes().to_vec(),
            multi
        );

        // Empty payload -> header-only object
        store
            .put_object("diagrams/empty.png", "image/png", &[])
            .await
            .unwrap();
        let raw = inner.raw_get("diagrams/empty.png").unwrap();
        assert_eq!(raw.len(), HEADER_LEN);
        let stream = store.get_object("diagrams/empty.png", None).await.unwrap();
        assert!(!stream.is_partial);
        assert_eq!(stream.content_length, 0);
        assert_eq!(stream.total_length, 0);
        assert!(stream.body.collect().await.unwrap().to_bytes().is_empty());
        let err = store
            .get_object("diagrams/empty.png", Some("bytes=0-0"))
            .await
            .err()
            .unwrap();
        assert!(matches!(err, AppError::RangeNotSatisfiable(0)));
    }

    #[tokio::test]
    async fn range_reads_are_byte_exact_across_chunk_boundaries() {
        let inner = MockStore::new("s3");
        let store = wrapped(&inner, TEST_CHUNK);
        let c = u64::from(TEST_CHUNK);
        let payload: Vec<u8> = (0..((c * 3 + 77) as usize))
            .map(|i| (i % 251) as u8)
            .collect();
        let total = payload.len() as u64;
        store
            .put_object("audio/ranges.mp3", "audio/mpeg", &payload)
            .await
            .unwrap();

        let cases: Vec<(String, u64, u64)> = vec![
            ("bytes=0-9".to_string(), 0, 9),
            (format!("bytes={c}-{c}"), c, c),
            (
                format!("bytes={}-{}", c - 24, 2 * c + 26),
                c - 24,
                2 * c + 26,
            ),
            (format!("bytes={}-{}", 2 * c, total - 1), 2 * c, total - 1),
            (format!("bytes={}-", 3 * c), 3 * c, total - 1),
            ("bytes=-50".to_string(), total - 50, total - 1),
            ("bytes=0-".to_string(), 0, total - 1),
            (format!("bytes={}-{}", c, 3 * c - 1), c, 3 * c - 1),
            // suffix larger than the object clamps to the full range
            (format!("bytes=-{}", total + 100), 0, total - 1),
            // end beyond the object clamps to the last byte
            (
                format!("bytes={}-{}", total - 10, total + 999),
                total - 10,
                total - 1,
            ),
        ];
        for (range_header, start, end) in cases {
            let stream = store
                .get_object("audio/ranges.mp3", Some(&range_header))
                .await
                .unwrap();
            assert!(stream.is_partial, "{range_header}");
            assert_eq!(stream.content_length, end - start + 1, "{range_header}");
            assert_eq!(stream.total_length, total, "{range_header}");
            assert_eq!(
                stream.content_range.as_deref(),
                Some(format!("bytes {start}-{end}/{total}").as_str()),
                "{range_header}"
            );
            let bytes = stream.body.collect().await.unwrap().to_bytes().to_vec();
            assert_eq!(
                bytes,
                payload[start as usize..=end as usize],
                "{range_header}"
            );
        }

        // Invalid/unsatisfiable ranges report the plaintext total length (416 Content-Range).
        for bad in [
            format!("bytes={total}-{total}"),
            format!("bytes={total}-"),
            format!("bytes={}-{}", total + 1, total + 10),
            "bytes=500-100".to_string(),
            "bytes=-0".to_string(),
            "bytes=abc".to_string(),
            "bytes=".to_string(),
        ] {
            match store.get_object("audio/ranges.mp3", Some(&bad)).await {
                Err(AppError::RangeNotSatisfiable(n)) => assert_eq!(n, total, "{bad}"),
                Ok(_) => panic!("expected RangeNotSatisfiable({total}) for {bad}, got success"),
                Err(e) => panic!("expected RangeNotSatisfiable({total}) for {bad}, got {e}"),
            }
        }

        // Non-`bytes=` range units are ignored and produce a full response (existing behavior)
        let stream = store
            .get_object("audio/ranges.mp3", Some("items=0-5"))
            .await
            .unwrap();
        assert!(!stream.is_partial);
        assert!(stream.content_range.is_none());
        assert_eq!(stream.content_length, total);
        assert_eq!(stream.total_length, total);
    }

    #[tokio::test]
    async fn range_fetch_targets_only_needed_encrypted_chunks() {
        let inner = MockStore::new("s3");
        let store = wrapped(&inner, TEST_CHUNK);
        let c = u64::from(TEST_CHUNK);
        let payload: Vec<u8> = (0..((c * 3 + 77) as usize))
            .map(|i| (i % 251) as u8)
            .collect();
        store
            .put_object("audio/chunks.mp3", "audio/mpeg", &payload)
            .await
            .unwrap();

        // Range wholly inside chunk 0: probe header + exactly the encrypted chunk 0 span.
        inner.clear_range_requests();
        let stream = store
            .get_object("audio/chunks.mp3", Some("bytes=10-20"))
            .await
            .unwrap();
        let _ = stream.body.collect().await.unwrap();
        let requests = inner.recorded_ranges();
        assert_eq!(
            requests,
            vec![
                format!("bytes=0-{}", HEADER_LEN - 1),
                format!(
                    "bytes={}-{}",
                    HEADER_LEN,
                    HEADER_LEN + c as usize + TAG_LEN - 1
                ),
            ]
        );

        // Range spanning chunks 1..=2: probe + exactly that contiguous encrypted span.
        inner.clear_range_requests();
        let stream = store
            .get_object(
                "audio/chunks.mp3",
                Some(&format!("bytes={}-{}", c + 100, 2 * c + 300)),
            )
            .await
            .unwrap();
        let _ = stream.body.collect().await.unwrap();
        let requests = inner.recorded_ranges();
        let chunk_enc = c + TAG_LEN as u64;
        let first = HEADER_LEN as u64 + chunk_enc;
        let last_end = HEADER_LEN as u64 + 3 * chunk_enc - 1;
        assert_eq!(
            requests,
            vec![
                format!("bytes=0-{}", HEADER_LEN - 1),
                format!("bytes={first}-{last_end}"),
            ]
        );
    }

    #[tokio::test]
    async fn streaming_range_larger_than_eager_limit_is_byte_exact() {
        let inner = MockStore::new("s3");
        let store = wrapped(&inner, TEST_CHUNK);
        let c = u64::from(TEST_CHUNK);
        let payload: Vec<u8> = (0..((c * 17 + 77) as usize))
            .map(|i| (i % 251) as u8)
            .collect();
        store
            .put_object("audio/large.mp3", "audio/mpeg", &payload)
            .await
            .unwrap();

        let start = 1000u64;
        let end = payload.len() as u64 - 17;
        assert!(end - start + 1 > EAGER_RANGE_LIMIT);
        let stream = store
            .get_object("audio/large.mp3", Some(&format!("bytes={start}-{end}")))
            .await
            .unwrap();
        assert!(stream.is_partial);
        assert_eq!(stream.content_length, end - start + 1);
        assert_eq!(stream.total_length, payload.len() as u64);
        assert_eq!(
            stream.content_range.as_deref(),
            Some(format!("bytes {start}-{end}/{}", payload.len()).as_str())
        );
        let bytes = stream.body.collect().await.unwrap().to_bytes().to_vec();
        assert_eq!(bytes, payload[start as usize..=end as usize]);
    }

    #[tokio::test]
    async fn tamper_detection_rejects_modified_ciphertext_and_wrong_object() {
        let inner = MockStore::new("s3");
        let store = wrapped(&inner, TEST_CHUNK);
        let c = TEST_CHUNK as usize;
        let payload: Vec<u8> = (0..(c * 2 + 452)).map(|i| (i % 251) as u8).collect();
        store
            .put_object("audio/a.mp3", "audio/mpeg", &payload)
            .await
            .unwrap();
        let valid_raw = inner.raw_get("audio/a.mp3").unwrap();
        assert_eq!(&valid_raw[..4], b"PSL2");

        // 1. Flip a ciphertext byte in chunk 0: eager range GET returns Err.
        let mut tampered = valid_raw.clone();
        tampered[HEADER_LEN + 3] ^= 0x01;
        inner.raw_put("audio/a.mp3", tampered.clone());
        assert!(matches!(
            store.get_object("audio/a.mp3", Some("bytes=0-10")).await,
            Err(AppError::Internal(_))
        ));
        // Full GET streams; authentication failure surfaces as a body error.
        let stream = store.get_object("audio/a.mp3", None).await.unwrap();
        assert!(stream.body.collect().await.is_err());

        // 2. Flip a tag byte in the final chunk: range covering it fails.
        let mut tampered_tag = valid_raw.clone();
        *tampered_tag.last_mut().unwrap() ^= 0x40;
        inner.raw_put("audio/a.mp3", tampered_tag);
        let total = payload.len() as u64;
        assert!(matches!(
            store
                .get_object(
                    "audio/a.mp3",
                    Some(&format!("bytes={}-{}", total - 100, total - 1))
                )
                .await,
            Err(AppError::Internal(_))
        ));

        // 3. Wrong object path (AAD mismatch): same ciphertext under a different key.
        inner.raw_put("audio/a.mp3", valid_raw.clone());
        inner.raw_put("audio/b.mp3", valid_raw.clone());
        assert!(matches!(
            store.get_object("audio/b.mp3", Some("bytes=0-10")).await,
            Err(AppError::Internal(_))
        ));
        let stream = store.get_object("audio/b.mp3", None).await.unwrap();
        assert!(stream.body.collect().await.is_err());

        // 4. Swapped chunks inside the same object (index/nonce/AAD mismatch).
        let chunk_enc = c + TAG_LEN;
        let mut swapped = valid_raw.clone();
        let chunk0 = swapped[HEADER_LEN..HEADER_LEN + chunk_enc].to_vec();
        let chunk1_src = HEADER_LEN + chunk_enc;
        swapped.copy_within(chunk1_src..chunk1_src + chunk_enc, HEADER_LEN);
        swapped[chunk1_src..chunk1_src + chunk_enc].copy_from_slice(&chunk0);
        inner.raw_put("audio/a.mp3", swapped);
        assert!(matches!(
            store.get_object("audio/a.mp3", Some("bytes=0-10")).await,
            Err(AppError::Internal(_))
        ));

        // 5. Duplicate chunk: copying chunk 0 over the final chunk fails authentication.
        let mut duplicated = valid_raw.clone();
        let last_chunk_start = duplicated.len() - (452 + TAG_LEN);
        duplicated[last_chunk_start..]
            .copy_from_slice(&valid_raw[HEADER_LEN..HEADER_LEN + 452 + TAG_LEN]);
        inner.raw_put("audio/a.mp3", duplicated);
        assert!(matches!(
            store
                .get_object(
                    "audio/a.mp3",
                    Some(&format!("bytes={}-{}", total - 100, total - 1))
                )
                .await,
            Err(AppError::Internal(_))
        ));

        // 6. Wrong key cannot decrypt.
        inner.raw_put("audio/a.mp3", valid_raw);
        let wrong_key_store =
            EncryptedMediaStore::with_chunk_size(Arc::new(inner.clone()), other_key(), TEST_CHUNK)
                .unwrap();
        assert!(matches!(
            wrong_key_store
                .get_object("audio/a.mp3", Some("bytes=0-10"))
                .await,
            Err(AppError::Internal(_))
        ));
    }

    #[tokio::test]
    async fn truncation_header_only_extra_bytes_and_forged_headers_are_rejected() {
        let inner = MockStore::new("s3");
        let store = wrapped(&inner, TEST_CHUNK);
        let c = TEST_CHUNK as usize;
        let chunk_enc = c + TAG_LEN;
        let payload: Vec<u8> = (0..(c * 2)).map(|i| (i % 251) as u8).collect();
        store
            .put_object("audio/trunc.mp3", "audio/mpeg", &payload)
            .await
            .unwrap();
        let raw = inner.raw_get("audio/trunc.mp3").unwrap();
        assert_eq!(
            raw.len(),
            HEADER_LEN + 2 * chunk_enc,
            "exact size header + plaintext + 16*chunks"
        );

        // Subtract one full chunk + tag (chunk-boundary truncation): rejected for full and range reads.
        inner.raw_put("audio/trunc.mp3", raw[..raw.len() - chunk_enc].to_vec());
        assert!(matches!(
            store
                .get_object("audio/trunc.mp3", Some("bytes=0-10"))
                .await,
            Err(AppError::Internal(_))
        ));
        assert!(store.get_object("audio/trunc.mp3", None).await.is_err());

        // Truncate to header only / truncate header itself.
        inner.raw_put("audio/trunc.mp3", raw[..HEADER_LEN].to_vec());
        assert!(matches!(
            store
                .get_object("audio/trunc.mp3", Some("bytes=0-10"))
                .await,
            Err(AppError::Internal(_))
        ));
        assert!(store.get_object("audio/trunc.mp3", None).await.is_err());
        inner.raw_put("audio/trunc.mp3", raw[..HEADER_LEN - 1].to_vec());
        assert!(matches!(
            store
                .get_object("audio/trunc.mp3", Some("bytes=0-10"))
                .await,
            Err(AppError::Internal(_))
        ));

        // Extra trailing bytes (including a full tag) are rejected by exact-size validation.
        for extra in [1usize, 16, chunk_enc] {
            let mut extended = raw.clone();
            extended.resize(extended.len() + extra, 0);
            inner.raw_put("audio/trunc.mp3", extended);
            assert!(matches!(
                store
                    .get_object("audio/trunc.mp3", Some("bytes=0-10"))
                    .await,
                Err(AppError::Internal(_))
            ));
            assert!(store.get_object("audio/trunc.mp3", None).await.is_err());
        }

        // Truncated final chunk (one byte short) is rejected.
        inner.raw_put("audio/trunc.mp3", raw[..raw.len() - 1].to_vec());
        assert!(matches!(
            store
                .get_object("audio/trunc.mp3", Some("bytes=0-10"))
                .await,
            Err(AppError::Internal(_))
        ));

        // Header rewrite attack: rewrite total_len/chunk_count to match a truncated payload.
        // Layout/size checks pass, but AAD binds the original length/count, so decryption fails.
        let mut forged = raw.clone();
        forged[9..17].copy_from_slice(&(c as u64).to_be_bytes());
        forged[17..25].copy_from_slice(&1u64.to_be_bytes());
        let forged = forged[..HEADER_LEN + chunk_enc].to_vec();
        inner.raw_put("audio/trunc.mp3", forged);
        assert!(matches!(
            store
                .get_object("audio/trunc.mp3", Some("bytes=0-10"))
                .await,
            Err(AppError::Internal(_))
        ));
        let stream = store.get_object("audio/trunc.mp3", None).await.unwrap();
        assert!(stream.body.collect().await.is_err());

        // Inconsistent header count (declares 2 chunks but total_len implies 3) is rejected.
        let mut inconsistent = raw.clone();
        inconsistent[9..17].copy_from_slice(&(2 * c as u64 + 1).to_be_bytes());
        inconsistent[17..25].copy_from_slice(&2u64.to_be_bytes());
        inner.raw_put("audio/trunc.mp3", inconsistent);
        assert!(matches!(
            store
                .get_object("audio/trunc.mp3", Some("bytes=0-10"))
                .await,
            Err(AppError::Internal(_))
        ));

        // Header claims a smaller object than stored (extra trailing chunk/bytes).
        let mut fewer = raw.clone();
        fewer[9..17].copy_from_slice(&(c as u64).to_be_bytes());
        fewer[17..25].copy_from_slice(&1u64.to_be_bytes());
        inner.raw_put("audio/trunc.mp3", fewer);
        assert!(matches!(
            store
                .get_object("audio/trunc.mp3", Some("bytes=0-10"))
                .await,
            Err(AppError::Internal(_))
        ));
    }

    #[tokio::test]
    async fn strict_reads_reject_legacy_plaintext_and_v1_objects() {
        let inner = MockStore::new("s3");
        let store = wrapped(&inner, TEST_CHUNK);

        // Legacy plaintext object (any non-PSL2 bytes) is never served raw.
        let legacy = b"\x89PNG\r\n\x1a\nlegacy diagram bytes".to_vec();
        inner.raw_put("diagrams/legacy.png", legacy.clone());
        assert!(matches!(
            store.get_object("diagrams/legacy.png", None).await,
            Err(AppError::Internal(_))
        ));
        assert!(matches!(
            store
                .get_object("diagrams/legacy.png", Some("bytes=2-5"))
                .await,
            Err(AppError::Internal(_))
        ));
        assert_eq!(inner.raw_get("diagrams/legacy.png").unwrap(), legacy);

        // Empty plaintext object is rejected (a valid empty v2 object is a 41-byte header).
        inner.raw_put("diagrams/empty_legacy.png", Vec::new());
        assert!(matches!(
            store.get_object("diagrams/empty_legacy.png", None).await,
            Err(AppError::Internal(_))
        ));

        // Legacy PSL1 v1 object is rejected by serving reads; migration-only helper can read it.
        let v1_plaintext = b"legacy v1 audio payload".to_vec();
        let v1_raw = legacy_v1::encrypt_object_for_test(
            &MediaCipher::new(test_key()),
            "audio/v1.mp3",
            &v1_plaintext,
            TEST_CHUNK,
        )
        .unwrap();
        assert_eq!(&v1_raw[..4], b"PSL1");
        inner.raw_put("audio/v1.mp3", v1_raw.clone());
        assert!(matches!(
            store.get_object("audio/v1.mp3", None).await,
            Err(AppError::Internal(_))
        ));
        assert!(matches!(
            store.get_object("audio/v1.mp3", Some("bytes=0-5")).await,
            Err(AppError::Internal(_))
        ));
        assert_eq!(inner.raw_get("audio/v1.mp3").unwrap(), v1_raw);

        // Unknown magic / malformed v2 header also fails closed.
        inner.raw_put("audio/unknown.mp3", b"PSL3\x00payload".to_vec());
        assert!(matches!(
            store.get_object("audio/unknown.mp3", None).await,
            Err(AppError::Internal(_))
        ));
        let mut bad_header = crate::media::crypto::build_header(TEST_CHUNK, 1, 1, [5u8; 16])
            .unwrap()
            .to_vec();
        bad_header[4] = FORMAT_VERSION + 1;
        inner.raw_put("audio/badver.mp3", bad_header);
        assert!(matches!(
            store.get_object("audio/badver.mp3", None).await,
            Err(AppError::Internal(_))
        ));
    }

    #[tokio::test]
    async fn malformed_encrypted_headers_fail_closed_instead_of_serving_plaintext() {
        let inner = MockStore::new("s3");
        let store = wrapped(&inner, TEST_CHUNK);

        // Magic present but header truncated (must reach HEADER_LEN before magic is accepted).
        let short_magic = b"PSL2\x02short".to_vec();
        assert!(short_magic.len() < HEADER_LEN);
        inner.raw_put("audio/trunc.mp3", short_magic);
        assert!(matches!(
            store.get_object("audio/trunc.mp3", None).await,
            Err(AppError::Internal(_))
        ));

        // Valid header with unsupported version.
        let mut bad_version = crate::media::crypto::build_header(TEST_CHUNK, 0, 0, [5u8; 16])
            .unwrap()
            .to_vec();
        bad_version[4] = FORMAT_VERSION + 1;
        inner.raw_put("audio/badver.mp3", bad_version);
        assert!(matches!(
            store.get_object("audio/badver.mp3", None).await,
            Err(AppError::Internal(_))
        ));

        // Valid header with illegal chunk sizes (below clamped min and above clamped max).
        for bad_size in [7u32, MIN_CHUNK_SIZE - 1, MAX_CHUNK_SIZE + 1] {
            let mut bad_chunk = crate::media::crypto::build_header(TEST_CHUNK, 0, 0, [6u8; 16])
                .unwrap()
                .to_vec();
            bad_chunk[5..9].copy_from_slice(&bad_size.to_be_bytes());
            inner.raw_put("audio/badchunk.mp3", bad_chunk);
            assert!(matches!(
                store.get_object("audio/badchunk.mp3", None).await,
                Err(AppError::Internal(_))
            ));
        }

        // Tampered header with chunk_count/length mismatch.
        let mut bad_layout = crate::media::crypto::build_header(TEST_CHUNK, 0, 0, [7u8; 16])
            .unwrap()
            .to_vec();
        bad_layout[9..17].copy_from_slice(&1u64.to_be_bytes());
        inner.raw_put("audio/badlayout.mp3", bad_layout);
        assert!(matches!(
            store.get_object("audio/badlayout.mp3", None).await,
            Err(AppError::Internal(_))
        ));

        // Header declares 1 plaintext byte but object has no chunk payload.
        let header_only_mismatch = crate::media::crypto::build_header(TEST_CHUNK, 1, 1, [7u8; 16])
            .unwrap()
            .to_vec();
        inner.raw_put("audio/badlayout2.mp3", header_only_mismatch);
        assert!(matches!(
            store.get_object("audio/badlayout2.mp3", None).await,
            Err(AppError::Internal(_))
        ));
    }

    #[tokio::test]
    async fn legacy_v1_objects_are_upgraded_to_v2_by_migration() {
        let inner = MockStore::new("s3");
        let store = wrapped(&inner, TEST_CHUNK);
        let c = TEST_CHUNK as usize;
        let plaintext: Vec<u8> = (0..(c * 2 + 333)).map(|i| (i % 251) as u8).collect();
        let expected = expected_for(&plaintext);
        let v1_raw = legacy_v1::encrypt_object_for_test(
            &MediaCipher::new(test_key()),
            "audio/v1.mp3",
            &plaintext,
            TEST_CHUNK,
        )
        .unwrap();
        assert_eq!(&v1_raw[..4], b"PSL1");
        inner.raw_put("audio/v1.mp3", v1_raw);

        // v1 is not served before migration (strict fail-closed).
        assert!(matches!(
            store.get_object("audio/v1.mp3", None).await,
            Err(AppError::Internal(_))
        ));

        let outcome = store
            .migrate_object("audio/v1.mp3", &expected)
            .await
            .unwrap();
        let expected_cipher =
            Layout::encrypted_size_for(plaintext.len() as u64, TEST_CHUNK).unwrap();
        assert_eq!(
            outcome,
            EncryptObjectOutcome::Upgraded {
                plaintext_bytes: plaintext.len() as u64,
                ciphertext_bytes: expected_cipher,
            }
        );
        assert_eq!(inner.put_count(), 1);
        let raw = inner.raw_get("audio/v1.mp3").unwrap();
        assert_eq!(&raw[..4], b"PSL2");
        assert_eq!(raw.len() as u64, expected_cipher);
        let header = parse_header(&raw).unwrap();
        assert_eq!(header.plaintext_len, plaintext.len() as u64);
        assert_eq!(header.chunk_count, 3);

        // Served as plaintext after upgrade, including ranges across chunk boundaries.
        assert_eq!(get_full(&store, "audio/v1.mp3").await, plaintext);
        let stream = store
            .get_object(
                "audio/v1.mp3",
                Some(&format!("bytes={}-{}", c - 10, c + 10)),
            )
            .await
            .unwrap();
        assert_eq!(stream.total_length, plaintext.len() as u64);
        assert_eq!(
            stream.body.collect().await.unwrap().to_bytes().to_vec(),
            plaintext[c - 10..=c + 10]
        );

        // Idempotent second run skips without another PUT.
        let outcome2 = store
            .migrate_object("audio/v1.mp3", &expected)
            .await
            .unwrap();
        assert_eq!(outcome2, EncryptObjectOutcome::AlreadyEncrypted);
        assert_eq!(inner.put_count(), 1);
        assert_eq!(inner.raw_get("audio/v1.mp3").unwrap(), raw);

        // Tampered v1 fails migration and is not overwritten.
        let mut broken = legacy_v1::encrypt_object_for_test(
            &MediaCipher::new(test_key()),
            "audio/broken.mp3",
            &plaintext,
            TEST_CHUNK,
        )
        .unwrap();
        *broken.last_mut().unwrap() ^= 0x01;
        inner.raw_put("audio/broken.mp3", broken.clone());
        assert!(matches!(
            store.migrate_object("audio/broken.mp3", &expected).await,
            Err(AppError::Internal(_))
        ));
        assert_eq!(inner.raw_get("audio/broken.mp3").unwrap(), broken);
        assert_eq!(inner.put_count(), 1);

        // Metadata mismatch on a valid v1 object is refused without PUT.
        let valid_v1 = legacy_v1::encrypt_object_for_test(
            &MediaCipher::new(test_key()),
            "audio/mismatch.mp3",
            &plaintext,
            TEST_CHUNK,
        )
        .unwrap();
        inner.raw_put("audio/mismatch.mp3", valid_v1.clone());
        let wrong_sha = ExpectedPlaintext {
            byte_size: plaintext.len() as u64,
            sha256_hex: "00".repeat(32),
        };
        assert!(matches!(
            store.migrate_object("audio/mismatch.mp3", &wrong_sha).await,
            Err(AppError::Internal(_))
        ));
        assert_eq!(inner.raw_get("audio/mismatch.mp3").unwrap(), valid_v1);
        assert_eq!(inner.put_count(), 1);
    }

    #[tokio::test]
    async fn migration_encrypts_plaintext_in_place_and_is_idempotent() {
        let inner = MockStore::new("s3");
        let store = wrapped(&inner, TEST_CHUNK);
        let c = TEST_CHUNK as usize;
        let plaintext: Vec<u8> = (0..(c * 2 + 452)).map(|i| (i % 251) as u8).collect();
        let expected = expected_for(&plaintext);
        inner.raw_put("audio/legacy.mp3", plaintext.clone());

        let outcome = store
            .migrate_object("audio/legacy.mp3", &expected)
            .await
            .unwrap();
        let expected_enc_len =
            Layout::encrypted_size_for(plaintext.len() as u64, TEST_CHUNK).unwrap();
        assert_eq!(
            outcome,
            EncryptObjectOutcome::Encrypted {
                plaintext_bytes: plaintext.len() as u64,
                ciphertext_bytes: expected_enc_len,
            }
        );
        assert_eq!(inner.put_count(), 1);
        let raw = inner.raw_get("audio/legacy.mp3").unwrap();
        assert_eq!(raw.len() as u64, expected_enc_len);
        assert_eq!(&raw[..4], b"PSL2");
        assert_eq!(get_full(&store, "audio/legacy.mp3").await, plaintext);

        // Idempotent second run skips without changing bytes or issuing a PUT.
        let outcome2 = store
            .migrate_object("audio/legacy.mp3", &expected)
            .await
            .unwrap();
        assert_eq!(outcome2, EncryptObjectOutcome::AlreadyEncrypted);
        assert_eq!(inner.raw_get("audio/legacy.mp3").unwrap(), raw);
        assert_eq!(inner.put_count(), 1);

        // Empty legacy object migrates to a header-only encrypted object.
        inner.raw_put("diagrams/empty.png", Vec::new());
        let empty_expected = expected_for(&[]);
        let outcome = store
            .migrate_object("diagrams/empty.png", &empty_expected)
            .await
            .unwrap();
        assert_eq!(
            outcome,
            EncryptObjectOutcome::Encrypted {
                plaintext_bytes: 0,
                ciphertext_bytes: HEADER_LEN as u64,
            }
        );
        assert_eq!(inner.put_count(), 2);
        assert_eq!(
            store
                .migrate_object("diagrams/empty.png", &empty_expected)
                .await
                .unwrap(),
            EncryptObjectOutcome::AlreadyEncrypted
        );
        assert_eq!(inner.put_count(), 2);
        assert!(get_full(&store, "diagrams/empty.png").await.is_empty());

        // Metadata mismatch (wrong length or sha) refuses to migrate and does not PUT.
        let protected = b"plaintext that must not be overwritten".to_vec();
        inner.raw_put("audio/mismatch.mp3", protected.clone());
        let wrong_len = ExpectedPlaintext {
            byte_size: protected.len() as u64 + 1,
            sha256_hex: hex::encode(Sha256::digest(&protected)),
        };
        assert!(matches!(
            store.migrate_object("audio/mismatch.mp3", &wrong_len).await,
            Err(AppError::Internal(_))
        ));
        let wrong_sha = ExpectedPlaintext {
            byte_size: protected.len() as u64,
            sha256_hex: "ab".repeat(32),
        };
        assert!(matches!(
            store.migrate_object("audio/mismatch.mp3", &wrong_sha).await,
            Err(AppError::Internal(_))
        ));
        assert_eq!(inner.raw_get("audio/mismatch.mp3").unwrap(), protected);
        assert_eq!(inner.put_count(), 2);

        // Missing object surfaces NotFound.
        assert!(matches!(
            store.migrate_object("audio/missing.mp3", &expected).await,
            Err(AppError::NotFound(_))
        ));

        // Already-v2 object with mismatched DB byte_size is reported as failed, not skipped.
        let payload = b"already v2 payload".to_vec();
        store
            .put_object("audio/already.mp3", "audio/mpeg", &payload)
            .await
            .unwrap();
        let stale = ExpectedPlaintext {
            byte_size: payload.len() as u64 + 1,
            sha256_hex: hex::encode(Sha256::digest(&payload)),
        };
        assert!(matches!(
            store.migrate_object("audio/already.mp3", &stale).await,
            Err(AppError::Internal(_))
        ));
    }
}
