use crate::auth::oidc::generate_random_token;
use crate::auth::{AuthMethod, AuthUser};
use crate::config::Config;
use crate::error::{AppError, AppResult};
use chrono::{DateTime, Duration, Utc};
use sha2::{Digest, Sha256};
use sqlx::{PgPool, Row};
use uuid::Uuid;

pub fn hash_token(token: &str) -> Vec<u8> {
    Sha256::digest(token.as_bytes()).to_vec()
}

pub fn build_session_cookie(config: &Config, token: &str, max_age_secs: i64) -> String {
    let name = config.session_cookie_name();
    let secure = if config.cookie_secure { "; Secure" } else { "" };
    format!("{name}={token}; HttpOnly{secure}; SameSite=Lax; Path=/; Max-Age={max_age_secs}")
}

pub fn build_clear_session_cookie(config: &Config) -> String {
    build_session_cookie(config, "", 0)
}

pub fn extract_session_cookie(headers: &axum::http::HeaderMap, config: &Config) -> Option<String> {
    let target = config.session_cookie_name();
    for val in headers.get_all(axum::http::header::COOKIE) {
        let Ok(raw) = val.to_str() else { continue };
        for part in raw.split(';') {
            let trimmed = part.trim();
            if let Some((k, v)) = trimmed.split_once('=') {
                if k.trim() == target && !v.trim().is_empty() {
                    return Some(v.trim().to_string());
                }
            }
        }
    }
    None
}

#[derive(Debug, Clone)]
pub struct ConsumedOidcState {
    pub nonce: String,
    pub pkce_verifier: String,
    pub return_to: String,
}

pub async fn store_oidc_state(
    pool: &PgPool,
    state: &str,
    nonce: &str,
    pkce_verifier: &str,
    return_to: &str,
    ttl_minutes: i64,
) -> AppResult<()> {
    let state_hash = hash_token(state);
    let expires_at = Utc::now() + Duration::minutes(ttl_minutes);
    sqlx::query(
        r#"
        INSERT INTO oidc_auth_states (state_hash, nonce, pkce_verifier, return_to, expires_at)
        VALUES ($1, $2, $3, $4, $5)
        "#,
    )
    .bind(state_hash)
    .bind(nonce)
    .bind(pkce_verifier)
    .bind(return_to)
    .bind(expires_at)
    .execute(pool)
    .await?;
    Ok(())
}

/// Atomically consume a single-use OIDC state (fails on replay or expiry).
pub async fn consume_oidc_state(pool: &PgPool, state: &str) -> AppResult<ConsumedOidcState> {
    if state.trim().is_empty() {
        return Err(AppError::Unauthorized("missing OAuth state".into()));
    }
    let state_hash = hash_token(state);
    let row = sqlx::query(
        r#"
        UPDATE oidc_auth_states
        SET consumed_at = now()
        WHERE state_hash = $1 AND consumed_at IS NULL AND expires_at > now()
        RETURNING nonce, pkce_verifier, return_to
        "#,
    )
    .bind(state_hash)
    .fetch_optional(pool)
    .await?;

    let Some(row) = row else {
        return Err(AppError::Unauthorized(
            "invalid, expired, or already-used OAuth state".into(),
        ));
    };

    Ok(ConsumedOidcState {
        nonce: row.try_get("nonce")?,
        pkce_verifier: row.try_get("pkce_verifier")?,
        return_to: row.try_get("return_to")?,
    })
}

/// Strictly read-only lookup of an existing user by Zitadel `sub` (used on GET Bearer JWT requests).
pub async fn lookup_user_id_by_sub(pool: &PgPool, zitadel_sub: &str) -> AppResult<Option<Uuid>> {
    let id = sqlx::query_scalar::<_, Uuid>("SELECT id FROM users WHERE zitadel_sub = $1")
        .bind(zitadel_sub)
        .fetch_optional(pool)
        .await?;
    Ok(id)
}

