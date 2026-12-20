pub mod crypto;
pub mod encrypted;
pub mod s3;

use crate::error::{AppError, AppResult};
use async_trait::async_trait;
use axum::body::Body;
use regex::Regex;
use std::io::SeekFrom;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use tokio::io::{AsyncReadExt, AsyncSeekExt};
use tokio_util::io::ReaderStream;

pub use crypto::{
    MediaEncryptionKey, DEFAULT_CHUNK_SIZE, FORMAT_VERSION, HEADER_LEN, MAGIC, MAX_CHUNK_SIZE,
    MIN_CHUNK_SIZE,
};
pub use encrypted::EncryptedMediaStore;
pub use s3::{S3Config, S3MediaStore};

static FILENAME_RE: OnceLock<Regex> = OnceLock::new();

pub fn validate_media_filename(kind: &str, filename: &str) -> AppResult<&'static str> {
    if filename.contains('\0')
        || filename.contains('/')
        || filename.contains('\\')
        || filename.contains("..")
    {
        return Err(AppError::BadRequest("invalid media filename".into()));
    }

    let re = FILENAME_RE.get_or_init(|| {
        Regex::new(r"^[A-Za-z0-9][A-Za-z0-9._-]{0,160}\.(mp3|png|jpg|jpeg|webp)$")
            .expect("valid media filename regex")
    });

    if !re.is_match(filename) {
        return Err(AppError::BadRequest("invalid media filename format".into()));
    }

    let lower = filename.to_ascii_lowercase();
    let ext = lower
        .rsplit('.')
        .next()
        .ok_or_else(|| AppError::BadRequest("missing file extension".into()))?;

    match (kind, ext) {
        ("audio", "mp3") => Ok("audio/mpeg"),
        ("diagrams", "png") => Ok("image/png"),
        ("diagrams", "jpg") | ("diagrams", "jpeg") => Ok("image/jpeg"),
        ("diagrams", "webp") => Ok("image/webp"),
        _ => Err(AppError::BadRequest(
            "media extension does not match media kind".into(),
        )),
    }
}

/// Strictly validate an S3 object key / relative storage path, rejecting traversal,
/// null bytes, leading slashes, backslashes, or unexpected prefixes.
pub fn validate_storage_rel_path(rel_path: &str) -> AppResult<()> {
    if rel_path.is_empty()
        || rel_path.contains('\0')
        || rel_path.contains('\\')
        || rel_path.starts_with('/')
        || rel_path.contains("..")
    {
        return Err(AppError::BadRequest("invalid media storage key".into()));
    }
    let Some((prefix, filename)) = rel_path.split_once('/') else {
        return Err(AppError::BadRequest("invalid media storage key".into()));
    };
    if filename.contains('/') {
        return Err(AppError::BadRequest("nested media keys not allowed".into()));
    }
    validate_media_filename(prefix, filename)?;
    Ok(())
}

/// Strictly resolve a relative path under `media_root`, rejecting traversal or symlink escape.
pub fn resolve_safe_media_path(media_root: &Path, rel_path: &str) -> AppResult<PathBuf> {
    if rel_path.contains('\0') || rel_path.contains("..") || rel_path.starts_with('/') {
        return Err(AppError::BadRequest("invalid media path".into()));
    }

    let canonical_root = std::fs::canonicalize(media_root)
        .map_err(|_| AppError::NotFound("media root unavailable".into()))?;
    let candidate = canonical_root.join(rel_path);
    let canonical_file = std::fs::canonicalize(&candidate)
        .map_err(|_| AppError::NotFound("media file not found".into()))?;

    if !canonical_file.starts_with(&canonical_root) {
        return Err(AppError::Forbidden("media path escapes root".into()));
    }

    Ok(canonical_file)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ByteRange {
    pub start: u64,
    pub end: u64, // inclusive
}

impl ByteRange {
    pub fn len(self) -> u64 {
        self.end - self.start + 1
    }

    pub fn is_empty(self) -> bool {
        self.len() == 0
    }
}

/// Parse a single HTTP `Range: bytes=...` header value against `total_len`.
pub fn parse_range_header(header_value: &str, total_len: u64) -> AppResult<Option<ByteRange>> {
    if total_len == 0 {
        return Err(AppError::RangeNotSatisfiable(0));
    }
    let Some(spec) = header_value.trim().strip_prefix("bytes=") else {
        return Ok(None);
    };
    let first = spec.split(',').next().unwrap_or("").trim();
    let Some((start_s, end_s)) = first.split_once('-') else {
        return Err(AppError::RangeNotSatisfiable(total_len));
    };

    let (start, end) = match (start_s.trim(), end_s.trim()) {
        ("", "") => return Err(AppError::RangeNotSatisfiable(total_len)),
        ("", suffix_s) => {
            let suffix = suffix_s
                .parse::<u64>()
                .map_err(|_| AppError::RangeNotSatisfiable(total_len))?;
            if suffix == 0 {
                return Err(AppError::RangeNotSatisfiable(total_len));
            }
            let start = total_len.saturating_sub(suffix);
            (start, total_len - 1)
        }
        (s, "") => {
            let start = s
                .parse::<u64>()
                .map_err(|_| AppError::RangeNotSatisfiable(total_len))?;
            if start >= total_len {
                return Err(AppError::RangeNotSatisfiable(total_len));
            }
            (start, total_len - 1)
        }
        (s, e) => {
            let start = s
                .parse::<u64>()
                .map_err(|_| AppError::RangeNotSatisfiable(total_len))?;
            let end = e
                .parse::<u64>()
                .map_err(|_| AppError::RangeNotSatisfiable(total_len))?;
            if start >= total_len || start > end {
                return Err(AppError::RangeNotSatisfiable(total_len));
            }
            (start, end.min(total_len - 1))
        }
    };

    Ok(Some(ByteRange { start, end }))
}

pub struct MediaStream {
    pub body: Body,
    pub is_partial: bool,
    pub content_length: u64,
    pub content_range: Option<String>,
    /// Full plaintext (or raw storage object) length, independent of the requested range.
    pub total_length: u64,
}

/// Expected plaintext metadata from `media_assets`, used to verify migration output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpectedPlaintext {
    pub byte_size: u64,
    pub sha256_hex: String,
}

