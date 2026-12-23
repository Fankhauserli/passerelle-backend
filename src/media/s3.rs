use crate::error::{AppError, AppResult};
use crate::media::{validate_storage_rel_path, MediaStore, MediaStream};
use anyhow::anyhow;
use async_trait::async_trait;
use axum::body::Body;
use axum::http::{header, Method, StatusCode};
use chrono::{DateTime, Utc};
use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};
use std::time::Duration;
use url::Url;

type HmacSha256 = Hmac<Sha256>;

#[derive(Clone)]
pub struct S3Config {
    pub endpoint: String,
    pub bucket: String,
    pub region: String,
    pub access_key_id: String,
    pub secret_access_key: String,
    pub force_path_style: bool,
}

impl std::fmt::Debug for S3Config {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("S3Config")
            .field("endpoint", &self.endpoint)
            .field("bucket", &self.bucket)
            .field("region", &self.region)
            .field("access_key_id", &self.access_key_id)
            .field("secret_access_key", &"<redacted>")
            .field("force_path_style", &self.force_path_style)
            .finish()
    }
}

#[derive(Clone)]
pub struct S3MediaStore {
    http: reqwest::Client,
    cfg: S3Config,
}

impl S3MediaStore {
    pub fn new(cfg: S3Config) -> anyhow::Result<Self> {
        let endpoint = cfg.endpoint.trim_end_matches('/').to_string();
        Url::parse(&endpoint)?;
        if cfg.bucket.trim().is_empty()
            || cfg.bucket.contains('/')
            || cfg.bucket.contains("..")
            || cfg.bucket.contains('\0')
        {
            return Err(anyhow!("invalid S3_BUCKET name"));
        }
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(60))
            .build()?;
        Ok(Self {
            http,
            cfg: S3Config { endpoint, ..cfg },
        })
    }

    fn object_url_and_host(&self, rel_path: &str) -> AppResult<(String, String, String)> {
        validate_storage_rel_path(rel_path)?;
        let parsed = Url::parse(&self.cfg.endpoint).map_err(|e| AppError::Internal(e.into()))?;
        let base_host = match parsed.port() {
            Some(p) => format!("{}:{p}", parsed.host_str().unwrap_or("")),
            None => parsed.host_str().unwrap_or("").to_string(),
        };

        if self.cfg.force_path_style {
            let canonical_uri = format!("/{}/{}", self.cfg.bucket, rel_path);
            let url = format!("{}{}", self.cfg.endpoint, canonical_uri);
            Ok((url, base_host, canonical_uri))
        } else {
            let host = format!("{}.{}", self.cfg.bucket, base_host);
            let canonical_uri = format!("/{rel_path}");
            let url = format!("{}://{host}{canonical_uri}", parsed.scheme());
            Ok((url, host, canonical_uri))
        }
    }

    fn sign_request(
        &self,
        method: &Method,
        host: &str,
        canonical_uri: &str,
        payload_hash: &str,
        now: DateTime<Utc>,
    ) -> (String, String) {
        let amz_date = now.format("%Y%m%dT%H%M%SZ").to_string();
        let date_stamp = now.format("%Y%m%d").to_string();

        let canonical_headers =
            format!("host:{host}\nx-amz-content-sha256:{payload_hash}\nx-amz-date:{amz_date}\n");
        let signed_headers = "host;x-amz-content-sha256;x-amz-date";

        let canonical_request = format!(
            "{}\n{}\n\n{}\n{}\n{}",
            method.as_str(),
            canonical_uri,
            canonical_headers,
            signed_headers,
            payload_hash
        );

        let credential_scope = format!("{date_stamp}/{}/s3/aws4_request", self.cfg.region);
        let req_hash = hex::encode(Sha256::digest(canonical_request.as_bytes()));
        let string_to_sign =
            format!("AWS4-HMAC-SHA256\n{amz_date}\n{credential_scope}\n{req_hash}");

        let k_date = hmac_sha256(
            format!("AWS4{}", self.cfg.secret_access_key).as_bytes(),
            date_stamp.as_bytes(),
        );
        let k_region = hmac_sha256(&k_date, self.cfg.region.as_bytes());
        let k_service = hmac_sha256(&k_region, b"s3");
        let k_signing = hmac_sha256(&k_service, b"aws4_request");
        let signature = hex::encode(hmac_sha256(&k_signing, string_to_sign.as_bytes()));

        let authorization = format!(
            "AWS4-HMAC-SHA256 Credential={}/{credential_scope}, SignedHeaders={signed_headers}, Signature={signature}",
            self.cfg.access_key_id
        );
        (amz_date, authorization)
    }
}