pub async fn upsert_user(
    pool: &PgPool,
    zitadel_sub: &str,
    email: Option<&str>,
    display_name: Option<&str>,
    roles: &[String],
) -> AppResult<Uuid> {
    let row = sqlx::query(
        r#"
        INSERT INTO users (zitadel_sub, email, display_name, roles, last_login_at)
        VALUES ($1, $2, $3, $4, now())
        ON CONFLICT (zitadel_sub) DO UPDATE SET
            email = COALESCE(EXCLUDED.email, users.email),
            display_name = COALESCE(EXCLUDED.display_name, users.display_name),
            roles = CASE WHEN cardinality(EXCLUDED.roles) > 0 THEN EXCLUDED.roles ELSE users.roles END,
            last_login_at = now()
        RETURNING id
        "#,
    )
    .bind(zitadel_sub)
    .bind(email)
    .bind(display_name)
    .bind(roles)
    .fetch_one(pool)
    .await?;

    Ok(row.try_get("id")?)
}

/// Create a fresh rotated session (revoking any previous session token supplied).
pub async fn create_rotated_session(
    pool: &PgPool,
    user_id: Uuid,
    zitadel_sub: &str,
    roles: &[String],
    previous_token: Option<&str>,
    user_agent: Option<&str>,
    ttl_days: i64,
) -> AppResult<(String, DateTime<Utc>)> {
    if let Some(prev) = previous_token {
        let prev_hash = hash_token(prev);
        sqlx::query(
            "UPDATE sessions SET revoked_at = now() WHERE token_hash = $1 AND revoked_at IS NULL",
        )
        .bind(prev_hash)
        .execute(pool)
        .await?;
    }

    let raw_token = generate_random_token(32);
    let token_hash = hash_token(&raw_token);
    let ua_hash = user_agent.map(hash_token);
    let expires_at = Utc::now() + Duration::days(ttl_days);

    sqlx::query(
        r#"
        INSERT INTO sessions (token_hash, user_id, zitadel_sub, roles, expires_at, user_agent_hash)
        VALUES ($1, $2, $3, $4, $5, $6)
        "#,
    )
    .bind(token_hash)
    .bind(user_id)
    .bind(zitadel_sub)
    .bind(roles)
    .bind(expires_at)
    .bind(ua_hash)
    .execute(pool)
    .await?;

    Ok((raw_token, expires_at))
}

pub async fn lookup_session(pool: &PgPool, raw_token: &str) -> AppResult<Option<AuthUser>> {
    let token_hash = hash_token(raw_token);
    let row = sqlx::query(
        r#"
        SELECT s.id AS session_id, s.roles AS session_roles, s.zitadel_sub,
               u.id AS user_id, u.email, u.display_name
        FROM sessions s
        JOIN users u ON u.id = s.user_id
        WHERE s.token_hash = $1
          AND s.revoked_at IS NULL
          AND s.expires_at > now()
          AND s.last_seen_at > now() - interval '7 days'
        "#,
    )
    .bind(&token_hash)
    .fetch_optional(pool)
    .await?;

    let Some(row) = row else {
        return Ok(None);
    };

    let session_id: Uuid = row.try_get("session_id")?;

    Ok(Some(AuthUser {
        id: row.try_get("user_id")?,
        zitadel_sub: row.try_get("zitadel_sub")?,
        email: row.try_get("email")?,
        display_name: row.try_get("display_name")?,
        roles: row.try_get("session_roles")?,
        auth_method: Some(AuthMethod::Cookie),
        session_id: Some(session_id),
    }))
}

pub async fn touch_session(pool: &PgPool, session_id: Uuid) {
    let _ = sqlx::query("UPDATE sessions SET last_seen_at = now() WHERE id = $1")
        .bind(session_id)
        .execute(pool)
        .await;
}

pub async fn revoke_session(pool: &PgPool, raw_token: &str) -> AppResult<()> {
    let token_hash = hash_token(raw_token);
    sqlx::query(
        "UPDATE sessions SET revoked_at = now() WHERE token_hash = $1 AND revoked_at IS NULL",
    )
    .bind(token_hash)
    .execute(pool)
    .await?;
    Ok(())
}

/// Seed default vault milestones into `user_milestones` for this user idempotently.
pub async fn ensure_user_milestones(pool: &PgPool, user_id: Uuid) -> AppResult<()> {
    sqlx::query(
        r#"
        INSERT INTO user_milestones (user_id, milestone_key, title, target_label, due_date, sort_order)
        SELECT $1, milestone_key, title, target_label, due_date, sort_order
        FROM milestone_templates
        ON CONFLICT (user_id, milestone_key) DO NOTHING
        "#,
    )
    .bind(user_id)
    .execute(pool)
    .await?;
    Ok(())
}
