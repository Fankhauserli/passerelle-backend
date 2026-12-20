//! Chunked AEAD encryption at rest for media objects.
//!
//! ## Container format (`PSL2` v2)
//!
//! ```text
//! Header (41 bytes):
//!   0..4    magic            b"PSL2"
//!   4       format version   0x02
//!   5..9    chunk_size       u32 big-endian plaintext chunk size in bytes
//!                            (64 KiB..=2 MiB, default 1 MiB)
//!   9..17   plaintext_len    u64 big-endian total plaintext length in bytes
//!   17..25  chunk_count      u64 big-endian number of encrypted chunks
//!                            (0 for empty plaintext)
//!   25..41  nonce_prefix     16 random bytes, unique per encryption/object write
//!
//! Body:
//!   chunk_0 || chunk_1 || ... || chunk_{n-1}
//! ```
//!
//! Each plaintext chunk is at most `chunk_size` bytes. Every non-final chunk is exactly
//! `chunk_size` bytes; the final chunk is `plaintext_len - (chunk_count - 1) * chunk_size`
//! bytes. Empty plaintext has zero chunks and is stored as a header-only object.
//!
//! A chunk is encrypted with XChaCha20-Poly1305:
//!
//! * nonce (24 bytes) = `nonce_prefix` (16 bytes) || `chunk_index` (u64 big-endian).
//!   The random 128-bit per-object prefix plus the unique chunk index guarantees
//!   nonce uniqueness for a given key across every chunk and every write.
//! * AAD = `b"PSL2"` || version (1 byte) || `chunk_size` (u32 BE) ||
//!   `plaintext_len` (u64 BE) || `chunk_count` (u64 BE) ||
//!   `rel_path.len()` (u32 BE) || `rel_path` bytes || `chunk_index` (u64 BE).
//!   This authenticates the full object length and chunk count in addition to the
//!   object key, chunk position, format version, and chunking parameters, so an
//!   object cannot be truncated at a chunk boundary, extended, or have its header
//!   length/count rewritten without failing authentication.
//! * The 16-byte Poly1305 tag is appended to each encrypted chunk.
//!
//! Exact encrypted object size = 41 + plaintext_len + 16 * chunk_count, where
//! `chunk_count` is 0 for empty plaintext and `ceil(plaintext_len / chunk_size)`
//! otherwise. Readers verify the actual encrypted object size against this exact
//! value before serving any bytes.
//!
//! `PSL1` v1 objects and legacy plaintext objects are **never** accepted by the
//! serving read path. The crate-private [`legacy_v1`] module only decrypts `PSL1`
//! objects for the admin migration endpoint, which immediately re-encrypts them as
//! `PSL2` v2.

use anyhow::{anyhow, bail, ensure, Context, Result};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{Key, XChaCha20Poly1305, XNonce};
use rand::RngCore;
use std::fmt;

pub const MAGIC: [u8; 4] = *b"PSL2";
pub const FORMAT_VERSION: u8 = 2;
pub const DEFAULT_CHUNK_SIZE: u32 = 1024 * 1024;
/// Minimum accepted chunk size. Bounds pre-authentication read/layout work.
pub const MIN_CHUNK_SIZE: u32 = 64 * 1024;
/// Maximum accepted chunk size. Unauthenticated header values beyond this are rejected
/// so a tampered object cannot inflate per-chunk buffers or S3 range reads.
pub const MAX_CHUNK_SIZE: u32 = 2 * 1024 * 1024;
pub const NONCE_PREFIX_LEN: usize = 16;
pub const NONCE_LEN: usize = 24;
pub const TAG_LEN: usize = 16;
/// 4 (magic) + 1 (version) + 4 (chunk_size) + 8 (plaintext_len) + 8 (chunk_count) + 16 (nonce prefix)
pub const HEADER_LEN: usize = 4 + 1 + 4 + 8 + 8 + NONCE_PREFIX_LEN;

/// A 32-byte media encryption key decoded from 64 hex characters.
///
/// `Debug` output is redacted so the key cannot leak into logs.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct MediaEncryptionKey([u8; 32]);

impl fmt::Debug for MediaEncryptionKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("MediaEncryptionKey([REDACTED])")
    }
}

