use crate::auth::RequireUser;
use crate::error::{AppError, AppResult};
use crate::media::validate_media_filename;
use crate::AppState;
use anyhow::anyhow;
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
        SELECT storage_rel_path, mime_type, sha256_hex, byte_size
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
    let byte_size: i64 = row.try_get("byte_size")?;
    let expected_total_length = u64::try_from(byte_size)
        .map_err(|_| AppError::Internal(anyhow!("media_assets.byte_size is negative")))?;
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
    // Defense-in-depth against truncation/corruption: the decrypted plaintext total must
    // match the authenticated media_assets metadata before any bytes are served.
    verify_media_total_length(&rel_path, expected_total_length, stream.total_length)?;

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

fn verify_media_total_length(rel_path: &str, expected: u64, actual: u64) -> AppResult<()> {
    if actual != expected {
        tracing::warn!(
            %rel_path,
            expected,
            actual,
            "media plaintext length does not match media_assets.byte_size; refusing to serve"
        );
        return Err(AppError::Internal(anyhow!(
            "media object length does not match media_assets metadata"
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn media_total_length_mismatch_fails_closed() {
        assert!(verify_media_total_length("audio/a.mp3", 100, 100).is_ok());
        assert!(verify_media_total_length("audio/a.mp3", 0, 0).is_ok());
        assert!(matches!(
            verify_media_total_length("audio/a.mp3", 100, 99),
            Err(AppError::Internal(_))
        ));
        assert!(matches!(
            verify_media_total_length("audio/a.mp3", 100, 101),
            Err(AppError::Internal(_))
        ));
        assert!(matches!(
            verify_media_total_length("audio/a.mp3", 100, 0),
            Err(AppError::Internal(_))
        ));
    }
}
