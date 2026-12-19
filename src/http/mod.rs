pub mod auth_routes;
pub mod content_routes;
pub mod gamification_routes;
pub mod health_routes;
pub mod media_routes;
pub mod security;
pub mod study_routes;
pub mod sync_routes;

use crate::AppState;
use axum::extract::DefaultBodyLimit;
use axum::http::{header, HeaderName, HeaderValue, Method};
use axum::middleware;
use axum::Router;
use tower_http::compression::CompressionLayer;
use tower_http::cors::{AllowOrigin, CorsLayer};
use tower_http::request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer};
use tower_http::trace::TraceLayer;

pub fn build_router(state: AppState) -> Router {
    let allowed_origins: Vec<HeaderValue> = state
        .config
        .allowed_origins
        .iter()
        .filter_map(|o| HeaderValue::from_str(o).ok())
        .collect();

    let cors = CorsLayer::new()
        .allow_origin(AllowOrigin::list(allowed_origins))
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([
            header::AUTHORIZATION,
            header::CONTENT_TYPE,
            header::RANGE,
            header::IF_NONE_MATCH,
            HeaderName::from_static("x-requested-with"),
            HeaderName::from_static("x-sync-token"),
            HeaderName::from_static("x-media-sha256"),
        ])
        .expose_headers([
            header::CONTENT_RANGE,
            header::ACCEPT_RANGES,
            header::ETAG,
            HeaderName::from_static("x-request-id"),
        ])
        .allow_credentials(true);

    let x_request_id = HeaderName::from_static("x-request-id");

    // Admin sync routes get dedicated higher body limits (checked inside handler too)
    let sync_router = sync_routes::router().layer(DefaultBodyLimit::max(64 * 1024 * 1024 + 1024));

    let api_router = Router::new()
        .merge(content_routes::router())
        .merge(study_routes::router())
        .merge(gamification_routes::router())
        .merge(media_routes::router())
        .merge(auth_routes::api_router())
        .merge(health_routes::api_router())
        .nest("/admin/sync", sync_router)
        .layer(DefaultBodyLimit::max(2 * 1024 * 1024));

    Router::new()
        .merge(health_routes::router())
        .nest("/auth", auth_routes::auth_router())
        .nest("/api", api_router)
        .layer(middleware::from_fn_with_state(
            state.clone(),
            security::security_headers_middleware,
        ))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            security::rate_limit_middleware,
        ))
        .layer(middleware::from_fn(security::metrics_middleware))
        .layer(cors)
        .layer(CompressionLayer::new())
        .layer(TraceLayer::new_for_http())
        .layer(PropagateRequestIdLayer::new(x_request_id.clone()))
        .layer(SetRequestIdLayer::new(x_request_id, MakeRequestUuid))
        .with_state(state)
}