impl MediaEncryptionKey {
    /// Parse exactly 64 ASCII hex characters (32 bytes). Surrounding whitespace is trimmed.
    pub fn from_hex(raw: &str) -> Result<Self> {
        let trimmed = raw.trim();
        ensure!(
            trimmed.len() == 64,
            "MEDIA_ENCRYPTION_KEY must be exactly 64 hex characters (32 bytes)"
        );
        ensure!(
            trimmed.bytes().all(|b| b.is_ascii_hexdigit()),
            "MEDIA_ENCRYPTION_KEY must contain only hexadecimal characters"
        );
        let decoded = hex::decode(trimmed).context("MEDIA_ENCRYPTION_KEY is not valid hex")?;
        let bytes: [u8; 32] = decoded
            .try_into()
            .map_err(|_| anyhow!("MEDIA_ENCRYPTION_KEY must decode to exactly 32 bytes"))?;
        Ok(Self(bytes))
    }

    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EncryptedHeader {
    pub version: u8,
    pub chunk_size: u32,
    pub plaintext_len: u64,
    pub chunk_count: u64,
    pub nonce_prefix: [u8; NONCE_PREFIX_LEN],
}

impl EncryptedHeader {
    /// Expected plaintext length of `chunk_index`, or `None` when out of range.
    pub fn plaintext_chunk_len(&self, chunk_index: u64) -> Option<u64> {
        if chunk_index >= self.chunk_count {
            return None;
        }
        let c = u64::from(self.chunk_size);
        let start = chunk_index.checked_mul(c)?;
        let remaining = self.plaintext_len.checked_sub(start)?;
        if remaining == 0 {
            return None;
        }
        Some(remaining.min(c))
    }
}

pub fn validate_chunk_size(chunk_size: u32) -> Result<()> {
    ensure!(
        (MIN_CHUNK_SIZE..=MAX_CHUNK_SIZE).contains(&chunk_size),
        "invalid media chunk size {chunk_size} (allowed {MIN_CHUNK_SIZE}..={MAX_CHUNK_SIZE} bytes)"
    );
    Ok(())
}

fn chunk_count_for_valid_chunk_size(plaintext_len: u64, chunk_size: u32) -> Result<u64> {
    if plaintext_len == 0 {
        return Ok(0);
    }
    let c = u64::from(chunk_size);
    plaintext_len
        .checked_add(c - 1)
        .map(|v| v / c)
        .ok_or_else(|| anyhow!("encrypted media chunk count overflow"))
}

/// Expected chunk count for a plaintext length and validated chunk size.
pub fn expected_chunk_count(plaintext_len: u64, chunk_size: u32) -> Result<u64> {
    validate_chunk_size(chunk_size)?;
    chunk_count_for_valid_chunk_size(plaintext_len, chunk_size)
}

fn validate_header_fields(chunk_size: u32, plaintext_len: u64, chunk_count: u64) -> Result<()> {
    validate_chunk_size(chunk_size)?;
    let expected = chunk_count_for_valid_chunk_size(plaintext_len, chunk_size)?;
    ensure!(
        chunk_count == expected,
        "encrypted media header chunk_count {chunk_count} does not match expected {expected} for {plaintext_len} plaintext bytes"
    );
    Ok(())
}

/// True when `bytes` begins with the `PSL2` encrypted container magic.
pub fn is_encrypted_magic(bytes: &[u8]) -> bool {
    bytes.len() >= MAGIC.len() && bytes[..MAGIC.len()] == MAGIC
}

pub fn build_header(
    chunk_size: u32,
    plaintext_len: u64,
    chunk_count: u64,
    nonce_prefix: [u8; NONCE_PREFIX_LEN],
) -> Result<[u8; HEADER_LEN]> {
    validate_header_fields(chunk_size, plaintext_len, chunk_count)?;
    let mut out = [0u8; HEADER_LEN];
    out[..4].copy_from_slice(&MAGIC);
    out[4] = FORMAT_VERSION;
    out[5..9].copy_from_slice(&chunk_size.to_be_bytes());
    out[9..17].copy_from_slice(&plaintext_len.to_be_bytes());
    out[17..25].copy_from_slice(&chunk_count.to_be_bytes());
    out[25..HEADER_LEN].copy_from_slice(&nonce_prefix);
    Ok(out)
}

pub fn parse_header(bytes: &[u8]) -> Result<EncryptedHeader> {
    if bytes.len() < HEADER_LEN {
        bail!("encrypted media header truncated");
    }
    if bytes[..4] != MAGIC {
        bail!("encrypted media header magic mismatch");
    }
    let version = bytes[4];
    if version != FORMAT_VERSION {
        bail!("unsupported encrypted media format version {version}");
    }
    let chunk_size = u32::from_be_bytes([bytes[5], bytes[6], bytes[7], bytes[8]]);
    let plaintext_len = u64::from_be_bytes([
        bytes[9], bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15], bytes[16],
    ]);
    let chunk_count = u64::from_be_bytes([
        bytes[17], bytes[18], bytes[19], bytes[20], bytes[21], bytes[22], bytes[23], bytes[24],
    ]);
    validate_header_fields(chunk_size, plaintext_len, chunk_count)?;
    let mut nonce_prefix = [0u8; NONCE_PREFIX_LEN];
    nonce_prefix.copy_from_slice(&bytes[25..HEADER_LEN]);
    Ok(EncryptedHeader {
        version,
        chunk_size,
        plaintext_len,
        chunk_count,
        nonce_prefix,
    })
}

/// Derive the 24-byte XChaCha20-Poly1305 nonce for a chunk.
pub fn derive_nonce(nonce_prefix: [u8; NONCE_PREFIX_LEN], chunk_index: u64) -> [u8; NONCE_LEN] {
    let mut nonce = [0u8; NONCE_LEN];
    nonce[..NONCE_PREFIX_LEN].copy_from_slice(&nonce_prefix);
    nonce[NONCE_PREFIX_LEN..].copy_from_slice(&chunk_index.to_be_bytes());
    nonce
}

/// Additional authenticated data binding the chunk to its object path, index, format,
/// and authenticated total plaintext length / chunk count.
pub fn build_aad(header: &EncryptedHeader, rel_path: &str, chunk_index: u64) -> Result<Vec<u8>> {
    let path_len =
        u32::try_from(rel_path.len()).map_err(|_| anyhow!("media storage key too long for AAD"))?;
    let mut aad = Vec::with_capacity(4 + 1 + 4 + 8 + 8 + 4 + rel_path.len() + 8);
    aad.extend_from_slice(&MAGIC);
    aad.push(header.version);
    aad.extend_from_slice(&header.chunk_size.to_be_bytes());
    aad.extend_from_slice(&header.plaintext_len.to_be_bytes());
    aad.extend_from_slice(&header.chunk_count.to_be_bytes());
    aad.extend_from_slice(&path_len.to_be_bytes());
    aad.extend_from_slice(rel_path.as_bytes());
    aad.extend_from_slice(&chunk_index.to_be_bytes());
    Ok(aad)
}

/// Plaintext/encrypted layout derived from an authenticated `PSL2` header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Layout {
    pub header: EncryptedHeader,
    pub plaintext_len: u64,
    pub chunk_count: u64,
}

impl Layout {
    /// Validate the header fields (chunk size bounds and `chunk_count` consistency).
    pub fn from_header(header: EncryptedHeader) -> Result<Self> {
        validate_header_fields(header.chunk_size, header.plaintext_len, header.chunk_count)?;
        Ok(Self {
            header,
            plaintext_len: header.plaintext_len,
            chunk_count: header.chunk_count,
        })
    }

    /// Validate `header` and require the actual encrypted object size to equal the
    /// exact expected size `HEADER_LEN + plaintext_len + 16 * chunk_count`.
    pub fn from_header_and_encrypted_size(
        header: EncryptedHeader,
        encrypted_size: u64,
    ) -> Result<Self> {
        let layout = Self::from_header(header)?;
        let expected = Self::encrypted_size_for(layout.plaintext_len, header.chunk_size)?;
        ensure!(
            encrypted_size == expected,
            "encrypted media object size {encrypted_size} does not match expected {expected} for plaintext_len {} and chunk_count {}",
            layout.plaintext_len,
            layout.chunk_count
        );
        Ok(layout)
    }

