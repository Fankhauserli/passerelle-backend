use crate::auth::RequireAdminSync;
use crate::content::sync::{
    get_sync_status, lock_media_object, store_media_via_store, upsert_content_batch,
};
use crate::content::SyncContentPayload;
use crate::error::{AppError, AppResult};
use crate::media::{validate_media_filename, EncryptObjectOutcome, ExpectedPlaintext};
use crate::AppState;
use anyhow::anyhow;
use axum::body::{to_bytes, Body};
use axum::extract::{DefaultBodyLimit, Path, Request, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use futures::StreamExt;
use serde_json::json;
use sqlx::Row;
use subtle::ConstantTimeEq;

const MAX_AUDIO_BYTES: usize = 64 * 1024 * 1024;
const MAX_DIAGRAM_BYTES: usize = 16 * 1024 * 1024;
/// Bounded concurrency for legacy media migration (caps peak memory).
const MEDIA_MIGRATION_CONCURRENCY: usize = 2;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/status", get(sync_status))
        .route(
            "/content",
            post(sync_content).layer(DefaultBodyLimit::max(32 * 1024 * 1024)),
        )
        .route("/media/encrypt-existing", post(encrypt_existing_media))
        .route(
            "/media/{kind}/{filename}",
            put(sync_media).layer(DefaultBodyLimit::disable()),
        )
}

async fn sync_status(
    State(state): State<AppState>,
    _: RequireAdminSync,
) -> AppResult<impl IntoResponse> {
    let manifest = get_sync_status(&state.pool).await?;
    Ok(Json(manifest))
}

async fn sync_content(
    State(state): State<AppState>,
    _: RequireAdminSync,
    Json(payload): Json<SyncContentPayload>,
) -> AppResult<impl IntoResponse> {
    let result = upsert_content_batch(&state.pool, &payload).await?;

    // Invalidate shared Valkey curriculum cache after content sync
    let mut cache_invalidated: Option<usize> = None;
    if let Some(cache) = state.cache.as_ref() {
        let deleted = cache.invalidate_curriculum().await;
        tracing::info!(deleted, "Valkey curriculum cache invalidated");
        cache_invalidated = Some(deleted);
    }

    let mut opensearch_indexed: Option<usize> = None;
    if let Some(os) = state.opensearch.as_ref() {
        match os.bulk_index_curriculum(&payload).await {
            Ok(count) => {
                tracing::info!(count, "OpenSearch curriculum bulk index complete");
                opensearch_indexed = Some(count);
            }
            Err(e) => {
                tracing::warn!(error = %e, "OpenSearch bulk index failed; Postgres FTS remains active");
            }
        }
    }

    Ok(Json(json!({
        "sync_log_id": result.sync_log_id,
        "upserted": result.upserted,
        "unchanged": result.unchanged,
        "deleted": result.deleted,
        "opensearch_indexed": opensearch_indexed,
        "cache_invalidated": cache_invalidated,
        "media_backend": state.media_store.backend_name(),
    })))
}

/// Idempotently migrate all existing `media_assets` objects to `PSL2` v2 encryption at rest:
/// legacy plaintext objects are encrypted (`encrypted`), legacy `PSL1` v1 objects are
/// decrypted and re-encrypted (`upgraded`), and `PSL2` v2 objects are skipped
/// (`already_encrypted`). Admin-sync protected (`X-Sync-Token` or
/// `Authorization: Bearer <SYNC_ADMIN_TOKEN>`).
///
/// Each object is processed under the same per-object transaction-scoped advisory lock
/// (`lock_media_object`, keyed by `storage_rel_path`) used by the media upload route, so a
/// migration read/encrypt/PUT cannot overwrite a concurrent newer upload.
async fn encrypt_existing_media(
    State(state): State<AppState>,
    _: RequireAdminSync,
) -> AppResult<impl IntoResponse> {
    if !state.media_store.encryption_at_rest_enabled() {
        return Err(AppError::Conflict(
            "media encryption at rest is not enabled".into(),
        ));
    }

    let rows = sqlx::query(
        "SELECT storage_rel_path, byte_size, sha256_hex FROM media_assets ORDER BY storage_rel_path",
    )
    .fetch_all(&state.pool)
    .await?;
    let mut items: Vec<(String, ExpectedPlaintext)> = Vec::with_capacity(rows.len());
    for row in rows {
        let rel_path: String = row.try_get("storage_rel_path")?;
        let byte_size: i64 = row.try_get("byte_size")?;
        let byte_size = u64::try_from(byte_size)
            .map_err(|_| AppError::Internal(anyhow!("negative media byte_size")))?;
        let sha256_hex: String = row.try_get("sha256_hex")?;
        items.push((
            rel_path,
            ExpectedPlaintext {
                byte_size,
                sha256_hex,
            },
        ));
    }
    let scanned = items.len();

    let pool = state.pool.clone();
    let store = state.media_store.clone();
    let results: Vec<(String, AppResult<EncryptObjectOutcome>)> =
        futures::stream::iter(items.into_iter().map(|(rel_path, expected)| {
            let pool = pool.clone();
            let store = store.clone();
            async move {
                let result = async {
                    let mut tx = pool.begin().await?;
                    lock_media_object(&mut tx, &rel_path).await?;
                    let outcome = store.migrate_object(&rel_path, &expected).await?;
                    tx.commit().await?;
                    Ok::<EncryptObjectOutcome, AppError>(outcome)
                }
                .await;
                (rel_path, result)
            }
        }))
        .buffer_unordered(MEDIA_MIGRATION_CONCURRENCY)
        .collect()
        .await;

    let mut encrypted = 0usize;
    let mut upgraded = 0usize;
    let mut already_encrypted = 0usize;
    let mut failed = 0usize;
    let mut plaintext_bytes = 0u64;
    let mut ciphertext_bytes = 0u64;
    let mut errors = Vec::new();
    for (rel_path, result) in results {
        match result {
            Ok(EncryptObjectOutcome::AlreadyEncrypted) => already_encrypted += 1,
            Ok(EncryptObjectOutcome::Encrypted {
                plaintext_bytes: p,
                ciphertext_bytes: c,
            }) => {
                encrypted += 1;
                plaintext_bytes += p;
                ciphertext_bytes += c;
            }
            Ok(EncryptObjectOutcome::Upgraded {
                plaintext_bytes: p,
                ciphertext_bytes: c,
            }) => {
                upgraded += 1;
                plaintext_bytes += p;
                ciphertext_bytes += c;
            }
            Err(e) => {
                failed += 1;
                tracing::warn!(%rel_path, error = %e, "failed migrating media object to PSL2 v2");
                if errors.len() < 20 {
                    errors.push(json!({ "rel_path": rel_path, "error": e.to_string() }));
                }
            }
        }
    }

    Ok(Json(json!({
        "scanned": scanned,
        "encrypted": encrypted,
        "upgraded": upgraded,
        "already_encrypted": already_encrypted,
        "failed": failed,
        "plaintext_bytes_encrypted": plaintext_bytes,
        "ciphertext_bytes_written": ciphertext_bytes,
        "errors": errors,
        "media_backend": state.media_store.backend_name(),
    })))
}

