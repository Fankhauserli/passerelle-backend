use crate::auth::RequireUser;
use crate::error::{AppError, AppResult};
use crate::media::{parse_range_header, resolve_safe_media_path, validate_media_filename};
use crate::AppState;
use axum::body::Body;
use axum::extract::{Path, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use sqlx::Row;
use std::io::SeekFrom;
use tokio::io::{AsyncReadExt, AsyncSeekExt};
use tokio_util::io::ReaderStream;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/media/audio/{filename}", get(serve_audio))
        .route("/media/diagrams/{filename}", get(serve_diagram))
}

async fn serve_audio(
    State(state): State<AppState>,
    _: RequireUser,
    Path(filename): Path<String>,
    headers: HeaderMap,
) -> AppResult<Response> {
    serve_media(state, "audio", &filename, headers).await
}

async fn serve_diagram(
    State(state): State<AppState>,
    _: RequireUser,
    Path(filename): Path<String>,
    headers: HeaderMap,
) -> AppResult<Response> {
    serve_media(state, "diagrams", &filename, headers).await
}

async fn serve_media(
    state: AppState,
    kind: &str,
    filename: &str,
    headers: HeaderMap,
) -> AppResult<Response> {
    let default_mime = validate_media_filename(kind, filename)?;
    let expected_media_type = if kind == "audio" { "audio" } else { "image" };

    let row = sqlx::query(
        r#"
        SELECT storage_rel_path, mime_type, sha256_hex
        FROM media_assets
        WHERE filename = $1 AND media_type = $2
        "#,
    )
    .bind(filename)
    .bind(expected_media_type)
    .fetch_optional(&state.pool)
    .await?;

    let Some(row) = row else {
        return Err(AppError::NotFound("media asset not found".into()));
    };

    let rel_path: String = row.try_get("storage_rel_path")?;
    let mime_type: String = row
        .try_get::<String, _>("mime_type")
        .unwrap_or_else(|_| default_mime.to_string());
    let sha256_hex: String = row.try_get("sha256_hex")?;
    let etag = format!("\"{sha256_hex}\"");

    // ETag conditional request
    if let Some(inm) = headers
        .get(header::IF_NONE_MATCH)
        .and_then(|v| v.to_str().ok())
    {
        if inm.trim() == etag {
            return Ok((
                StatusCode::NOT_MODIFIED,
                [
                    (header::ETAG, etag),
                    (
                        header::CACHE_CONTROL,
                        "private, max-age=604800, immutable".to_string(),
                    ),
                ],
            )
                .into_response());
        }
    }

    let safe_path = resolve_safe_media_path(&state.config.media_root, &rel_path)?;
    let mut file = tokio::fs::File::open(&safe_path)
        .await
        .map_err(|_| AppError::NotFound("media file missing on disk".into()))?;
    let metadata = file
        .metadata()
        .await
        .map_err(|e| AppError::Internal(e.into()))?;
    let total_len = metadata.len();

    let range_opt = match headers.get(header::RANGE).and_then(|v| v.to_str().ok()) {
        Some(raw_range) => parse_range_header(raw_range, total_len)?,
        None => None,
    };

    let (status, body, content_len, content_range) = if let Some(range) = range_opt {
        file.seek(SeekFrom::Start(range.start))
            .await
            .map_err(|e| AppError::Internal(e.into()))?;
        let limited = file.take(range.len());
        let stream = ReaderStream::with_capacity(limited, 64 * 1024);
        (
            StatusCode::PARTIAL_CONTENT,
            Body::from_stream(stream),
            range.len(),
            Some(format!("bytes {}-{}/{}", range.start, range.end, total_len)),
        )
    } else {
        let stream = ReaderStream::with_capacity(file, 64 * 1024);
        (StatusCode::OK, Body::from_stream(stream), total_len, None)
    };

    let mut resp = Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, mime_type)
        .header(header::CONTENT_LENGTH, content_len.to_string())
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::ETAG, etag)
        .header(header::CACHE_CONTROL, "private, max-age=604800, immutable")
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff");

    if let Some(cr) = content_range {
        resp = resp.header(header::CONTENT_RANGE, cr);
    }

    resp.body(body).map_err(|e| AppError::Internal(e.into()))
}
