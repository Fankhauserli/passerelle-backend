pub mod auth;
pub mod cache;
pub mod config;
pub mod content;
pub mod db;
pub mod error;
pub mod http;
pub mod media;
pub mod search;
pub mod study;

use auth::OidcService;
use cache::ValkeyCache;
use config::Config;
use http::security::RateLimiter;
use media::MediaStore;
use metrics_exporter_prometheus::PrometheusHandle;
use search::OpenSearchClient;
use sqlx::PgPool;
use std::sync::Arc;

#[derive(Clone)]
pub struct AppState {
    pub config: Arc<Config>,
    pub pool: PgPool,
    pub oidc: Arc<OidcService>,
    pub opensearch: Option<Arc<OpenSearchClient>>,
    pub media_store: Arc<dyn MediaStore>,
    pub cache: Option<Arc<ValkeyCache>>,
    pub rate_limiter: RateLimiter,
    pub metrics_handle: PrometheusHandle,
}

pub fn build_app(state: AppState) -> axum::Router {
    http::build_router(state)
}