/// Result of migrating one stored media object to `PSL2` v2 encryption at rest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EncryptObjectOutcome {
    /// Object is already a valid `PSL2` v2 container.
    AlreadyEncrypted,
    /// Legacy plaintext object was encrypted as `PSL2` v2.
    Encrypted {
        plaintext_bytes: u64,
        ciphertext_bytes: u64,
    },
    /// Legacy `PSL1` v1 container was decrypted and re-encrypted as `PSL2` v2.
    Upgraded {
        plaintext_bytes: u64,
        ciphertext_bytes: u64,
    },
}

/// Abstract media storage backend (SeaweedFS S3 in stateless production, local filesystem fallback).
#[async_trait]
pub trait MediaStore: Send + Sync {
    fn backend_name(&self) -> &'static str;

    async fn put_object(&self, rel_path: &str, content_type: &str, bytes: &[u8]) -> AppResult<()>;

    async fn get_object(
        &self,
        rel_path: &str,
        range_header: Option<&str>,
    ) -> AppResult<MediaStream>;

    /// Whether this store encrypts media at rest.
    fn encryption_at_rest_enabled(&self) -> bool {
        false
    }

    /// Migration-only: encrypt a legacy plaintext object to `PSL2` v2, upgrade a legacy
    /// `PSL1` v1 object to `PSL2` v2, or report an already-v2 object. Stores without
    /// encryption at rest return `Conflict`.
    async fn migrate_object(
        &self,
        _rel_path: &str,
        _expected: &ExpectedPlaintext,
    ) -> AppResult<EncryptObjectOutcome> {
        Err(AppError::Conflict(
            "media encryption at rest is not enabled".into(),
        ))
    }
}

#[derive(Clone)]
pub struct LocalMediaStore {
    root: PathBuf,
}

impl LocalMediaStore {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }
}

