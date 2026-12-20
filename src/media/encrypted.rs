//! Transparent chunked-AEAD media-at-rest wrapper around any [`MediaStore`].
//!
//! Reads probe only the object header/size (a tiny Range GET), detect legacy plaintext
//! objects by the absence of the `PSL1` magic and pass them through unchanged, and for
//! encrypted objects map plaintext byte ranges onto the minimal set of encrypted
//! chunks, decrypting/authenticating each chunk before exposing any plaintext.

use crate::error::{AppError, AppResult};
use crate::media::crypto::{
    is_encrypted_magic, parse_header, EncryptedHeader, Layout, MediaCipher, MediaEncryptionKey,
    DEFAULT_CHUNK_SIZE, HEADER_LEN, MAX_CHUNK_SIZE, MIN_CHUNK_SIZE, TAG_LEN,
};
use crate::media::{
    parse_range_header, validate_storage_rel_path, ByteRange, EncryptObjectOutcome, MediaStore,
    MediaStream,
};
use anyhow::anyhow;
use async_trait::async_trait;
use axum::body::{to_bytes, Body, Bytes};
use futures::StreamExt;
use std::io;
use std::sync::Arc;

/// Maximum plaintext range size decrypted eagerly (so authentication failures surface
/// as `get_object` errors). Larger ranges and full-file GETs stream chunk-by-chunk.
pub const EAGER_RANGE_LIMIT: u64 = 1024 * 1024;

