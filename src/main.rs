use metrics_exporter_prometheus::PrometheusBuilder;
use passerelle_backend::auth::OidcService;
use passerelle_backend::cache::ValkeyCache;
use passerelle_backend::config::Config;
use passerelle_backend::db::{connect_pool, prune_expired_auth_rows, run_migrations};
use passerelle_backend::http::health_routes::metrics_router;
use passerelle_backend::http::security::RateLimiter;
use passerelle_backend::media::{
    EncryptedMediaStore, LocalMediaStore, MediaStore, S3Config, S3MediaStore,
};
use passerelle_backend::search::opensearch::{OpenSearchClient, OpenSearchConfig};
use passerelle_backend::{build_app, AppState};
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("info,passerelle_backend=debug")),
        )
        .json()
        .init();

    let config = Arc::new(Config::from_env()?);
    config.validate()?;
    let pool = connect_pool(&config.db_conn_string).await?;
    run_migrations(&pool).await?;

    // Ensure local media root subdirectories exist when running without S3
    if config.s3_endpoint.is_none() {
        let _ = tokio::fs::create_dir_all(config.media_root.join("audio")).await;
        let _ = tokio::fs::create_dir_all(config.media_root.join("diagrams")).await;
    }

    let base_media_store: Arc<dyn MediaStore> = match (
        config.s3_endpoint.as_ref(),
        config.s3_bucket.as_ref(),
        config.s3_access_key_id.as_ref(),
        config.s3_secret_access_key.as_ref(),
    ) {
        (Some(endpoint), Some(bucket), Some(ak), Some(sk)) => {
            let s3 = S3MediaStore::new(S3Config {
                endpoint: endpoint.clone(),
                bucket: bucket.clone(),
                region: config.s3_region.clone(),
                access_key_id: ak.clone(),
                secret_access_key: sk.clone(),
                force_path_style: config.s3_force_path_style,
            })?;
            tracing::info!(%endpoint, %bucket, "SeaweedFS S3 MediaStore enabled");
            Arc::new(s3)
        }
        _ => {
            tracing::info!(root = %config.media_root.display(), "using local filesystem MediaStore");
            Arc::new(LocalMediaStore::new(config.media_root.clone()))
        }
    };

    // All media reads/writes go through this store; with S3 the key is mandatory
    // (enforced by Config::validate) so objects are always encrypted at rest.
    let media_store: Arc<dyn MediaStore> = match config.media_encryption_key {
        Some(key) => {
            let encrypted = EncryptedMediaStore::new(base_media_store, key);
            tracing::info!(
                backend = encrypted.backend_name(),
                "chunked AEAD (PSL2 v2) media encryption at rest enabled"
            );
            Arc::new(encrypted)
        }
        None => {
            tracing::warn!(
                "MEDIA_ENCRYPTION_KEY unset and S3 not configured; local media stays plaintext"
            );
            base_media_store
        }
    };

    let cache = ValkeyCache::connect_optional(
        config.valkey_url.as_deref(),
        config.valkey_addrs.as_deref(),
        config.valkey_password.as_deref(),
    )
    .await
    .map(Arc::new);

    let metrics_handle = PrometheusBuilder::new()
        .install_recorder()
        .map_err(|e| anyhow::anyhow!("failed to install prometheus recorder: {e}"))?;

    let oidc = Arc::new(OidcService::new(config.clone()));
    let opensearch = match config.opensearch_url.as_ref() {
        Some(url) => match OpenSearchClient::new(OpenSearchConfig {
            url: url.clone(),
            username: config.opensearch_username.clone(),
            password: config.opensearch_password.clone(),
            ca_cert_path: config.opensearch_ca_cert.clone(),
        }) {
            Ok(client) => {
                tracing::info!(%url, "OpenSearch client initialized with strict TLS");
                Some(Arc::new(client))
            }
            Err(e) => {
                tracing::warn!(error = %e, "OpenSearch init failed; falling back to PostgreSQL FTS");
                None
            }
        },
        None => {
            tracing::info!("OPENSEARCH_URL unset; using PostgreSQL FTS");
            None
        }
    };

    let state = AppState {
        config: config.clone(),
        pool: pool.clone(),
        oidc,
        opensearch,
        media_store,
        cache,
        rate_limiter: RateLimiter::new(),
        metrics_handle,
    };

    // Background pruning of expired OIDC states & sessions
    let prune_pool = pool.clone();
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(900));
        loop {
            interval.tick().await;
            match prune_expired_auth_rows(&prune_pool).await {
                Ok((states, sessions)) => {
                    if states > 0 || sessions > 0 {
                        tracing::info!(states, sessions, "pruned expired auth rows");
                    }
                }
                Err(e) => tracing::warn!(error = %e, "failed pruning expired auth rows"),
            }
        }
    });

    // Dedicated internal metrics listener (separate from public app port)
    let metrics_addr = SocketAddr::from(([0, 0, 0, 0], config.metrics_port));
    let metrics_listener = TcpListener::bind(metrics_addr).await?;
    let metrics_app = metrics_router(state.clone());
    tracing::info!(%metrics_addr, "internal metrics listener started");
    let metrics_task = tokio::spawn(async move {
        let _ = axum::serve(metrics_listener, metrics_app)
            .with_graceful_shutdown(shutdown_signal())
            .await;
    });

    let app = build_app(state);
    let addr = SocketAddr::from(([0, 0, 0, 0], config.port));
    tracing::info!(%addr, "passerelle-backend listening");

    let listener = TcpListener::bind(addr).await?;
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await?;

    let _ = metrics_task.await;
    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        tokio::signal::ctrl_c()
            .await
            .expect("failed to install Ctrl+C handler");
    };

    #[cfg(unix)]
    let terminate = async {
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("failed to install SIGTERM handler")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
    tracing::info!("shutdown signal received");
}
