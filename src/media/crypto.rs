//! Chunked AEAD encryption at rest for media objects.
//!
//! ## Container format (`PSL1` v1)
//!
//! ```text
//! Header (25 bytes):
//!   0..4    magic            b"PSL1"
//!   4       format version   0x01
//!   5..9    chunk_size       u32 big-endian plaintext chunk size in bytes (1 KiB..=16 MiB, default 1 MiB)
//!   9..25   nonce_prefix     16 random bytes, unique per encryption/object write
//!
//! Body:
//!   chunk_0 || chunk_1 || ... || chunk_{n-1}
//! ```
//!
//! Each plaintext chunk is at most `chunk_size` bytes (the final chunk may be shorter;
//! empty plaintext has zero chunks). A chunk is encrypted with XChaCha20-Poly1305:
//!
//! * nonce (24 bytes) = `nonce_prefix` (16 bytes) || chunk_index (u64 big-endian).
//!   The random 128-bit per-object prefix plus the unique chunk index guarantees
//!   nonce uniqueness for a given key across every chunk and every write.
//! * AAD = `b"PSL1"` || version (1 byte) || chunk_size (u32 BE) ||
//!   `rel_path.len()` (u32 BE) || `rel_path` bytes || chunk_index (u64 BE).
//!   This binds ciphertext to its object key, chunk position, format version,
//!   and chunking parameters so chunks cannot be swapped between objects or
//!   reordered.
//! * The 16-byte Poly1305 tag is appended to each ciphertext chunk.
//!
//! Encrypted object size = 25 + plaintext_len + 16 * ceil(plaintext_len / chunk_size)
//! (for empty plaintext: 25 bytes, header only).
//!
//! Legacy plaintext objects (existing S3 media without the `PSL1` magic) are
//! detected by callers and served unchanged during migration.

use anyhow::{anyhow, bail, ensure, Context, Result};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{Key, XChaCha20Poly1305, XNonce};
use rand::RngCore;
use std::fmt;

pub const MAGIC: [u8; 4] = *b"PSL1";
pub const FORMAT_VERSION: u8 = 1;
pub const DEFAULT_CHUNK_SIZE: u32 = 1024 * 1024;
pub const MIN_CHUNK_SIZE: u32 = 1024;
pub const MAX_CHUNK_SIZE: u32 = 16 * 1024 * 1024;
pub const NONCE_PREFIX_LEN: usize = 16;
pub const NONCE_LEN: usize = 24;
pub const TAG_LEN: usize = 16;
pub const HEADER_LEN: usize = 4 + 1 + 4 + NONCE_PREFIX_LEN;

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
    pub nonce_prefix: [u8; NONCE_PREFIX_LEN],
}

/// True when `bytes` begins with the encrypted container magic.
pub fn is_encrypted_magic(bytes: &[u8]) -> bool {
    bytes.len() >= MAGIC.len() && bytes[..MAGIC.len()] == MAGIC
}