/// Maximum legacy plaintext object accepted by the migration helper (matches upload cap).
pub const MAX_MIGRATION_PLAINTEXT_BYTES: u64 = 64 * 1024 * 1024;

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

    /// Construct with an explicit chunk size (1 KiB..=16 MiB); primarily for tests.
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

    async fn get_object(
        &self,
        rel_path: &str,
        range_header: Option<&str>,
    ) -> AppResult<MediaStream> {
        validate_storage_rel_path(rel_path)?;
        let probe = probe_object(self.inner.as_ref(), rel_path).await?;

        if probe.total_len >= 4 && is_encrypted_magic(&probe.prefix) {
            if probe.total_len < HEADER_LEN as u64 {
                tracing::error!(
                    %rel_path,
                    total_len = probe.total_len,
                    "truncated encrypted media header"
                );
                return Err(AppError::Internal(anyhow!(
                    "encrypted media header truncated"
                )));
            }
            let header = parse_header(&probe.prefix).map_err(|e| {
                tracing::error!(%rel_path, error = %e, "invalid encrypted media header");
                AppError::Internal(anyhow!("encrypted media header invalid"))
            })?;
            let layout = Layout::from_encrypted_size(probe.total_len, header).map_err(|e| {
                tracing::error!(
                    %rel_path,
                    total_len = probe.total_len,
                    error = %e,
                    "invalid encrypted media layout"
                );
                AppError::Internal(anyhow!("encrypted media layout invalid"))
            })?;
            return self.serve_encrypted(rel_path, layout, range_header).await;
        }

        // Legacy plaintext object (existing S3 media or local dev files) or empty object:
        // serve unchanged during/after migration.
        tracing::warn!(
            %rel_path,
            size = probe.total_len,
            "serving legacy plaintext media object; run media encryption migration"
        );
        metrics::counter!("media_legacy_plaintext_served_total").increment(1);
        let stream = self.inner.get_object(rel_path, range_header).await?;
        // Guard against a concurrent migration replacing the plaintext object between the
        // probe and this fetch: an encrypted replacement always has a different total size.
        let reported_total = stream
            .content_range
            .as_deref()
            .and_then(parse_content_range)
            .map(|(_, _, total)| total)
            .or_else(|| (!stream.is_partial).then_some(stream.content_length));
        match reported_total {
            Some(total) if total == probe.total_len => Ok(stream),
            Some(total) => {
                tracing::warn!(
                    %rel_path,
                    probed = probe.total_len,
                    fetched = total,
                    "media object changed between probe and legacy fetch; refusing ciphertext"
                );
                Err(AppError::ServiceUnavailable(
                    "media object changed during read; please retry".into(),
                ))
            }
            None => Err(AppError::ServiceUnavailable(
                "media store range response missing Content-Range".into(),
            )),
        }
    }

    async fn encrypt_plaintext_object(&self, rel_path: &str) -> AppResult<EncryptObjectOutcome> {
        validate_storage_rel_path(rel_path)?;
        let probe = probe_object(self.inner.as_ref(), rel_path).await?;
        if probe.total_len >= 4 && is_encrypted_magic(&probe.prefix) {
            validate_header_prefix(&probe.prefix, probe.total_len)?;
            return Ok(EncryptObjectOutcome::AlreadyEncrypted);
        }

        let stream = self.inner.get_object(rel_path, None).await?;
        let plaintext = read_body_bounded(stream.body, MAX_MIGRATION_PLAINTEXT_BYTES).await?;
        if is_encrypted_magic(&plaintext) {
            // Raced with another migration/upload: re-validate and skip.
            if plaintext.len() < HEADER_LEN {
                return Err(AppError::Internal(anyhow!(
                    "encrypted media header truncated"
                )));
            }
            validate_header_prefix(&plaintext[..HEADER_LEN], plaintext.len() as u64)?;
            return Ok(EncryptObjectOutcome::AlreadyEncrypted);
        }
        if plaintext.len() as u64 > MAX_MIGRATION_PLAINTEXT_BYTES {
            return Err(AppError::PayloadTooLarge(format!(
                "legacy media object exceeds {MAX_MIGRATION_PLAINTEXT_BYTES} byte migration limit"
            )));
        }

        let encrypted = self
            .cipher
            .encrypt_object(rel_path, &plaintext, self.chunk_size)
            .map_err(|e| {
                tracing::error!(%rel_path, error = %e, "media encryption failed during migration");
                AppError::Internal(anyhow!("media encryption failed"))
            })?;
        let plaintext_bytes = plaintext.len() as u64;
        let ciphertext_bytes = encrypted.len() as u64;
        // Atomic-ish in-place replace via PUT; no plaintext temp files are written.
        self.inner
            .put_object(rel_path, "application/octet-stream", &encrypted)
            .await?;
        tracing::info!(
            %rel_path,
            plaintext_bytes,
            ciphertext_bytes,
            "encrypted legacy media object in place"
        );
        Ok(EncryptObjectOutcome::Encrypted {
            plaintext_bytes,
            ciphertext_bytes,
        })
    }
}