    /// Exact encrypted size for a given plaintext length and chunk size.
    pub fn encrypted_size_for(plaintext_len: u64, chunk_size: u32) -> Result<u64> {
        let chunks = expected_chunk_count(plaintext_len, chunk_size)?;
        let overhead = chunks
            .checked_mul(TAG_LEN as u64)
            .ok_or_else(|| anyhow!("encrypted size overflow"))?;
        (HEADER_LEN as u64)
            .checked_add(plaintext_len)
            .and_then(|v| v.checked_add(overhead))
            .ok_or_else(|| anyhow!("encrypted size overflow"))
    }

    pub fn plaintext_chunk_len(&self, index: u64) -> Option<u64> {
        self.header.plaintext_chunk_len(index)
    }

    pub fn encrypted_chunk_len(&self, index: u64) -> Option<u64> {
        self.plaintext_chunk_len(index)
            .map(|len| len + TAG_LEN as u64)
    }

    pub fn encrypted_chunk_offset(&self, index: u64) -> Option<u64> {
        if index >= self.chunk_count {
            return None;
        }
        let full_chunk_enc = self.header.chunk_size as u64 + TAG_LEN as u64;
        (HEADER_LEN as u64).checked_add(index.checked_mul(full_chunk_enc)?)
    }

    /// Inclusive first/last chunk indices covering an inclusive plaintext byte range.
    pub fn chunk_range_for_plaintext(&self, start: u64, end: u64) -> Option<(u64, u64)> {
        if self.plaintext_len == 0 || start > end || end >= self.plaintext_len {
            return None;
        }
        let c = self.header.chunk_size as u64;
        Some((start / c, end / c))
    }
}

/// Keyed chunk encrypt/decrypt operations.
#[derive(Clone)]
pub struct MediaCipher {
    key: MediaEncryptionKey,
}

impl fmt::Debug for MediaCipher {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("MediaCipher([REDACTED])")
    }
}

impl MediaCipher {
    pub fn new(key: MediaEncryptionKey) -> Self {
        Self { key }
    }

    fn cipher(&self) -> XChaCha20Poly1305 {
        XChaCha20Poly1305::new(&Key::from(*self.key.as_bytes()))
    }

    pub fn encrypt_chunk(
        &self,
        header: &EncryptedHeader,
        rel_path: &str,
        chunk_index: u64,
        plaintext: &[u8],
    ) -> Result<Vec<u8>> {
        let expected_len = header
            .plaintext_chunk_len(chunk_index)
            .ok_or_else(|| anyhow!("invalid media chunk index {chunk_index}"))?;
        ensure!(
            plaintext.len() as u64 == expected_len,
            "plaintext chunk length {} does not match declared chunk length {expected_len}",
            plaintext.len()
        );
        let nonce_bytes = derive_nonce(header.nonce_prefix, chunk_index);
        let nonce = XNonce::from(nonce_bytes);
        let aad = build_aad(header, rel_path, chunk_index)?;
        self.cipher()
            .encrypt(
                &nonce,
                Payload {
                    msg: plaintext,
                    aad: &aad,
                },
            )
            .map_err(|_| anyhow!("media chunk encryption failed"))
    }

    pub fn decrypt_chunk(
        &self,
        header: &EncryptedHeader,
        rel_path: &str,
        chunk_index: u64,
        ciphertext_with_tag: &[u8],
    ) -> Result<Vec<u8>> {
        let expected_plain_len = header
            .plaintext_chunk_len(chunk_index)
            .ok_or_else(|| anyhow!("invalid media chunk index {chunk_index}"))?;
        let expected_cipher_len = usize::try_from(
            expected_plain_len
                .checked_add(TAG_LEN as u64)
                .ok_or_else(|| anyhow!("encrypted media chunk length overflow"))?,
        )
        .map_err(|_| anyhow!("encrypted media chunk too large for this platform"))?;
        ensure!(
            ciphertext_with_tag.len() == expected_cipher_len,
            "encrypted media chunk length {} does not match expected {expected_cipher_len}",
            ciphertext_with_tag.len()
        );
        let nonce_bytes = derive_nonce(header.nonce_prefix, chunk_index);
        let nonce = XNonce::from(nonce_bytes);
        let aad = build_aad(header, rel_path, chunk_index)?;
        let plaintext = self
            .cipher()
            .decrypt(
                &nonce,
                Payload {
                    msg: ciphertext_with_tag,
                    aad: &aad,
                },
            )
            .map_err(|_| anyhow!("media chunk authentication failed"))?;
        ensure!(
            plaintext.len() as u64 == expected_plain_len,
            "decrypted media chunk length {} does not match expected {expected_plain_len}",
            plaintext.len()
        );
        Ok(plaintext)
    }

    /// Encrypt a complete plaintext object as `PSL2` v2 using a fresh random per-object nonce prefix.
    pub fn encrypt_object(
        &self,
        rel_path: &str,
        plaintext: &[u8],
        chunk_size: u32,
    ) -> Result<Vec<u8>> {
        validate_chunk_size(chunk_size)?;
        let plaintext_len = u64::try_from(plaintext.len())
            .map_err(|_| anyhow!("media plaintext length does not fit u64"))?;
        let chunk_count = expected_chunk_count(plaintext_len, chunk_size)?;
        let total_len = Layout::encrypted_size_for(plaintext_len, chunk_size)?;
        let total_len_usize = usize::try_from(total_len)
            .map_err(|_| anyhow!("encrypted media object too large for this platform"))?;

        let mut nonce_prefix = [0u8; NONCE_PREFIX_LEN];
        let mut rng = rand::rngs::OsRng;
        rng.try_fill_bytes(&mut nonce_prefix)
            .map_err(|e| anyhow!("failed to generate media nonce prefix: {e}"))?;

        let header_bytes = build_header(chunk_size, plaintext_len, chunk_count, nonce_prefix)?;
        let header = parse_header(&header_bytes)?;

        let mut out = Vec::with_capacity(total_len_usize);
        out.extend_from_slice(&header_bytes);
        let chunk_size_usize = chunk_size as usize;
        for (idx, chunk) in plaintext.chunks(chunk_size_usize).enumerate() {
            let idx_u64 =
                u64::try_from(idx).map_err(|_| anyhow!("media chunk index does not fit u64"))?;
            let encrypted = self.encrypt_chunk(&header, rel_path, idx_u64, chunk)?;
            out.extend_from_slice(&encrypted);
        }
        debug_assert_eq!(out.len() as u64, total_len);
        Ok(out)
    }
}

