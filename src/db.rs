use anyhow::{Context, Result};
use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;
use std::time::Duration;

pub async fn connect_pool(conn_string: &str) -> Result<PgPool> {
    PgPoolOptions::new()
        .max_connections(16)
        .min_connections(1)
        .acquire_timeout(Duration::from_secs(10))
        .idle_timeout(Duration::from_secs(300))
        .connect(conn_string)
        .await
        .context("failed to connect to PostgreSQL database")
}

pub async fn run_migrations(pool: &PgPool) -> Result<()> {
    sqlx::migrate!("./migrations")
        .run(pool)
        .await
        .context("failed to run embedded database migrations")
}

pub async fn prune_expired_auth_rows(pool: &PgPool) -> Result<(u64, u64)> {
    let states =
        sqlx::query("DELETE FROM oidc_auth_states WHERE expires_at < now() - interval '1 hour'")
            .execute(pool)
            .await?
            .rows_affected();

    let sessions = sqlx::query(
        "DELETE FROM sessions WHERE expires_at < now() OR (revoked_at IS NOT NULL AND revoked_at < now() - interval '1 day')",
    )
    .execute(pool)
    .await?
    .rows_affected();

    Ok((states, sessions))
}