fn validate_header_prefix(prefix: &[u8], total_len: u64) -> AppResult<Layout> {
    if total_len < HEADER_LEN as u64 {
        return Err(AppError::Internal(anyhow!(
            "encrypted media header truncated"
        )));
    }
    let header = parse_header(prefix)
        .map_err(|e| AppError::Internal(anyhow!("invalid encrypted media header: {e}")))?;
    Layout::from_encrypted_size(total_len, header)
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
    use crate::media::crypto::FORMAT_VERSION;
    use http_body_util::BodyExt;
    use std::collections::HashMap;
    use std::sync::Mutex;

    #[derive(Clone)]
    struct MockStore {
        objects: Arc<Mutex<HashMap<String, Vec<u8>>>>,
        range_requests: Arc<Mutex<Vec<String>>>,
        backend: &'static str,
    }

    impl MockStore {
        fn new(backend: &'static str) -> Self {
            Self {
                objects: Arc::new(Mutex::new(HashMap::new())),
                range_requests: Arc::new(Mutex::new(Vec::new())),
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
                    })
                }
                None => Ok(MediaStream {
                    body: Body::from(data),
                    is_partial: false,
                    content_length: total_len,
                    content_range: None,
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

    async fn get_full(store: &EncryptedMediaStore, rel_path: &str) -> Vec<u8> {
        let stream = store.get_object(rel_path, None).await.unwrap();
        stream.body.collect().await.unwrap().to_bytes().to_vec()
    }

    #[tokio::test]
    async fn roundtrip_small_multichunk_and_empty_payloads_encrypted_at_rest() {
        let inner = MockStore::new("s3");
        let store = wrapped(&inner, 1024);
        assert_eq!(store.backend_name(), "s3+encrypted");
        assert!(store.encryption_at_rest_enabled());

        // Small payload
        let small = b"ID3\x04 small plaintext audio bytes".to_vec();
        store
            .put_object("audio/small.mp3", "audio/mpeg", &small)
            .await
            .unwrap();
        let raw = inner.raw_get("audio/small.mp3").unwrap();
        assert_eq!(&raw[..4], b"PSL1");
        assert_eq!(
            raw.len() as u64,
            Layout::encrypted_size_for(small.len() as u64, 1024).unwrap()
        );
        assert!(!raw.windows(small.len()).any(|w| w == small.as_slice()));
        let stream = store.get_object("audio/small.mp3", None).await.unwrap();
        assert!(!stream.is_partial);
        assert_eq!(stream.content_length, small.len() as u64);
        assert!(stream.content_range.is_none());
        assert_eq!(
            stream.body.collect().await.unwrap().to_bytes().to_vec(),
            small
        );

        // Multi-chunk payload (3 chunks, last partial)
        let multi: Vec<u8> = (0..(1024 * 2 + 123)).map(|i| (i % 251) as u8).collect();
        store
            .put_object("audio/multi.mp3", "audio/mpeg", &multi)
            .await
            .unwrap();
        let raw = inner.raw_get("audio/multi.mp3").unwrap();
        let header = parse_header(&raw).unwrap();
        let layout = Layout::from_encrypted_size(raw.len() as u64, header).unwrap();
        assert_eq!(layout.plaintext_len, multi.len() as u64);
        assert_eq!(layout.chunk_count, 3);
        let stream = store.get_object("audio/multi.mp3", None).await.unwrap();
        assert_eq!(stream.content_length, multi.len() as u64);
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
        let store = wrapped(&inner, 1024);
        let payload: Vec<u8> = (0..(1024 * 3 + 77)).map(|i| (i % 251) as u8).collect();
        let total = payload.len() as u64;
        store
            .put_object("audio/ranges.mp3", "audio/mpeg", &payload)
            .await
            .unwrap();

        let cases: [(&str, u64, u64); 8] = [
            ("bytes=0-9", 0, 9),
            ("bytes=1024-1024", 1024, 1024),
            ("bytes=1000-2050", 1000, 2050),
            ("bytes=2048-3148", 2048, 3148),
            ("bytes=3000-", 3000, total - 1),
            ("bytes=-50", total - 50, total - 1),
            ("bytes=0-", 0, total - 1),
            ("bytes=1024-3071", 1024, 3071),
        ];
        for (range_header, start, end) in cases {
            let stream = store
                .get_object("audio/ranges.mp3", Some(range_header))
                .await
                .unwrap();
            assert!(stream.is_partial, "{range_header}");
            assert_eq!(stream.content_length, end - start + 1, "{range_header}");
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

        // Invalid/unsatisfiable ranges report the plaintext total length
        for bad in [
            "bytes=3149-3200",
            "bytes=500-100",
            "bytes=-0",
            "bytes=abc",
            "bytes=",
        ] {
            match store.get_object("audio/ranges.mp3", Some(bad)).await {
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
    }

    #[tokio::test]
    async fn range_fetch_targets_only_needed_encrypted_chunks() {
        let inner = MockStore::new("s3");
        let store = wrapped(&inner, 1024);
        let payload: Vec<u8> = (0..(1024 * 3 + 77)).map(|i| (i % 251) as u8).collect();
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
                format!("bytes={}-{}", HEADER_LEN, HEADER_LEN + 1024 + TAG_LEN - 1),
            ]
        );

        // Range spanning chunks 1..=2: probe + exactly that contiguous encrypted span.
        inner.clear_range_requests();
        let stream = store
            .get_object("audio/chunks.mp3", Some("bytes=1100-3000"))
            .await
            .unwrap();
        let _ = stream.body.collect().await.unwrap();
        let requests = inner.recorded_ranges();
        let chunk_enc = 1024 + TAG_LEN;
        let first = HEADER_LEN + chunk_enc;
        let last_end = HEADER_LEN + 3 * chunk_enc - 1;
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
        let store = wrapped(&inner, 4096);
        let payload: Vec<u8> = (0..(1024 * 1100)).map(|i| (i % 251) as u8).collect();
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
        let store = wrapped(&inner, 1024);
        let payload: Vec<u8> = (0..2500).map(|i| (i % 251) as u8).collect();
        store
            .put_object("audio/a.mp3", "audio/mpeg", &payload)
            .await
            .unwrap();
        let valid_raw = inner.raw_get("audio/a.mp3").unwrap();
        assert_eq!(&valid_raw[..4], b"PSL1");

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
        assert!(matches!(
            store
                .get_object("audio/a.mp3", Some("bytes=2400-2500"))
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
        let chunk_enc = 1024 + TAG_LEN;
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

        // 5. Wrong key cannot decrypt.
        inner.raw_put("audio/a.mp3", valid_raw);
        let wrong_key_store =
            EncryptedMediaStore::with_chunk_size(Arc::new(inner.clone()), other_key(), 1024)
                .unwrap();
        assert!(matches!(
            wrong_key_store
                .get_object("audio/a.mp3", Some("bytes=0-10"))
                .await,
            Err(AppError::Internal(_))
        ));
    }

    #[tokio::test]
    async fn malformed_encrypted_headers_fail_closed_instead_of_serving_plaintext() {
        let inner = MockStore::new("s3");
        let store = wrapped(&inner, 1024);

        // Magic present but header truncated.
        inner.raw_put("audio/trunc.mp3", b"PSL1\x01short".to_vec());
        assert!(matches!(
            store.get_object("audio/trunc.mp3", None).await,
            Err(AppError::Internal(_))
        ));

        // Valid header with unsupported version.
        let mut bad_version = crate::media::crypto::build_header(1024, [5u8; 16])
            .unwrap()
            .to_vec();
        bad_version.push(0); // one byte body (malformed too)
        bad_version[4] = FORMAT_VERSION + 1;
        inner.raw_put("audio/badver.mp3", bad_version);
        assert!(matches!(
            store.get_object("audio/badver.mp3", None).await,
            Err(AppError::Internal(_))
        ));

        // Valid header with illegal chunk size.
        let mut bad_chunk = crate::media::crypto::build_header(1024, [6u8; 16])
            .unwrap()
            .to_vec();
        bad_chunk[5..9].copy_from_slice(&7u32.to_be_bytes());
        inner.raw_put("audio/badchunk.mp3", bad_chunk);
        assert!(matches!(
            store.get_object("audio/badchunk.mp3", None).await,
            Err(AppError::Internal(_))
        ));

        // Truncated final chunk layout (payload remainder <= tag length).
        let mut bad_layout = crate::media::crypto::build_header(1024, [7u8; 16])
            .unwrap()
            .to_vec();
        bad_layout.extend_from_slice(&[0u8; 8]); // payload 8 bytes, impossible
        inner.raw_put("audio/badlayout.mp3", bad_layout);
        assert!(matches!(
            store.get_object("audio/badlayout.mp3", None).await,
            Err(AppError::Internal(_))
        ));
    }

    #[tokio::test]
    async fn legacy_plaintext_objects_are_served_unchanged() {
        let inner = MockStore::new("s3");
        let store = wrapped(&inner, 1024);
        let legacy = b"\x89PNG\r\n\x1a\nlegacy diagram bytes".to_vec();
        inner.raw_put("diagrams/legacy.png", legacy.clone());

        let stream = store.get_object("diagrams/legacy.png", None).await.unwrap();
        assert!(!stream.is_partial);
        assert_eq!(stream.content_length, legacy.len() as u64);
        assert!(stream.content_range.is_none());
        assert_eq!(
            stream.body.collect().await.unwrap().to_bytes().to_vec(),
            legacy
        );

        let stream = store
            .get_object("diagrams/legacy.png", Some("bytes=2-5"))
            .await
            .unwrap();
        assert!(stream.is_partial);
        assert_eq!(stream.content_length, 4);
        assert_eq!(
            stream.content_range.as_deref(),
            Some(format!("bytes 2-5/{}", legacy.len()).as_str())
        );
        assert_eq!(
            stream.body.collect().await.unwrap().to_bytes().to_vec(),
            b"NG\r\n"
        );
        // Read path never mutates legacy objects.
        assert_eq!(inner.raw_get("diagrams/legacy.png").unwrap(), legacy);

        // Empty legacy object
        inner.raw_put("diagrams/empty_legacy.png", Vec::new());
        let stream = store
            .get_object("diagrams/empty_legacy.png", None)
            .await
            .unwrap();
        assert!(!stream.is_partial);
        assert_eq!(stream.content_length, 0);
        assert!(stream.body.collect().await.unwrap().to_bytes().is_empty());
        assert!(matches!(
            store
                .get_object("diagrams/empty_legacy.png", Some("bytes=0-1"))
                .await,
            Err(AppError::RangeNotSatisfiable(0))
        ));
    }

    #[tokio::test]
    async fn migration_encrypts_plaintext_in_place_and_is_idempotent() {
        let inner = MockStore::new("s3");
        let store = wrapped(&inner, 1024);
        let plaintext: Vec<u8> = (0..3000).map(|i| (i % 251) as u8).collect();
        inner.raw_put("audio/legacy.mp3", plaintext.clone());

        let outcome = store
            .encrypt_plaintext_object("audio/legacy.mp3")
            .await
            .unwrap();
        let expected_enc_len = Layout::encrypted_size_for(plaintext.len() as u64, 1024).unwrap();
        assert_eq!(
            outcome,
            EncryptObjectOutcome::Encrypted {
                plaintext_bytes: plaintext.len() as u64,
                ciphertext_bytes: expected_enc_len,
            }
        );
        let raw = inner.raw_get("audio/legacy.mp3").unwrap();
        assert_eq!(raw.len() as u64, expected_enc_len);
        assert_eq!(&raw[..4], b"PSL1");
        assert_eq!(get_full(&store, "audio/legacy.mp3").await, plaintext);

        // Idempotent second run skips without changing bytes.
        let outcome2 = store
            .encrypt_plaintext_object("audio/legacy.mp3")
            .await
            .unwrap();
        assert_eq!(outcome2, EncryptObjectOutcome::AlreadyEncrypted);
        assert_eq!(inner.raw_get("audio/legacy.mp3").unwrap(), raw);

        // Empty legacy object migrates to a header-only encrypted object.
        inner.raw_put("diagrams/empty.png", Vec::new());
        let outcome = store
            .encrypt_plaintext_object("diagrams/empty.png")
            .await
            .unwrap();
        assert_eq!(
            outcome,
            EncryptObjectOutcome::Encrypted {
                plaintext_bytes: 0,
                ciphertext_bytes: HEADER_LEN as u64,
            }
        );
        assert_eq!(
            store
                .encrypt_plaintext_object("diagrams/empty.png")
                .await
                .unwrap(),
            EncryptObjectOutcome::AlreadyEncrypted
        );

        // Missing object surfaces NotFound.
        assert!(matches!(
            store.encrypt_plaintext_object("audio/missing.mp3").await,
            Err(AppError::NotFound(_))
        ));
    }
}