/// Migration-only support for the legacy `PSL1` v1 container.
///
/// v1 did not authenticate total plaintext length or chunk count, so v1 objects must
/// never be served by the normal read path (`EncryptedMediaStore::get_object` rejects
/// them). The admin migration endpoint uses [`decrypt_object`] to recover the plaintext
/// and immediately re-encrypts it as `PSL2` v2.
pub(crate) mod legacy_v1 {
    use super::*;

    pub const LEGACY_MAGIC: [u8; 4] = *b"PSL1";
    pub const LEGACY_FORMAT_VERSION: u8 = 1;
    pub const LEGACY_HEADER_LEN: usize = 4 + 1 + 4 + NONCE_PREFIX_LEN;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct LegacyHeader {
        pub version: u8,
        pub chunk_size: u32,
        pub nonce_prefix: [u8; NONCE_PREFIX_LEN],
    }

    /// True when `bytes` begins with the legacy `PSL1` magic.
    pub fn is_legacy_magic(bytes: &[u8]) -> bool {
        bytes.len() >= LEGACY_MAGIC.len() && bytes[..LEGACY_MAGIC.len()] == LEGACY_MAGIC
    }

    pub fn parse_header(bytes: &[u8]) -> Result<LegacyHeader> {
        if bytes.len() < LEGACY_HEADER_LEN {
            bail!("legacy encrypted media header truncated");
        }
        if bytes[..4] != LEGACY_MAGIC {
            bail!("legacy encrypted media header magic mismatch");
        }
        let version = bytes[4];
        if version != LEGACY_FORMAT_VERSION {
            bail!("unsupported legacy encrypted media format version {version}");
        }
        let chunk_size = u32::from_be_bytes([bytes[5], bytes[6], bytes[7], bytes[8]]);
        // Apply the same bounded chunk-size policy as v2 so migration cannot be driven
        // into oversized reads by a tampered legacy header.
        validate_chunk_size(chunk_size)?;
        let mut nonce_prefix = [0u8; NONCE_PREFIX_LEN];
        nonce_prefix.copy_from_slice(&bytes[9..LEGACY_HEADER_LEN]);
        Ok(LegacyHeader {
            version,
            chunk_size,
            nonce_prefix,
        })
    }

    /// Legacy v1 AAD: magic || version || chunk_size || path_len || path || chunk_index.
    /// It intentionally lacks total length / chunk count, which is why v1 is migration-only.
    pub fn build_aad(
        version: u8,
        chunk_size: u32,
        rel_path: &str,
        chunk_index: u64,
    ) -> Result<Vec<u8>> {
        let path_len = u32::try_from(rel_path.len())
            .map_err(|_| anyhow!("media storage key too long for legacy AAD"))?;
        let mut aad = Vec::with_capacity(4 + 1 + 4 + 4 + rel_path.len() + 8);
        aad.extend_from_slice(&LEGACY_MAGIC);
        aad.push(version);
        aad.extend_from_slice(&chunk_size.to_be_bytes());
        aad.extend_from_slice(&path_len.to_be_bytes());
        aad.extend_from_slice(rel_path.as_bytes());
        aad.extend_from_slice(&chunk_index.to_be_bytes());
        Ok(aad)
    }

    /// Decrypt a complete legacy `PSL1` v1 object for migration only.
    pub fn decrypt_object(
        cipher: &MediaCipher,
        rel_path: &str,
        encrypted: &[u8],
    ) -> Result<Vec<u8>> {
        let header = parse_header(encrypted)?;
        let encrypted_len = u64::try_from(encrypted.len())
            .map_err(|_| anyhow!("legacy media object too large for this platform"))?;
        let payload = encrypted_len
            .checked_sub(LEGACY_HEADER_LEN as u64)
            .ok_or_else(|| anyhow!("legacy encrypted media object is shorter than its header"))?;
        let c = u64::from(header.chunk_size);
        let full_chunk_enc = c
            .checked_add(TAG_LEN as u64)
            .ok_or_else(|| anyhow!("legacy encrypted media layout overflow"))?;
        let full_chunks = payload / full_chunk_enc;
        let remainder = payload % full_chunk_enc;
        let (chunk_count, plaintext_len) = if remainder == 0 {
            if full_chunks == 0 {
                (0u64, 0u64)
            } else {
                let len = full_chunks
                    .checked_mul(c)
                    .ok_or_else(|| anyhow!("legacy media plaintext length overflow"))?;
                (full_chunks, len)
            }
        } else {
            if remainder <= TAG_LEN as u64 {
                bail!("legacy encrypted media object has a truncated final chunk");
            }
            let last_plain = remainder - TAG_LEN as u64;
            let count = full_chunks
                .checked_add(1)
                .ok_or_else(|| anyhow!("legacy media chunk count overflow"))?;
            let len = full_chunks
                .checked_mul(c)
                .and_then(|v| v.checked_add(last_plain))
                .ok_or_else(|| anyhow!("legacy media plaintext length overflow"))?;
            (count, len)
        };
        ensure!(
            plaintext_len <= 64 * 1024 * 1024,
            "legacy encrypted media object exceeds migration plaintext limit"
        );

        let xchacha = cipher.cipher();
        let mut out = Vec::with_capacity(
            usize::try_from(plaintext_len)
                .map_err(|_| anyhow!("legacy media plaintext too large for this platform"))?,
        );
        let mut offset = LEGACY_HEADER_LEN;
        for idx in 0..chunk_count {
            let chunk_plain_len = header
                .plaintext_chunk_len_for_migration(idx, chunk_count, plaintext_len, c)
                .ok_or_else(|| anyhow!("legacy media chunk index out of range"))?;
            let enc_len = usize::try_from(
                chunk_plain_len
                    .checked_add(TAG_LEN as u64)
                    .ok_or_else(|| anyhow!("legacy encrypted chunk length overflow"))?,
            )
            .map_err(|_| anyhow!("legacy encrypted chunk too large for this platform"))?;
            let end = offset
                .checked_add(enc_len)
                .ok_or_else(|| anyhow!("legacy encrypted chunk offset overflow"))?;
            let chunk = encrypted
                .get(offset..end)
                .ok_or_else(|| anyhow!("legacy encrypted media object truncated"))?;
            let nonce_bytes = derive_nonce(header.nonce_prefix, idx);
            let aad = build_aad(header.version, header.chunk_size, rel_path, idx)?;
            let plaintext = xchacha
                .decrypt(
                    &XNonce::from(nonce_bytes),
                    Payload {
                        msg: chunk,
                        aad: &aad,
                    },
                )
                .map_err(|_| anyhow!("legacy media chunk authentication failed"))?;
            ensure!(
                plaintext.len() as u64 == chunk_plain_len,
                "legacy media chunk length mismatch"
            );
            out.extend_from_slice(&plaintext);
            offset = end;
        }
        ensure!(
            offset == encrypted.len(),
            "legacy encrypted media layout mismatch"
        );
        Ok(out)
    }

