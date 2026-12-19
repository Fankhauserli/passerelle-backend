use metrics_exporter_prometheus::PrometheusBuilder;
use passerelle_backend::auth::OidcService;
use passerelle_backend::config::Config;
use passerelle_backend::db::{connect_pool, prune_expired_auth_rows, run_migrations};
use passerelle_backend::http::security::RateLimiter;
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
    let pool = connect_pool(&config.db_conn_string).await?;
    run_migrations(&pool).await?;

    // Ensure media root subdirectories exist when writable
    let _ = tokio::fs::create_dir_all(config.media_root.join("audio")).await;
    let _ = tokio::fs::create_dir_all(config.media_root.join("diagrams")).await;

    let metrics_handle = PrometheusBuilder::new()
        .install_recorder()
        .map_err(|e| anyhow::anyhow!("failed to install prometheus recorder: {e}"))?;

    let oidc = Arc::new(OidcService::new(config.clone()));
    let state = AppState {
        config: config.clone(),
        pool: pool.clone(),
        oidc,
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

    let app = build_app(state);
    let addr = SocketAddr::from(([0, 0, 0, 0], config.port));
    tracing::info!(%addr, "passerelle-backend listening");

    let listener = TcpListener::bind(addr).await?;
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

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