pub fn build_header(
    chunk_size: u32,
    nonce_prefix: [u8; NONCE_PREFIX_LEN],
) -> Result<[u8; HEADER_LEN]> {
    ensure!(
        (MIN_CHUNK_SIZE..=MAX_CHUNK_SIZE).contains(&chunk_size),
        "invalid media chunk size {chunk_size}"
    );
    let mut out = [0u8; HEADER_LEN];
    out[..4].copy_from_slice(&MAGIC);
    out[4] = FORMAT_VERSION;
    out[5..9].copy_from_slice(&chunk_size.to_be_bytes());
    out[9..HEADER_LEN].copy_from_slice(&nonce_prefix);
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
    ensure!(
        (MIN_CHUNK_SIZE..=MAX_CHUNK_SIZE).contains(&chunk_size),
        "invalid encrypted media chunk size {chunk_size}"
    );
    let mut nonce_prefix = [0u8; NONCE_PREFIX_LEN];
    nonce_prefix.copy_from_slice(&bytes[9..HEADER_LEN]);
    Ok(EncryptedHeader {
        version,
        chunk_size,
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

/// Additional authenticated data binding the chunk to its object path, index, and format.
pub fn build_aad(
    version: u8,
    chunk_size: u32,
    rel_path: &str,
    chunk_index: u64,
) -> Result<Vec<u8>> {
    let path_len =
        u32::try_from(rel_path.len()).map_err(|_| anyhow!("media storage key too long for AAD"))?;
    let mut aad = Vec::with_capacity(4 + 1 + 4 + 4 + rel_path.len() + 8);
    aad.extend_from_slice(&MAGIC);
    aad.push(version);
    aad.extend_from_slice(&chunk_size.to_be_bytes());
    aad.extend_from_slice(&path_len.to_be_bytes());
    aad.extend_from_slice(rel_path.as_bytes());
    aad.extend_from_slice(&chunk_index.to_be_bytes());
    Ok(aad)
}

/// Plaintext/encrypted layout derived from an encrypted object's total size and header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Layout {
    pub header: EncryptedHeader,
    pub plaintext_len: u64,
    pub chunk_count: u64,
}

impl Layout {
    /// Derive the plaintext layout from the header and total encrypted object size.
    ///
    /// Rejects headers/chunk layouts that could not have been produced by the encoder
    /// (truncated header, partial tag, zero-length final chunk, or size overflow).
    pub fn from_encrypted_size(encrypted_size: u64, header: EncryptedHeader) -> Result<Self> {
        ensure!(
            (MIN_CHUNK_SIZE..=MAX_CHUNK_SIZE).contains(&header.chunk_size),
            "invalid encrypted media chunk size {}",
            header.chunk_size
        );
        let header_len = HEADER_LEN as u64;
        if encrypted_size < header_len {
            bail!("encrypted media object is shorter than its header");
        }
        let payload = encrypted_size - header_len;
        let c = header.chunk_size as u64;
        let full_chunk_enc = c
            .checked_add(TAG_LEN as u64)
            .ok_or_else(|| anyhow!("encrypted media layout overflow"))?;
        let full_chunks = payload / full_chunk_enc;
        let remainder = payload % full_chunk_enc;

        let (chunk_count, plaintext_len) = if remainder == 0 {
            if full_chunks == 0 {
                (0, 0)
            } else {
                let len = full_chunks
                    .checked_mul(c)
                    .ok_or_else(|| anyhow!("encrypted media plaintext length overflow"))?;
                (full_chunks, len)
            }
        } else {
            if remainder <= TAG_LEN as u64 {
                bail!("encrypted media object has a truncated final chunk");
            }
            let last_plain = remainder - TAG_LEN as u64;
            let count = full_chunks
                .checked_add(1)
                .ok_or_else(|| anyhow!("encrypted media chunk count overflow"))?;
            let len = full_chunks
                .checked_mul(c)
                .and_then(|v| v.checked_add(last_plain))
                .ok_or_else(|| anyhow!("encrypted media plaintext length overflow"))?;
            (count, len)
        };

        Ok(Self {
            header,
            plaintext_len,
            chunk_count,
        })
    }

    /// Total encrypted size for a given plaintext length and chunk size.
    pub fn encrypted_size_for(plaintext_len: u64, chunk_size: u32) -> Result<u64> {
        ensure!(
            (MIN_CHUNK_SIZE..=MAX_CHUNK_SIZE).contains(&chunk_size),
            "invalid media chunk size {chunk_size}"
        );
        let c = chunk_size as u64;
        let chunks = if plaintext_len == 0 {
            0
        } else {
            plaintext_len
                .checked_add(c - 1)
                .ok_or_else(|| anyhow!("plaintext length overflow"))?
                / c
        };
        let overhead = chunks
            .checked_mul(TAG_LEN as u64)
            .ok_or_else(|| anyhow!("encrypted size overflow"))?;
        (HEADER_LEN as u64)
            .checked_add(plaintext_len)
            .and_then(|v| v.checked_add(overhead))
            .ok_or_else(|| anyhow!("encrypted size overflow"))
    }

    pub fn plaintext_chunk_len(&self, index: u64) -> Option<u64> {
        if index >= self.chunk_count {
            return None;
        }
        let c = self.header.chunk_size as u64;
        let start = index.checked_mul(c)?;
        Some((self.plaintext_len - start).min(c))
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
        ensure!(
            plaintext.len() <= header.chunk_size as usize,
            "plaintext chunk exceeds declared chunk size"
        );
        let nonce_bytes = derive_nonce(header.nonce_prefix, chunk_index);
        let nonce = XNonce::from(nonce_bytes);
        let aad = build_aad(header.version, header.chunk_size, rel_path, chunk_index)?;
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
        ensure!(
            ciphertext_with_tag.len() >= TAG_LEN,
            "encrypted media chunk is shorter than its authentication tag"
        );
        ensure!(
            ciphertext_with_tag.len() <= header.chunk_size as usize + TAG_LEN,
            "encrypted media chunk exceeds declared chunk size"
        );
        let nonce_bytes = derive_nonce(header.nonce_prefix, chunk_index);
        let nonce = XNonce::from(nonce_bytes);
        let aad = build_aad(header.version, header.chunk_size, rel_path, chunk_index)?;
        self.cipher()
            .decrypt(
                &nonce,
                Payload {
                    msg: ciphertext_with_tag,
                    aad: &aad,
                },
            )
            .map_err(|_| anyhow!("media chunk authentication failed"))
    }

    /// Encrypt a complete plaintext object using a fresh random per-object nonce prefix.
    pub fn encrypt_object(
        &self,
        rel_path: &str,
        plaintext: &[u8],
        chunk_size: u32,
    ) -> Result<Vec<u8>> {
        ensure!(
            (MIN_CHUNK_SIZE..=MAX_CHUNK_SIZE).contains(&chunk_size),
            "invalid media chunk size {chunk_size}"
        );
        let plaintext_len = u64::try_from(plaintext.len())
            .map_err(|_| anyhow!("media plaintext length does not fit u64"))?;
        let total_len = Layout::encrypted_size_for(plaintext_len, chunk_size)?;
        let total_len_usize = usize::try_from(total_len)
            .map_err(|_| anyhow!("encrypted media object too large for this platform"))?;

        let mut nonce_prefix = [0u8; NONCE_PREFIX_LEN];
        let mut rng = rand::rngs::OsRng;
        rng.try_fill_bytes(&mut nonce_prefix)
            .map_err(|e| anyhow!("failed to generate media nonce prefix: {e}"))?;

        let header_bytes = build_header(chunk_size, nonce_prefix)?;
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

#[cfg(test)]
mod tests {
    use super::*;

    fn key(byte: u8) -> MediaEncryptionKey {
        MediaEncryptionKey([byte; 32])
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
        let bytes = build_header(1024, prefix).unwrap();
        assert_eq!(bytes.len(), HEADER_LEN);
        assert_eq!(&bytes[..4], b"PSL1");
        assert_eq!(bytes[4], FORMAT_VERSION);
        assert_eq!(u32::from_be_bytes(bytes[5..9].try_into().unwrap()), 1024);
        assert_eq!(
            parse_header(&bytes).unwrap(),
            EncryptedHeader {
                version: 1,
                chunk_size: 1024,
                nonce_prefix: prefix,
            }
        );
        assert!(is_encrypted_magic(&bytes));
        assert!(is_encrypted_magic(b"PSL1"));
        assert!(!is_encrypted_magic(b"PSL"));
        assert!(!is_encrypted_magic(b"ID3\x04"));

        // rejects bad version, bad chunk size, short header, bad magic
        let mut bad = bytes;
        bad[4] = 2;
        assert!(parse_header(&bad).is_err());
        let mut bad = bytes;
        bad[5..9].copy_from_slice(&0u32.to_be_bytes());
        assert!(parse_header(&bad).is_err());
        let mut bad = bytes;
        bad[5..9].copy_from_slice(&(MAX_CHUNK_SIZE + 1).to_be_bytes());
        assert!(parse_header(&bad).is_err());
        assert!(parse_header(&bytes[..HEADER_LEN - 1]).is_err());
        let mut bad = bytes;
        bad[0] = b'X';
        assert!(parse_header(&bad).is_err());
    }

    #[test]
    fn plaintext_length_math_matches_layout() {
        let c = 1024u32;
        let prefix = [1u8; NONCE_PREFIX_LEN];
        let header = EncryptedHeader {
            version: FORMAT_VERSION,
            chunk_size: c,
            nonce_prefix: prefix,
        };
        for (plain_len, expected_chunks, expected_enc) in [
            (0u64, 0u64, HEADER_LEN as u64),
            (1, 1, HEADER_LEN as u64 + 1 + 16),
            (1023, 1, HEADER_LEN as u64 + 1023 + 16),
            (1024, 1, HEADER_LEN as u64 + 1024 + 16),
            (1025, 2, HEADER_LEN as u64 + 1025 + 32),
            (2048, 2, HEADER_LEN as u64 + 2048 + 32),
            (2049, 3, HEADER_LEN as u64 + 2049 + 48),
        ] {
            let enc_len = Layout::encrypted_size_for(plain_len, c).unwrap();
            assert_eq!(enc_len, expected_enc, "encrypted size for {plain_len}");
            let layout = Layout::from_encrypted_size(enc_len, header).unwrap();
            assert_eq!(
                layout.plaintext_len, plain_len,
                "plaintext len for {plain_len}"
            );
            assert_eq!(
                layout.chunk_count, expected_chunks,
                "chunks for {plain_len}"
            );
            assert_eq!(layout.plaintext_chunk_len(expected_chunks), None);
        }

        // malformed trailing tag lengths are rejected
        for extra in 1..=16u64 {
            assert!(
                Layout::from_encrypted_size(HEADER_LEN as u64 + extra, header).is_err(),
                "payload {extra} must be rejected"
            );
        }
        // shorter than header is rejected
        assert!(Layout::from_encrypted_size(HEADER_LEN as u64 - 1, header).is_err());
        // inconsistent layout checks
        let layout =
            Layout::from_encrypted_size(Layout::encrypted_size_for(2049, c).unwrap(), header)
                .unwrap();
        assert_eq!(layout.plaintext_chunk_len(0), Some(1024));
        assert_eq!(layout.plaintext_chunk_len(1), Some(1024));
        assert_eq!(layout.plaintext_chunk_len(2), Some(1));
        assert_eq!(layout.encrypted_chunk_len(2), Some(17));
        assert_eq!(layout.encrypted_chunk_offset(0), Some(HEADER_LEN as u64));
        assert_eq!(
            layout.encrypted_chunk_offset(1),
            Some(HEADER_LEN as u64 + 1040)
        );
        assert_eq!(
            layout.encrypted_chunk_offset(2),
            Some(HEADER_LEN as u64 + 2080)
        );
        assert_eq!(layout.chunk_range_for_plaintext(0, 1024), Some((0, 1)));
        assert_eq!(layout.chunk_range_for_plaintext(2048, 2048), Some((2, 2)));
        assert_eq!(layout.chunk_range_for_plaintext(0, 2049), None);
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
    fn chunk_aead_roundtrip_and_tamper_detection() {
        let cipher = MediaCipher::new(key(0x42));
        let header = EncryptedHeader {
            version: FORMAT_VERSION,
            chunk_size: 1024,
            nonce_prefix: [3u8; NONCE_PREFIX_LEN],
        };
        let plaintext = b"hello media";
        let encrypted = cipher
            .encrypt_chunk(&header, "audio/a.mp3", 0, plaintext)
            .unwrap();
        assert_eq!(encrypted.len(), plaintext.len() + TAG_LEN);
        assert_ne!(&encrypted[..plaintext.len()], plaintext);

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
        // wrong chunk index (AAD + nonce mismatch)
        assert!(cipher
            .decrypt_chunk(&header, "audio/a.mp3", 1, &encrypted)
            .is_err());
        // wrong version / chunk size (AAD mismatch)
        let mut wrong_version = header;
        wrong_version.version = 2;
        assert!(cipher
            .decrypt_chunk(&wrong_version, "audio/a.mp3", 0, &encrypted)
            .is_err());
        let mut wrong_chunk_size = header;
        wrong_chunk_size.chunk_size = 2048;
        assert!(cipher
            .decrypt_chunk(&wrong_chunk_size, "audio/a.mp3", 0, &encrypted)
            .is_err());
        // wrong key
        let other = MediaCipher::new(key(0x43));
        assert!(other
            .decrypt_chunk(&header, "audio/a.mp3", 0, &encrypted)
            .is_err());
        // truncated tag
        assert!(cipher
            .decrypt_chunk(&header, "audio/a.mp3", 0, &encrypted[..TAG_LEN - 1])
            .is_err());
    }

    #[test]
    fn encrypt_object_roundtrip_empty_and_multichunk() {
        let cipher = MediaCipher::new(key(0x11));
        let c = 1024u32;

        // empty object -> header only
        let empty_enc = cipher.encrypt_object("diagrams/empty.png", &[], c).unwrap();
        assert_eq!(empty_enc.len(), HEADER_LEN);
        let header = parse_header(&empty_enc).unwrap();
        let layout = Layout::from_encrypted_size(empty_enc.len() as u64, header).unwrap();
        assert_eq!(layout.plaintext_len, 0);
        assert_eq!(layout.chunk_count, 0);

        // multi chunk object -> decrypt chunk by chunk
        let plaintext: Vec<u8> = (0..(c as usize * 2 + 321))
            .map(|i| (i % 251) as u8)
            .collect();
        let encrypted = cipher
            .encrypt_object("audio/ep.mp3", &plaintext, c)
            .unwrap();
        assert_eq!(
            encrypted.len() as u64,
            Layout::encrypted_size_for(plaintext.len() as u64, c).unwrap()
        );
        assert!(is_encrypted_magic(&encrypted));
        let header = parse_header(&encrypted).unwrap();
        let layout = Layout::from_encrypted_size(encrypted.len() as u64, header).unwrap();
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

        // invalid chunk sizes rejected
        assert!(cipher.encrypt_object("audio/ep.mp3", b"x", 0).is_err());
        assert!(cipher
            .encrypt_object("audio/ep.mp3", b"x", MAX_CHUNK_SIZE + 1)
            .is_err());
    }
}