    impl LegacyHeader {
        fn plaintext_chunk_len_for_migration(
            &self,
            chunk_index: u64,
            chunk_count: u64,
            plaintext_len: u64,
            c: u64,
        ) -> Option<u64> {
            if chunk_index >= chunk_count {
                return None;
            }
            let start = chunk_index.checked_mul(c)?;
            let remaining = plaintext_len.checked_sub(start)?;
            if remaining == 0 {
                return None;
            }
            Some(remaining.min(c))
        }
    }

    /// Build a legacy `PSL1` v1 fixture. Test-only helper to verify migration upgrades.
    #[cfg(test)]
    pub fn encrypt_object_for_test(
        cipher: &MediaCipher,
        rel_path: &str,
        plaintext: &[u8],
        chunk_size: u32,
    ) -> Result<Vec<u8>> {
        validate_chunk_size(chunk_size)?;
        let mut nonce_prefix = [0u8; NONCE_PREFIX_LEN];
        let mut rng = rand::rngs::OsRng;
        rng.try_fill_bytes(&mut nonce_prefix)
            .map_err(|e| anyhow!("failed to generate legacy nonce prefix: {e}"))?;

        let mut out = Vec::new();
        out.extend_from_slice(&LEGACY_MAGIC);
        out.push(LEGACY_FORMAT_VERSION);
        out.extend_from_slice(&chunk_size.to_be_bytes());
        out.extend_from_slice(&nonce_prefix);

        let xchacha = cipher.cipher();
        for (idx, chunk) in plaintext.chunks(chunk_size as usize).enumerate() {
            let idx_u64 = u64::try_from(idx)
                .map_err(|_| anyhow!("legacy media chunk index does not fit u64"))?;
            let nonce_bytes = derive_nonce(nonce_prefix, idx_u64);
            let aad = build_aad(LEGACY_FORMAT_VERSION, chunk_size, rel_path, idx_u64)?;
            let encrypted = xchacha
                .encrypt(
                    &XNonce::from(nonce_bytes),
                    Payload {
                        msg: chunk,
                        aad: &aad,
                    },
                )
                .map_err(|_| anyhow!("legacy media chunk encryption failed"))?;
            out.extend_from_slice(&encrypted);
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const C: u32 = MIN_CHUNK_SIZE;

    fn key(byte: u8) -> MediaEncryptionKey {
        MediaEncryptionKey([byte; 32])
    }

    fn header_for(
        plaintext_len: u64,
        chunk_size: u32,
        nonce_prefix: [u8; NONCE_PREFIX_LEN],
    ) -> EncryptedHeader {
        let chunk_count = expected_chunk_count(plaintext_len, chunk_size).unwrap();
        let bytes = build_header(chunk_size, plaintext_len, chunk_count, nonce_prefix).unwrap();
        parse_header(&bytes).unwrap()
    }

    #[test]
    fn key_hex_decode_validates_length_and_hex() {
        let raw = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";
        let parsed = MediaEncryptionKey::from_hex(raw).unwrap();
        assert_eq!(parsed.as_bytes()[0], 0x00);
        assert_eq!(parsed.as_bytes()[15], 0xff);
        assert_eq!(parsed.as_bytes()[31], 0xff);
        // whitespace is trimmed, uppercase hex is accepted
        assert_eq!(
            MediaEncryptionKey::from_hex(&format!("  {} \n", raw.to_uppercase())).unwrap(),
            parsed
        );
        // redacted debug
        assert_eq!(format!("{parsed:?}"), "MediaEncryptionKey([REDACTED])");

        assert!(MediaEncryptionKey::from_hex("").is_err());
        assert!(MediaEncryptionKey::from_hex(&"a".repeat(63)).is_err());
        assert!(MediaEncryptionKey::from_hex(&"a".repeat(66)).is_err());
        assert!(MediaEncryptionKey::from_hex(&"z".repeat(64)).is_err());
        assert!(MediaEncryptionKey::from_hex(&"0x".repeat(32)).is_err());
    }

    #[test]
    fn header_roundtrip_and_magic_detection() {
        let prefix = [7u8; NONCE_PREFIX_LEN];
        let bytes = build_header(C, 123_456, 2, prefix).unwrap();
        assert_eq!(bytes.len(), HEADER_LEN);
        assert_eq!(HEADER_LEN, 41);
        assert_eq!(&bytes[..4], b"PSL2");
        assert_eq!(bytes[4], FORMAT_VERSION);
        assert_eq!(u32::from_be_bytes(bytes[5..9].try_into().unwrap()), C);
        assert_eq!(
            u64::from_be_bytes(bytes[9..17].try_into().unwrap()),
            123_456
        );
        assert_eq!(u64::from_be_bytes(bytes[17..25].try_into().unwrap()), 2);
        assert_eq!(
            parse_header(&bytes).unwrap(),
            EncryptedHeader {
                version: 2,
                chunk_size: C,
                plaintext_len: 123_456,
                chunk_count: 2,
                nonce_prefix: prefix,
            }
        );
        assert!(is_encrypted_magic(&bytes));
        assert!(is_encrypted_magic(b"PSL2"));
        assert!(!is_encrypted_magic(b"PSL"));
        assert!(!is_encrypted_magic(b"PSL1"));
        assert!(!is_encrypted_magic(b"ID3\x04"));
        assert!(legacy_v1::is_legacy_magic(b"PSL1"));
        assert!(!legacy_v1::is_legacy_magic(b"PSL2"));

        // rejects bad version, bad chunk sizes, inconsistent count, short header, bad magic
        let mut bad = bytes;
        bad[4] = 3;
        assert!(parse_header(&bad).is_err());
        let mut bad = bytes;
        bad[5..9].copy_from_slice(&0u32.to_be_bytes());
        assert!(parse_header(&bad).is_err());
        let mut bad = bytes;
        bad[5..9].copy_from_slice(&(MIN_CHUNK_SIZE - 1).to_be_bytes());
        assert!(parse_header(&bad).is_err());
        let mut bad = bytes;
        bad[5..9].copy_from_slice(&(MAX_CHUNK_SIZE + 1).to_be_bytes());
        assert!(parse_header(&bad).is_err());
        // Old v1 max 16 MiB is rejected by the clamped v2 bound.
        let mut bad = bytes;
        bad[5..9].copy_from_slice(&(16 * 1024 * 1024u32).to_be_bytes());
        assert!(parse_header(&bad).is_err());
        // Tampered chunk count no longer matches ceil(len / chunk_size).
        let mut bad = bytes;
        bad[17..25].copy_from_slice(&1u64.to_be_bytes());
        assert!(parse_header(&bad).is_err());
        // Tampered plaintext length that makes the count inconsistent (3 chunks expected).
        let mut bad = bytes;
        bad[9..17].copy_from_slice(&(2 * u64::from(C) + 1).to_be_bytes());
        assert!(parse_header(&bad).is_err());
        assert!(parse_header(&bytes[..HEADER_LEN - 1]).is_err());
        let mut bad = bytes;
        bad[0] = b'X';
        assert!(parse_header(&bad).is_err());

        // build_header validates the same invariants.
        assert!(build_header(MIN_CHUNK_SIZE - 1, 0, 0, prefix).is_err());
        assert!(build_header(MAX_CHUNK_SIZE + 1, 0, 0, prefix).is_err());
        assert!(build_header(C, 1, 2, prefix).is_err());
        assert!(build_header(C, 0, 1, prefix).is_err());
    }

    #[test]
    fn plaintext_length_math_matches_exact_sizes_and_layout() {
        let prefix = [1u8; NONCE_PREFIX_LEN];
        let c = u64::from(C);
        let header_len = HEADER_LEN as u64;
        for (plain_len, expected_chunks, expected_enc) in [
            (0u64, 0u64, header_len),
            (1, 1, header_len + 1 + 16),
            (c - 1, 1, header_len + c - 1 + 16),
            (c, 1, header_len + c + 16),
            (c + 1, 2, header_len + c + 1 + 32),
            (2 * c, 2, header_len + 2 * c + 32),
            (2 * c + 1, 3, header_len + 2 * c + 1 + 48),
        ] {
            let chunk_count = expected_chunk_count(plain_len, C).unwrap();
            assert_eq!(chunk_count, expected_chunks, "chunks for {plain_len}");
            let enc_len = Layout::encrypted_size_for(plain_len, C).unwrap();
            assert_eq!(enc_len, expected_enc, "encrypted size for {plain_len}");
            let header = header_for(plain_len, C, prefix);
            assert_eq!(header.chunk_count, expected_chunks);
            let layout = Layout::from_header_and_encrypted_size(header, enc_len).unwrap();
            assert_eq!(layout.plaintext_len, plain_len);
            assert_eq!(layout.chunk_count, expected_chunks);
            assert_eq!(layout.plaintext_chunk_len(expected_chunks), None);

            // Exact-size enforcement: one byte short, one byte long, or extra tag rejected.
            assert!(Layout::from_header_and_encrypted_size(header, enc_len - 1).is_err());
            assert!(Layout::from_header_and_encrypted_size(header, enc_len + 1).is_err());
            assert!(Layout::from_header_and_encrypted_size(header, enc_len + 16).is_err());
            // Header-only object is only valid for empty plaintext.
            if plain_len > 0 {
                assert!(Layout::from_header_and_encrypted_size(header, header_len).is_err());
            }
        }

        // A non-empty header cannot validate against a header-only object size.
        let nonempty_header = header_for(1, C, prefix);
        assert!(Layout::from_header_and_encrypted_size(nonempty_header, header_len).is_err());

        // Malformed trailing tag lengths are rejected (no valid chunk layout).
        for extra in 1..=16u64 {
            let header = header_for(0, C, prefix);
            assert!(Layout::from_header_and_encrypted_size(header, header_len + extra).is_err());
        }

        let layout = Layout::from_header_and_encrypted_size(header_for(2 * c + 1, C, prefix), {
            Layout::encrypted_size_for(2 * c + 1, C).unwrap()
        })
        .unwrap();
        assert_eq!(layout.plaintext_chunk_len(0), Some(c));
        assert_eq!(layout.plaintext_chunk_len(1), Some(c));
        assert_eq!(layout.plaintext_chunk_len(2), Some(1));
        assert_eq!(layout.plaintext_chunk_len(3), None);
        assert_eq!(layout.encrypted_chunk_len(2), Some(17));
        assert_eq!(layout.encrypted_chunk_offset(0), Some(HEADER_LEN as u64));
        assert_eq!(
            layout.encrypted_chunk_offset(1),
            Some(HEADER_LEN as u64 + c + 16)
        );
        assert_eq!(
            layout.encrypted_chunk_offset(2),
            Some(HEADER_LEN as u64 + 2 * (c + 16))
        );
        assert_eq!(layout.chunk_range_for_plaintext(0, c), Some((0, 1)));
        assert_eq!(layout.chunk_range_for_plaintext(2 * c, 2 * c), Some((2, 2)));
        assert_eq!(layout.chunk_range_for_plaintext(0, 2 * c + 1), None);
    }

    #[test]
    fn nonce_derivation_is_unique_per_chunk() {
        let prefix = [9u8; NONCE_PREFIX_LEN];
        let n0 = derive_nonce(prefix, 0);
        let n1 = derive_nonce(prefix, 1);
        let n_big = derive_nonce(prefix, u64::MAX);
        assert_eq!(&n0[..NONCE_PREFIX_LEN], &prefix);
        assert_ne!(n0, n1);
        assert_ne!(n1, n_big);
        assert_eq!(&n1[NONCE_PREFIX_LEN..], &1u64.to_be_bytes());
    }

    #[test]
    fn aad_binds_total_len_chunk_count_path_index_and_format_fields() {
        let base = EncryptedHeader {
            version: FORMAT_VERSION,
            chunk_size: C,
            plaintext_len: 2 * u64::from(C),
            chunk_count: 2,
            nonce_prefix: [3u8; NONCE_PREFIX_LEN],
        };
        let baseline = build_aad(&base, "audio/a.mp3", 0).unwrap();

        let mut changed_version = base;
        changed_version.version = 3;
        let mut changed_chunk_size = base;
        changed_chunk_size.chunk_size = C + 1;
        let mut changed_len = base;
        changed_len.plaintext_len += 1;
        let mut changed_count = base;
        changed_count.chunk_count += 1;

        for other in [
            build_aad(&changed_version, "audio/a.mp3", 0).unwrap(),
            build_aad(&changed_chunk_size, "audio/a.mp3", 0).unwrap(),
            build_aad(&changed_len, "audio/a.mp3", 0).unwrap(),
            build_aad(&changed_count, "audio/a.mp3", 0).unwrap(),
            build_aad(&base, "audio/b.mp3", 0).unwrap(),
            build_aad(&base, "audio/a.mp3", 1).unwrap(),
        ] {
            assert_ne!(baseline, other);
        }

        // The AAD layout includes all authenticated fields in big-endian order.
        let mut expected = Vec::new();
        expected.extend_from_slice(b"PSL2");
        expected.push(2);
        expected.extend_from_slice(&C.to_be_bytes());
        expected.extend_from_slice(&(2 * u64::from(C)).to_be_bytes());
        expected.extend_from_slice(&2u64.to_be_bytes());
        expected.extend_from_slice(&(("audio/a.mp3".len() as u32).to_be_bytes()));
        expected.extend_from_slice(b"audio/a.mp3");
        expected.extend_from_slice(&0u64.to_be_bytes());
        assert_eq!(baseline, expected);
    }

    #[test]
    fn chunk_aead_roundtrip_and_tamper_detection() {
        let cipher = MediaCipher::new(key(0x42));
        let c = u64::from(C);
        let plaintext = vec![0x5au8; C as usize];
        let header = header_for(2 * c, C, [3u8; NONCE_PREFIX_LEN]);
        let encrypted = cipher
            .encrypt_chunk(&header, "audio/a.mp3", 0, &plaintext)
            .unwrap();
        assert_eq!(encrypted.len(), plaintext.len() + TAG_LEN);
        assert_ne!(&encrypted[..plaintext.len()], plaintext.as_slice());

        let decrypted = cipher
            .decrypt_chunk(&header, "audio/a.mp3", 0, &encrypted)
            .unwrap();
        assert_eq!(decrypted, plaintext);

        // flip ciphertext byte
        let mut tampered = encrypted.clone();
        tampered[0] ^= 0x01;
        assert!(cipher
            .decrypt_chunk(&header, "audio/a.mp3", 0, &tampered)
            .is_err());
        // flip tag byte
        let mut tampered_tag = encrypted.clone();
        *tampered_tag.last_mut().unwrap() ^= 0x80;
        assert!(cipher
            .decrypt_chunk(&header, "audio/a.mp3", 0, &tampered_tag)
            .is_err());
        // wrong object key (AAD mismatch)
        assert!(cipher
            .decrypt_chunk(&header, "audio/b.mp3", 0, &encrypted)
            .is_err());
        // wrong chunk index (AAD + nonce mismatch; length is still valid for chunk 1)
        assert!(cipher
            .decrypt_chunk(&header, "audio/a.mp3", 1, &encrypted)
            .is_err());
        // tampered version (AAD mismatch)
        let mut wrong_version = header;
        wrong_version.version = 3;
        assert!(cipher
            .decrypt_chunk(&wrong_version, "audio/a.mp3", 0, &encrypted)
            .is_err());
        // tampered total plaintext length (AAD mismatch, chunk length unchanged)
        let mut wrong_len = header;
        wrong_len.plaintext_len += 1;
        assert!(cipher
            .decrypt_chunk(&wrong_len, "audio/a.mp3", 0, &encrypted)
            .is_err());
        // tampered chunk count (AAD mismatch, chunk length unchanged)
        let mut wrong_count = header;
        wrong_count.chunk_count += 1;
        assert!(cipher
            .decrypt_chunk(&wrong_count, "audio/a.mp3", 0, &encrypted)
            .is_err());
        // tampered chunk size (AAD mismatch / length mismatch)
        let mut wrong_chunk_size = header;
        wrong_chunk_size.chunk_size = C + 1;
        assert!(cipher
            .decrypt_chunk(&wrong_chunk_size, "audio/a.mp3", 0, &encrypted)
            .is_err());
        // wrong key
        let other = MediaCipher::new(key(0x43));
        assert!(other
            .decrypt_chunk(&header, "audio/a.mp3", 0, &encrypted)
            .is_err());
        // truncated ciphertext / tag and over-long ciphertext are rejected
        assert!(cipher
            .decrypt_chunk(&header, "audio/a.mp3", 0, &encrypted[..TAG_LEN - 1])
            .is_err());
        assert!(cipher
            .decrypt_chunk(&header, "audio/a.mp3", 0, &encrypted[..encrypted.len() - 1])
            .is_err());
        let mut too_long = encrypted.clone();
        too_long.push(0);
        assert!(cipher
            .decrypt_chunk(&header, "audio/a.mp3", 0, &too_long)
            .is_err());
        // out-of-range chunk index
        assert!(cipher
            .decrypt_chunk(&header, "audio/a.mp3", 2, &encrypted)
            .is_err());
    }

    #[test]
    fn encrypt_chunk_rejects_wrong_plaintext_lengths() {
        let cipher = MediaCipher::new(key(0x42));
        let c = u64::from(C);
        let header = header_for(2 * c + 1, C, [3u8; NONCE_PREFIX_LEN]);
        // non-final chunks must be exactly chunk_size
        assert!(cipher
            .encrypt_chunk(&header, "audio/a.mp3", 0, &vec![0u8; C as usize - 1])
            .is_err());
        // final chunk must be exact remainder
        assert!(cipher
            .encrypt_chunk(&header, "audio/a.mp3", 2, &[0u8; 2])
            .is_err());
        assert!(cipher
            .encrypt_chunk(&header, "audio/a.mp3", 2, &[0u8; 1])
            .is_ok());
        // chunk index outside declared count
        assert!(cipher
            .encrypt_chunk(&header, "audio/a.mp3", 3, &[0u8; 1])
            .is_err());
    }

    #[test]
    fn encrypt_object_roundtrip_empty_and_multichunk() {
        let cipher = MediaCipher::new(key(0x11));
        let c = C;

        // empty object -> header only
        let empty_enc = cipher.encrypt_object("diagrams/empty.png", &[], c).unwrap();
        assert_eq!(empty_enc.len(), HEADER_LEN);
        assert_eq!(&empty_enc[..4], b"PSL2");
        let header = parse_header(&empty_enc).unwrap();
        assert_eq!(header.plaintext_len, 0);
        assert_eq!(header.chunk_count, 0);
        let layout =
            Layout::from_header_and_encrypted_size(header, empty_enc.len() as u64).unwrap();
        assert_eq!(layout.plaintext_len, 0);
        assert_eq!(layout.chunk_count, 0);

        // multi chunk object -> decrypt chunk by chunk
        let plaintext: Vec<u8> = (0..(c as usize * 2 + 321))
            .map(|i| (i % 251) as u8)
            .collect();
        let encrypted = cipher
            .encrypt_object("audio/ep.mp3", &plaintext, c)
            .unwrap();
        let expected_size = Layout::encrypted_size_for(plaintext.len() as u64, c).unwrap();
        assert_eq!(encrypted.len() as u64, expected_size);
        assert!(is_encrypted_magic(&encrypted));
        let header = parse_header(&encrypted).unwrap();
        assert_eq!(header.plaintext_len, plaintext.len() as u64);
        assert_eq!(header.chunk_count, 3);
        let layout =
            Layout::from_header_and_encrypted_size(header, encrypted.len() as u64).unwrap();
        assert_eq!(layout.plaintext_len, plaintext.len() as u64);
        assert_eq!(layout.chunk_count, 3);

        let mut recovered = Vec::new();
        for idx in 0..layout.chunk_count {
            let offset = layout.encrypted_chunk_offset(idx).unwrap() as usize;
            let len = layout.encrypted_chunk_len(idx).unwrap() as usize;
            let dec = cipher
                .decrypt_chunk(
                    &header,
                    "audio/ep.mp3",
                    idx,
                    &encrypted[offset..offset + len],
                )
                .unwrap();
            assert_eq!(dec.len() as u64, layout.plaintext_chunk_len(idx).unwrap());
            recovered.extend_from_slice(&dec);
        }
        assert_eq!(recovered, plaintext);

        // fresh write uses a fresh nonce prefix
        let encrypted2 = cipher
            .encrypt_object("audio/ep.mp3", &plaintext, c)
            .unwrap();
        let header2 = parse_header(&encrypted2).unwrap();
        assert_ne!(header.nonce_prefix, header2.nonce_prefix);
        assert_ne!(encrypted, encrypted2);

        // invalid chunk sizes rejected (0, below clamped min, above clamped max)
        assert!(cipher.encrypt_object("audio/ep.mp3", b"x", 0).is_err());
        assert!(cipher
            .encrypt_object("audio/ep.mp3", b"x", MIN_CHUNK_SIZE - 1)
            .is_err());
        assert!(cipher
            .encrypt_object("audio/ep.mp3", b"x", MAX_CHUNK_SIZE + 1)
            .is_err());
    }

    #[test]
    fn legacy_v1_fixture_decrypts_only_through_migration_helper() {
        let cipher = MediaCipher::new(key(0x31));
        let c = C;
        let plaintext: Vec<u8> = (0..(c as usize * 2 + 333))
            .map(|i| (i % 251) as u8)
            .collect();
        let legacy =
            legacy_v1::encrypt_object_for_test(&cipher, "audio/v1.mp3", &plaintext, c).unwrap();
        assert_eq!(&legacy[..4], b"PSL1");
        assert!(!is_encrypted_magic(&legacy));
        assert!(parse_header(&legacy).is_err());

        let recovered = legacy_v1::decrypt_object(&cipher, "audio/v1.mp3", &legacy).unwrap();
        assert_eq!(recovered, plaintext);

        // Wrong path/key and tampering fail authentication.
        assert!(legacy_v1::decrypt_object(&cipher, "audio/other.mp3", &legacy).is_err());
        let other = MediaCipher::new(key(0x32));
        assert!(legacy_v1::decrypt_object(&other, "audio/v1.mp3", &legacy).is_err());
        let mut tampered = legacy.clone();
        *tampered.last_mut().unwrap() ^= 0x01;
        assert!(legacy_v1::decrypt_object(&cipher, "audio/v1.mp3", &tampered).is_err());

        // Empty legacy object (header only) decrypts to empty plaintext.
        let empty_legacy =
            legacy_v1::encrypt_object_for_test(&cipher, "audio/empty.mp3", &[], c).unwrap();
        assert_eq!(empty_legacy.len(), legacy_v1::LEGACY_HEADER_LEN);
        assert!(
            legacy_v1::decrypt_object(&cipher, "audio/empty.mp3", &empty_legacy)
                .unwrap()
                .is_empty()
        );
    }
}