async fn sync_media(
    State(state): State<AppState>,
    _: RequireAdminSync,
    Path((kind, filename)): Path<(String, String)>,
    req: Request<Body>,
) -> AppResult<Response> {
    // 1. Validate canonical filename and kind BEFORE any DB lookup or buffering.
    validate_media_filename(&kind, &filename)?;

    let max_bytes = match kind.as_str() {
        "audio" => MAX_AUDIO_BYTES,
        "diagrams" => MAX_DIAGRAM_BYTES,
        _ => return Err(AppError::BadRequest("invalid media kind".into())),
    };

    let headers = req.headers();

    // 2. Require X-Media-Sha256 header (valid 64-char hex digest) BEFORE buffering.
    let expected_sha = headers
        .get("x-media-sha256")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.trim().trim_matches('"').to_ascii_lowercase())
        .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or_else(|| {
            AppError::Validation("X-Media-Sha256 header (64-char hex) is required".into())
        })?;

    // 3. Reject oversized Content-Length BEFORE reading the body.
    if let Some(cl) = headers
        .get(header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse::<usize>().ok())
    {
        if cl > max_bytes {
            return Err(AppError::PayloadTooLarge(format!(
                "media file exceeds {max_bytes} bytes limit"
            )));
        }
    }

    // 4. Support idempotent If-None-Match fast skip when SHA-256 already stored.
    if let Some(inm) = headers
        .get(header::IF_NONE_MATCH)
        .and_then(|v| v.to_str().ok())
    {
        let requested_hash = inm.trim().trim_matches('"').to_ascii_lowercase();
        let existing: Option<String> =
            sqlx::query_scalar("SELECT sha256_hex FROM media_assets WHERE filename = $1")
                .bind(&filename)
                .fetch_optional(&state.pool)
                .await?;
        if let Some(stored) = existing {
            let matches: bool = stored
                .to_ascii_lowercase()
                .as_bytes()
                .ct_eq(requested_hash.as_bytes())
                .into();
            if matches {
                return Ok((StatusCode::NOT_MODIFIED, ()).into_response());
            }
        }
    }

    // 5. Buffer body strictly bounded by per-kind limit (`16 MiB` diagrams, `64 MiB` audio).
    let body = to_bytes(req.into_body(), max_bytes).await.map_err(|_| {
        AppError::PayloadTooLarge(format!("media file exceeds {max_bytes} bytes limit"))
    })?;

    let storage_rel = format!("{kind}/{filename}");
    let mut tx = state.pool.begin().await?;
    lock_media_object(&mut tx, &storage_rel).await?;
    let sha256 = store_media_via_store(
        &mut tx,
        state.media_store.as_ref(),
        &kind,
        &filename,
        &expected_sha,
        &body,
    )
    .await?;
    tx.commit().await?;

    Ok((
        StatusCode::OK,
        [(header::ETAG, format!("\"{sha256}\""))],
        Json(json!({
            "filename": filename,
            "kind": kind,
            "sha256": sha256,
            "bytes": body.len(),
            "backend": state.media_store.backend_name(),
        })),
    )
        .into_response())
}