fn hmac_sha256(key: &[u8], data: &[u8]) -> Vec<u8> {
    let mut mac = HmacSha256::new_from_slice(key).expect("HMAC accepts any key length");
    mac.update(data);
    mac.finalize().into_bytes().to_vec()
}

/// Parse `Content-Range: bytes */<total>` from a 416 response.
fn parse_unsatisfied_range_total(value: &str) -> Option<u64> {
    let rest = value.trim().strip_prefix("bytes ")?;
    let total = rest.strip_prefix("*/")?;
    total.trim().parse::<u64>().ok()
}

/// Parse the total size from `Content-Range: bytes <start>-<end>/<total>`.
fn parse_content_range_total(value: &str) -> Option<u64> {
    let (_, total) = value.trim().strip_prefix("bytes ")?.split_once('/')?;
    total.trim().parse::<u64>().ok()
}

#[async_trait]
impl MediaStore for S3MediaStore {
    fn backend_name(&self) -> &'static str {
        "s3"
    }

    async fn put_object(&self, rel_path: &str, content_type: &str, bytes: &[u8]) -> AppResult<()> {
        let (url, host, canonical_uri) = self.object_url_and_host(rel_path)?;
        let payload_hash = hex::encode(Sha256::digest(bytes));
        let (amz_date, auth) = self.sign_request(
            &Method::PUT,
            &host,
            &canonical_uri,
            &payload_hash,
            Utc::now(),
        );

        let resp = self
            .http
            .put(&url)
            .header(header::HOST, &host)
            .header(header::CONTENT_TYPE, content_type)
            .header("x-amz-content-sha256", &payload_hash)
            .header("x-amz-date", &amz_date)
            .header(header::AUTHORIZATION, &auth)
            .body(bytes.to_vec())
            .send()
            .await
            .map_err(|e| AppError::ServiceUnavailable(format!("S3 put_object failed: {e}")))?;

        if !resp.status().is_success() {
            let status = resp.status();
            // Never log raw S3 error bodies: they can echo signed request details or object data.
            tracing::error!(%status, %rel_path, "S3 PutObject error");
            return Err(AppError::ServiceUnavailable(format!(
                "S3 PutObject returned HTTP {status}"
            )));
        }
        Ok(())
    }

    async fn get_object(
        &self,
        rel_path: &str,
        range_header: Option<&str>,
    ) -> AppResult<MediaStream> {
        let (url, host, canonical_uri) = self.object_url_and_host(rel_path)?;
        let empty_hash = hex::encode(Sha256::digest(b""));
        let (amz_date, auth) =
            self.sign_request(&Method::GET, &host, &canonical_uri, &empty_hash, Utc::now());

        let mut req = self
            .http
            .get(&url)
            .header(header::HOST, &host)
            .header("x-amz-content-sha256", &empty_hash)
            .header("x-amz-date", &amz_date)
            .header(header::AUTHORIZATION, &auth);

        if let Some(range) = range_header {
            // Validate byte-range syntax before forwarding to S3 (prevents malformed/oversized range abuse).
            // Callers serving media parse client ranges against the plaintext total first; this guard
            // is internal, so reject malformed syntax as BadRequest instead of emitting a bogus 416.
            let trimmed = range.trim();
            if !trimmed.starts_with("bytes=")
                || trimmed.len() > 64
                || !trimmed[6..]
                    .bytes()
                    .all(|b| b.is_ascii_digit() || b == b'-')
            {
                return Err(AppError::BadRequest("invalid media range header".into()));
            }
            req = req.header(header::RANGE, trimmed);
        }

        let resp = req
            .send()
            .await
            .map_err(|e| AppError::ServiceUnavailable(format!("S3 get_object failed: {e}")))?;

        match resp.status() {
            StatusCode::NOT_FOUND => Err(AppError::NotFound("media object not found".into())),
            StatusCode::RANGE_NOT_SATISFIABLE => {
                // Prefer the object's real total from `Content-Range: bytes */<total>`;
                // fall back to 0 only if the backend omits/mangles the header.
                let total = resp
                    .headers()
                    .get(header::CONTENT_RANGE)
                    .and_then(|v| v.to_str().ok())
                    .and_then(parse_unsatisfied_range_total)
                    .unwrap_or(0);
                Err(AppError::RangeNotSatisfiable(total))
            }
            status if status == StatusCode::OK || status == StatusCode::PARTIAL_CONTENT => {
                let is_partial = status == StatusCode::PARTIAL_CONTENT;
                let content_range = resp
                    .headers()
                    .get(header::CONTENT_RANGE)
                    .and_then(|v| v.to_str().ok())
                    .map(String::from);
                let content_length = resp
                    .headers()
                    .get(header::CONTENT_LENGTH)
                    .and_then(|v| v.to_str().ok())
                    .and_then(|s| s.parse::<u64>().ok())
                    .unwrap_or(0);
                let total_length = content_range
                    .as_deref()
                    .and_then(parse_content_range_total)
                    .unwrap_or(content_length);
                let body = Body::from_stream(resp.bytes_stream());
                Ok(MediaStream {
                    body,
                    is_partial,
                    content_length,
                    content_range,
                    total_length,
                })
            }
            status => {
                tracing::error!(%status, %rel_path, "S3 GetObject unexpected status");
                Err(AppError::ServiceUnavailable(format!(
                    "S3 GetObject returned HTTP {status}"
                )))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::extract::State;
    use axum::http::HeaderMap;
    use axum::routing::put;
    use axum::Router;
    use http_body_util::BodyExt;
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};
    use tokio::net::TcpListener;

    type MockBucket = Arc<Mutex<HashMap<String, Vec<u8>>>>;

    #[derive(Clone, Default)]
    struct CapturedLogs(Arc<Mutex<Vec<u8>>>);

    impl std::io::Write for CapturedLogs {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(buf);
            Ok(buf.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for CapturedLogs {
        type Writer = CapturedLogs;

        fn make_writer(&'a self) -> Self::Writer {
            self.clone()
        }
    }

    async fn spawn_mock_s3() -> (String, MockBucket) {
        let store: MockBucket = Arc::new(Mutex::new(HashMap::new()));
        let app = Router::new()
            .route(
                "/passerelle-media/{kind}/{filename}",
                put(
                    |State(s): State<MockBucket>,
                     axum::extract::Path((kind, filename)): axum::extract::Path<(
                        String,
                        String,
                    )>,
                     headers: HeaderMap,
                     body: axum::body::Bytes| async move {
                        let auth = headers
                            .get(header::AUTHORIZATION)
                            .and_then(|v| v.to_str().ok())
                            .unwrap_or("");
                        assert!(auth.starts_with("AWS4-HMAC-SHA256 "));
                        s.lock()
                            .unwrap()
                            .insert(format!("{kind}/{filename}"), body.to_vec());
                        StatusCode::OK
                    },
                )
                .get(
                    |State(s): State<MockBucket>,
                     axum::extract::Path((kind, filename)): axum::extract::Path<(
                        String,
                        String,
                    )>,
                     headers: HeaderMap| async move {
                        let key = format!("{kind}/{filename}");
                        let Some(data) = s.lock().unwrap().get(&key).cloned() else {
                            return (StatusCode::NOT_FOUND, HeaderMap::new(), Vec::new());
                        };
                        let mut out_h = HeaderMap::new();
                        if let Some(range) =
                            headers.get(header::RANGE).and_then(|v| v.to_str().ok())
                        {
                            match crate::media::parse_range_header(range, data.len() as u64) {
                                Ok(Some(br)) => {
                                    let slice = data[br.start as usize..=br.end as usize].to_vec();
                                    out_h.insert(
                                        header::CONTENT_RANGE,
                                        format!("bytes {}-{}/{}", br.start, br.end, data.len())
                                            .parse()
                                            .unwrap(),
                                    );
                                    out_h.insert(
                                        header::CONTENT_LENGTH,
                                        slice.len().to_string().parse().unwrap(),
                                    );
                                    return (StatusCode::PARTIAL_CONTENT, out_h, slice);
                                }
                                Ok(None) => {}
                                Err(_) => {
                                    out_h.insert(
                                        header::CONTENT_RANGE,
                                        format!("bytes */{}", data.len()).parse().unwrap(),
                                    );
                                    return (StatusCode::RANGE_NOT_SATISFIABLE, out_h, Vec::new());
                                }
                            }
                        }
                        out_h.insert(
                            header::CONTENT_LENGTH,
                            data.len().to_string().parse().unwrap(),
                        );
                        (StatusCode::OK, out_h, data)
                    },
                ),
            )
            .with_state(store.clone());

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });

        (format!("http://{addr}"), store)
    }

    fn s3_config(endpoint: String) -> S3Config {
        S3Config {
            endpoint,
            bucket: "passerelle-media".into(),
            region: "us-east-1".into(),
            access_key_id: "test-ak".into(),
            secret_access_key: "test-sk".into(),
            force_path_style: true,
        }
    }

    #[tokio::test]
    async fn put_object_error_log_omits_raw_s3_response_body() {
        let app = Router::new().route(
            "/passerelle-media/{kind}/{filename}",
            put(|| async {
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "RAW_S3_SECRET_ERROR_BODY signed-request-details",
                )
            }),
        );
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });

        let s3 = S3MediaStore::new(s3_config(format!("http://{addr}"))).unwrap();
        let logs = CapturedLogs::default();
        let subscriber = tracing_subscriber::fmt()
            .json()
            .with_writer(logs.clone())
            .finish();
        let guard = tracing::subscriber::set_default(subscriber);

        let err = s3
            .put_object("audio/EP01_Test.mp3", "audio/mpeg", b"payload")
            .await
            .unwrap_err();
        drop(guard);

        let log_text = String::from_utf8(logs.0.lock().unwrap().clone()).unwrap();
        assert!(err.to_string().contains("500"));
        assert!(!err.to_string().contains("RAW_S3_SECRET_ERROR_BODY"));
        assert!(log_text.contains("S3 PutObject error"), "logs: {log_text}");
        assert!(log_text.contains("audio/EP01_Test.mp3"), "logs: {log_text}");
        assert!(
            !log_text.contains("RAW_S3_SECRET_ERROR_BODY"),
            "logs leaked raw S3 body: {log_text}"
        );
    }

    #[test]
    fn debug_redacts_secret_access_key_and_keeps_non_secret_metadata() {
        let cfg = S3Config {
            endpoint: "https://s3.example.test".into(),
            bucket: "passerelle-media".into(),
            region: "eu-central-1".into(),
            access_key_id: "AKIA-TEST-ID".into(),
            secret_access_key: "s3-super-secret-access-key".into(),
            force_path_style: true,
        };
        let debug = format!("{cfg:?}");
        assert!(!debug.contains("s3-super-secret-access-key"));
        assert!(debug.contains("<redacted>"));
        assert!(debug.contains("S3Config"));
        assert!(debug.contains("https://s3.example.test"));
        assert!(debug.contains("passerelle-media"));
        assert!(debug.contains("eu-central-1"));
    }

    #[tokio::test]
    async fn s3_put_and_range_get_with_sigv4_and_key_validation() {
        let (endpoint, _bucket) = spawn_mock_s3().await;
        let s3 = S3MediaStore::new(s3_config(endpoint)).unwrap();

        let payload = b"0123456789abcdef";
        s3.put_object("audio/EP01_Test.mp3", "audio/mpeg", payload)
            .await
            .unwrap();

        // Range GET -> 206 Partial Content
        let stream = s3
            .get_object("audio/EP01_Test.mp3", Some("bytes=2-5"))
            .await
            .unwrap();
        assert!(stream.is_partial);
        assert_eq!(stream.content_range.as_deref(), Some("bytes 2-5/16"));
        assert_eq!(stream.total_length, 16);
        let bytes = stream.body.collect().await.unwrap().to_bytes();
        assert_eq!(&bytes[..], b"2345");

        // Unsatisfiable range preserves the real object total from Content-Range.
        match s3
            .get_object("audio/EP01_Test.mp3", Some("bytes=16-20"))
            .await
        {
            Err(AppError::RangeNotSatisfiable(total)) => assert_eq!(total, 16),
            Ok(_) => panic!("expected RangeNotSatisfiable(16)"),
            Err(e) => panic!("expected RangeNotSatisfiable(16), got {e}"),
        }
        // Malformed internal range syntax is rejected before forwarding (never a bogus 416 total).
        assert!(matches!(
            s3.get_object("audio/EP01_Test.mp3", Some("bytes=abc"))
                .await,
            Err(AppError::BadRequest(_))
        ));

        // Zero-byte object probe returns 416 with total 0 from the backend.
        s3.put_object("diagrams/Empty.png", "image/png", b"")
            .await
            .unwrap();
        match s3
            .get_object("diagrams/Empty.png", Some("bytes=0-40"))
            .await
        {
            Err(AppError::RangeNotSatisfiable(total)) => assert_eq!(total, 0),
            other => panic!(
                "expected RangeNotSatisfiable(0), got {}",
                other.map(|s| s.content_length).unwrap_or(u64::MAX)
            ),
        }

        // Reject traversal key before sending any HTTP request
        assert!(s3
            .get_object("../other-bucket/secret.mp3", None)
            .await
            .is_err());
        assert!(s3
            .put_object("audio/a\0b.mp3", "audio/mpeg", b"x")
            .await
            .is_err());
    }

    #[tokio::test]
    async fn encrypted_store_over_s3_mock_encrypts_at_rest_and_serves_plaintext_ranges() {
        use crate::media::ExpectedPlaintext;

        let (endpoint, bucket) = spawn_mock_s3().await;
        let raw_s3 = S3MediaStore::new(s3_config(endpoint)).unwrap();
        let key = crate::media::MediaEncryptionKey::from_hex(&"5a".repeat(32)).unwrap();
        let chunk_size = crate::media::MIN_CHUNK_SIZE;
        let store =
            crate::media::EncryptedMediaStore::with_chunk_size(Arc::new(raw_s3), key, chunk_size)
                .unwrap();
        assert_eq!(store.backend_name(), "s3+encrypted");

        let c = chunk_size as usize;
        let payload: Vec<u8> = (0..(c * 2 + 200)).map(|i| (i % 251) as u8).collect();
        store
            .put_object("audio/EP02_Enc.mp3", "audio/mpeg", &payload)
            .await
            .unwrap();

        // Raw S3 object is ciphertext with PSL2 magic, never plaintext bytes.
        let raw = bucket
            .lock()
            .unwrap()
            .get("audio/EP02_Enc.mp3")
            .cloned()
            .unwrap();
        assert_eq!(&raw[..4], b"PSL2");
        assert_eq!(
            raw.len() as u64,
            crate::media::crypto::Layout::encrypted_size_for(payload.len() as u64, chunk_size)
                .unwrap()
        );
        assert!(!raw.windows(payload.len()).any(|w| w == payload.as_slice()));

        // Full GET streams plaintext with plaintext Content-Length.
        let stream = store.get_object("audio/EP02_Enc.mp3", None).await.unwrap();
        assert!(!stream.is_partial);
        assert_eq!(stream.content_length, payload.len() as u64);
        assert_eq!(stream.total_length, payload.len() as u64);
        assert!(stream.content_range.is_none());
        assert_eq!(
            stream.body.collect().await.unwrap().to_bytes().to_vec(),
            payload
        );

        // Range GET spanning chunk boundaries via SigV4 Range GETs.
        let start = c - 500;
        let end = c + 500;
        let stream = store
            .get_object("audio/EP02_Enc.mp3", Some(&format!("bytes={start}-{end}")))
            .await
            .unwrap();
        assert!(stream.is_partial);
        assert_eq!(stream.content_length, (end - start + 1) as u64);
        assert_eq!(stream.total_length, payload.len() as u64);
        assert_eq!(
            stream.content_range.as_deref(),
            Some(format!("bytes {start}-{end}/{}", payload.len()).as_str())
        );
        assert_eq!(
            stream.body.collect().await.unwrap().to_bytes().to_vec(),
            payload[start..=end]
        );

        // Legacy plaintext object already in the bucket is refused by strict reads, then
        // upgraded to PSL2 v2 by migration and served as plaintext ranges.
        let legacy = b"\x89PNG legacy".to_vec();
        bucket
            .lock()
            .unwrap()
            .insert("diagrams/Legacy.png".to_string(), legacy.clone());
        assert!(matches!(
            store
                .get_object("diagrams/Legacy.png", Some("bytes=0-3"))
                .await,
            Err(AppError::Internal(_))
        ));
        let expected = ExpectedPlaintext {
            byte_size: legacy.len() as u64,
            sha256_hex: hex::encode(Sha256::digest(&legacy)),
        };
        let outcome = store
            .migrate_object("diagrams/Legacy.png", &expected)
            .await
            .unwrap();
        assert_eq!(
            outcome,
            crate::media::EncryptObjectOutcome::Encrypted {
                plaintext_bytes: legacy.len() as u64,
                ciphertext_bytes: crate::media::crypto::Layout::encrypted_size_for(
                    legacy.len() as u64,
                    chunk_size
                )
                .unwrap(),
            }
        );
        let raw = bucket
            .lock()
            .unwrap()
            .get("diagrams/Legacy.png")
            .cloned()
            .unwrap();
        assert_eq!(&raw[..4], b"PSL2");
        let stream = store
            .get_object("diagrams/Legacy.png", Some("bytes=0-3"))
            .await
            .unwrap();
        assert!(stream.is_partial);
        assert_eq!(stream.content_length, 4);
        assert_eq!(stream.total_length, legacy.len() as u64);
        assert_eq!(
            stream.body.collect().await.unwrap().to_bytes().to_vec(),
            b"\x89PNG"
        );

        // Traversal keys are rejected before any HTTP request.
        assert!(store
            .get_object("../other-bucket/secret.mp3", None)
            .await
            .is_err());
    }
}