#[async_trait]
impl MediaStore for LocalMediaStore {
    fn backend_name(&self) -> &'static str {
        "local"
    }

    async fn put_object(&self, rel_path: &str, _content_type: &str, bytes: &[u8]) -> AppResult<()> {
        validate_storage_rel_path(rel_path)?;
        let (kind, filename) = rel_path
            .split_once('/')
            .ok_or_else(|| AppError::BadRequest("invalid media path".into()))?;

        let target_dir = self.root.join(kind);
        tokio::fs::create_dir_all(&target_dir)
            .await
            .map_err(|e| AppError::Internal(e.into()))?;

        let canonical_root =
            std::fs::canonicalize(&self.root).map_err(|e| AppError::Internal(e.into()))?;
        let canonical_dir =
            std::fs::canonicalize(&target_dir).map_err(|e| AppError::Internal(e.into()))?;
        if !canonical_dir.starts_with(&canonical_root) {
            return Err(AppError::Forbidden("media path escapes root".into()));
        }

        let tmp_name = format!(".{filename}.{}.tmp", uuid::Uuid::new_v4());
        let tmp_path = canonical_dir.join(tmp_name);
        let final_path = canonical_dir.join(filename);

        tokio::fs::write(&tmp_path, bytes)
            .await
            .map_err(|e| AppError::Internal(e.into()))?;
        tokio::fs::rename(&tmp_path, &final_path)
            .await
            .map_err(|e| {
                let _ = std::fs::remove_file(&tmp_path);
                AppError::Internal(e.into())
            })?;
        Ok(())
    }

    async fn get_object(
        &self,
        rel_path: &str,
        range_header: Option<&str>,
    ) -> AppResult<MediaStream> {
        validate_storage_rel_path(rel_path)?;
        let safe_path = resolve_safe_media_path(&self.root, rel_path)?;
        let mut file = tokio::fs::File::open(&safe_path)
            .await
            .map_err(|_| AppError::NotFound("media file missing on disk".into()))?;
        let total_len = file
            .metadata()
            .await
            .map_err(|e| AppError::Internal(e.into()))?
            .len();

        let range_opt = match range_header {
            Some(raw) => parse_range_header(raw, total_len)?,
            None => None,
        };

        if let Some(range) = range_opt {
            file.seek(SeekFrom::Start(range.start))
                .await
                .map_err(|e| AppError::Internal(e.into()))?;
            let limited = file.take(range.len());
            let stream = ReaderStream::with_capacity(limited, 64 * 1024);
            Ok(MediaStream {
                body: Body::from_stream(stream),
                is_partial: true,
                content_length: range.len(),
                content_range: Some(format!("bytes {}-{}/{}", range.start, range.end, total_len)),
                total_length: total_len,
            })
        } else {
            let stream = ReaderStream::with_capacity(file, 64 * 1024);
            Ok(MediaStream {
                body: Body::from_stream(stream),
                is_partial: false,
                content_length: total_len,
                content_range: None,
                total_length: total_len,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn filename_validation_blocks_traversal_and_wrong_ext() {
        assert_eq!(
            validate_media_filename("audio", "EP01_Biologie.mp3").unwrap(),
            "audio/mpeg"
        );
        assert_eq!(
            validate_media_filename("diagrams", "Grafik_Bio_Zelle.png").unwrap(),
            "image/png"
        );
        assert_eq!(
            validate_media_filename("diagrams", "Foto_Herz.jpg").unwrap(),
            "image/jpeg"
        );

        assert!(validate_media_filename("audio", "../../etc/passwd").is_err());
        assert!(validate_media_filename("audio", "a/b.mp3").is_err());
        assert!(validate_media_filename("audio", "a\\b.mp3").is_err());
        assert!(validate_media_filename("audio", "evil.mp3\0.jpg").is_err());
        assert!(validate_media_filename("audio", "shell.sh").is_err());
        assert!(validate_media_filename("audio", "img.png").is_err());
        assert!(validate_media_filename("diagrams", "ep.mp3").is_err());
        assert!(validate_media_filename("audio", "..hidden.mp3").is_err());
    }

    #[test]
    fn storage_key_validation_prevents_bucket_escape() {
        assert!(validate_storage_rel_path("audio/EP01_Test.mp3").is_ok());
        assert!(validate_storage_rel_path("diagrams/Grafik_Test.png").is_ok());
        assert!(validate_storage_rel_path("../secret.mp3").is_err());
        assert!(validate_storage_rel_path("/audio/EP01.mp3").is_err());
        assert!(validate_storage_rel_path("audio/sub/EP01.mp3").is_err());
        assert!(validate_storage_rel_path("audio/a\0b.mp3").is_err());
        assert!(validate_storage_rel_path("other/EP01.mp3").is_err());
    }

    #[test]
    fn safe_path_resolution_prevents_escape_and_symlink_escape() {
        let root = tempdir().unwrap();
        let outside = tempdir().unwrap();
        let secret = outside.path().join("secret.txt");
        fs::write(&secret, "topsecret").unwrap();

        let audio_dir = root.path().join("audio");
        fs::create_dir_all(&audio_dir).unwrap();
        let good = audio_dir.join("ep01.mp3");
        fs::write(&good, b"ID3").unwrap();

        let resolved = resolve_safe_media_path(root.path(), "audio/ep01.mp3").unwrap();
        assert_eq!(resolved, fs::canonicalize(&good).unwrap());

        assert!(resolve_safe_media_path(root.path(), "../outside/secret.txt").is_err());
        assert!(resolve_safe_media_path(root.path(), "/etc/passwd").is_err());
        assert!(resolve_safe_media_path(root.path(), "audio/a\0b.mp3").is_err());

        #[cfg(unix)]
        {
            let link = audio_dir.join("escape.mp3");
            std::os::unix::fs::symlink(&secret, &link).unwrap();
            assert!(resolve_safe_media_path(root.path(), "audio/escape.mp3").is_err());
        }
    }

    #[test]
    fn range_header_parsing_handles_valid_and_invalid_ranges() {
        assert_eq!(
            parse_range_header("bytes=0-99", 1000).unwrap(),
            Some(ByteRange { start: 0, end: 99 })
        );
        assert_eq!(
            parse_range_header("bytes=500-", 1000).unwrap(),
            Some(ByteRange {
                start: 500,
                end: 999
            })
        );
        assert_eq!(
            parse_range_header("bytes=-100", 1000).unwrap(),
            Some(ByteRange {
                start: 900,
                end: 999
            })
        );
        assert_eq!(
            parse_range_header("bytes=900-5000", 1000).unwrap(),
            Some(ByteRange {
                start: 900,
                end: 999
            })
        );
        assert!(parse_range_header("bytes=1000-1005", 1000).is_err());
        assert!(parse_range_header("bytes=500-200", 1000).is_err());
        assert!(parse_range_header("bytes=-0", 1000).is_err());
        assert_eq!(parse_range_header("items=0-5", 1000).unwrap(), None);
    }
}
