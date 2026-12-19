use crate::auth::RequireUser;
use crate::error::{AppError, AppResult};
use crate::media::validate_media_filename;
use crate::AppState;
use axum::extract::{Path, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use sqlx::Row;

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

    let range_hdr = headers.get(header::RANGE).and_then(|v| v.to_str().ok());
    let stream = state.media_store.get_object(&rel_path, range_hdr).await?;

    let status = if stream.is_partial {
        StatusCode::PARTIAL_CONTENT
    } else {
        StatusCode::OK
    };

    let mut resp = Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, mime_type)
        .header(header::CONTENT_LENGTH, stream.content_length.to_string())
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::ETAG, etag)
        .header(header::CACHE_CONTROL, "private, max-age=604800, immutable")
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff");

    if let Some(cr) = stream.content_range {
        resp = resp.header(header::CONTENT_RANGE, cr);
    }

    resp.body(stream.body)
        .map_err(|e| AppError::Internal(e.into()))
}
