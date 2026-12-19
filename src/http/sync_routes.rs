use crate::auth::RequireAdminSync;
use crate::content::sync::{get_sync_status, store_media_upload, upsert_content_batch};
use crate::content::SyncContentPayload;
use crate::error::AppResult;
use crate::AppState;
use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use serde_json::json;
use subtle::ConstantTimeEq;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/status", get(sync_status))
        .route(
            "/content",
            post(sync_content).layer(DefaultBodyLimit::max(32 * 1024 * 1024)),
        )
        .route(
            "/media/{kind}/{filename}",
            put(sync_media).layer(DefaultBodyLimit::max(64 * 1024 * 1024 + 1024)),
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
    Ok(Json(result))
}

async fn sync_media(
    State(state): State<AppState>,
    _: RequireAdminSync,
    Path((kind, filename)): Path<(String, String)>,
    headers: HeaderMap,
    body: Bytes,
) -> AppResult<Response> {
    // Validate canonical filename and kind BEFORE any DB lookup or header checks.
    crate::media::validate_media_filename(&kind, &filename)?;

    // Support idempotent If-None-Match fast skip when SHA-256 already stored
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

    let expected_sha = headers.get("x-media-sha256").and_then(|v| v.to_str().ok());

    let sha256 = store_media_upload(
        &state.pool,
        &state.config.media_root,
        &kind,
        &filename,
        expected_sha,
        &body,
    )
    .await?;

    Ok((
        StatusCode::OK,
        [(header::ETAG, format!("\"{sha256}\""))],
        Json(json!({
            "filename": filename,
            "kind": kind,
            "sha256": sha256,
            "bytes": body.len(),
        })),
    )
        .into_response())
}
