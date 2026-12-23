use crate::auth::oidc::generate_random_token;
use crate::auth::{has_required_role, AuthMethod, AuthUser};
use crate::config::Config;
use crate::error::{AppError, AppResult};
use chrono::{DateTime, Duration, Utc};
use sha2::{Digest, Sha256};
use sqlx::{PgPool, Row};
use subtle::ConstantTimeEq;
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

pub fn build_oidc_state_cookie(config: &Config, value: &str, max_age_secs: i64) -> String {
    let name = config.oidc_state_cookie_name();
    let secure = if config.cookie_secure { "; Secure" } else { "" };
    // `__Host-` prefix requires Path=/ and no Domain attribute per RFC 6265bis.
    format!("{name}={value}; HttpOnly{secure}; SameSite=Lax; Path=/; Max-Age={max_age_secs}")
}

pub fn build_clear_oidc_state_cookie(config: &Config) -> String {
    build_oidc_state_cookie(config, "", 0)
}

pub fn extract_named_cookie(headers: &axum::http::HeaderMap, target: &str) -> Option<String> {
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

pub fn extract_oidc_state_cookie(
    headers: &axum::http::HeaderMap,
    config: &Config,
) -> Option<String> {
    extract_named_cookie(headers, config.oidc_state_cookie_name())
}

pub fn extract_session_cookie(headers: &axum::http::HeaderMap, config: &Config) -> Option<String> {
    extract_named_cookie(headers, config.session_cookie_name())
}

#[derive(Debug, Clone)]
pub struct ConsumedOidcState {
    pub nonce: String,
    pub pkce_verifier: String,
    pub return_to: String,
    pub browser_binding_hash: Option<Vec<u8>>,
}

const STORE_OIDC_STATE_SQL: &str = r#"
        INSERT INTO oidc_auth_states (state_hash, nonce, pkce_verifier, return_to, browser_binding_hash, expires_at)
        VALUES ($1, $2, $3, $4, $5, $6)
        "#;
const PEEK_OIDC_STATE_SQL: &str = r#"
        SELECT browser_binding_hash
        FROM oidc_auth_states
        WHERE state_hash = $1 AND consumed_at IS NULL AND expires_at > now()
        "#;
const CONSUME_OIDC_STATE_SQL: &str = r#"
        UPDATE oidc_auth_states
        SET consumed_at = now()
        WHERE state_hash = $1
          AND browser_binding_hash = $2
          AND consumed_at IS NULL
          AND expires_at > now()
        RETURNING nonce, pkce_verifier, return_to, browser_binding_hash
        "#;

pub async fn store_oidc_state(
    pool: &PgPool,
    state: &str,
    nonce: &str,
    pkce_verifier: &str,
    return_to: &str,
    browser_binding: &str,
    ttl_minutes: i64,
) -> AppResult<()> {
    let state_hash = hash_token(state);
    let browser_binding_hash = hash_token(browser_binding);
    let expires_at = Utc::now() + Duration::minutes(ttl_minutes);
    sqlx::query(STORE_OIDC_STATE_SQL)
        .bind(state_hash)
        .bind(nonce)
        .bind(pkce_verifier)
        .bind(return_to)
        .bind(browser_binding_hash)
        .bind(expires_at)
        .execute(pool)
        .await?;
    Ok(())
}

/// Verify browser-binding cookie hash BEFORE atomically consuming a single-use OIDC state,
/// preventing forged cross-browser callbacks from burning a victim's legitimate login state.
pub async fn consume_oidc_state_bound(
    pool: &PgPool,
    state: &str,
    presented_binding: &str,
) -> AppResult<ConsumedOidcState> {
    if state.trim().is_empty() {
        return Err(AppError::Unauthorized("missing OAuth state".into()));
    }
    if presented_binding.trim().is_empty() {
        return Err(AppError::Unauthorized(
            "missing OIDC state binding cookie".into(),
        ));
    }

    let state_hash = hash_token(state);
    let presented_hash = hash_token(presented_binding);

    let peek = sqlx::query(PEEK_OIDC_STATE_SQL)
        .bind(&state_hash)
        .fetch_optional(pool)
        .await?;

    let Some(peek_row) = peek else {
        return Err(AppError::Unauthorized(
            "invalid, expired, or already-used OAuth state".into(),
        ));
    };

    let expected_hash: Option<Vec<u8>> = peek_row.try_get("browser_binding_hash")?;
    let Some(expected_hash) = expected_hash else {
        return Err(AppError::Unauthorized("missing OIDC state binding".into()));
    };

    let binding_ok: bool = presented_hash.ct_eq(&expected_hash).into();
    if !binding_ok {
        return Err(AppError::Unauthorized("OIDC state binding mismatch".into()));
    }

    let row = sqlx::query(CONSUME_OIDC_STATE_SQL)
        .bind(&state_hash)
        .bind(&presented_hash)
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
        browser_binding_hash: row.try_get("browser_binding_hash")?,
    })
}

/// True when the configured project-role policy rejects the given authoritative role set.
/// A denied login/token must revoke all active sessions for the user so role revocation
/// cannot be bypassed by an existing cookie session surviving until idle/absolute expiry.
pub fn roles_denied(
    require_project_role: bool,
    roles: &[String],
    required_roles: &[String],
) -> bool {
    require_project_role && !has_required_role(roles, required_roles)
}

/// Read-only lookup of an existing user by Zitadel `sub` (used on GET Bearer JWT requests).
/// Bearer GETs are stateless and perform no DB writes; cookie GETs only schedule the throttled
/// session-activity touch (`touch_session`, ≤1 write per 5 minutes).
pub async fn lookup_user_id_by_sub(pool: &PgPool, zitadel_sub: &str) -> AppResult<Option<Uuid>> {
    let id = sqlx::query_scalar::<_, Uuid>("SELECT id FROM users WHERE zitadel_sub = $1")
        .bind(zitadel_sub)
        .fetch_optional(pool)
        .await?;
    Ok(id)
}

/// Authoritative role overwrite: every login/upsert replaces `users.roles` with the fresh
/// Zitadel project roles, including an empty set, so revoked roles are never retained.
const UPSERT_USER_SQL: &str = r#"
        INSERT INTO users (zitadel_sub, email, display_name, roles, last_login_at)
        VALUES ($1, $2, $3, $4, now())
        ON CONFLICT (zitadel_sub) DO UPDATE SET
            email = COALESCE(EXCLUDED.email, users.email),
            display_name = COALESCE(EXCLUDED.display_name, users.display_name),
            roles = EXCLUDED.roles,
            last_login_at = now()
        RETURNING id
        "#;

/// Insert or update a user, always overwriting `roles` with the authoritative role set
/// from the fresh OIDC login/token (an empty set clears previously granted roles).
pub async fn upsert_user(
    pool: &PgPool,
    zitadel_sub: &str,
    email: Option<&str>,
    display_name: Option<&str>,
    roles: &[String],
) -> AppResult<Uuid> {
    let row = sqlx::query(UPSERT_USER_SQL)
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

/// Look up a valid cookie session and return the authenticated user plus its `last_seen_at`
/// timestamp (used by the middleware to skip scheduling no-op activity touches).
pub async fn lookup_session(
    pool: &PgPool,
    raw_token: &str,
) -> AppResult<Option<(AuthUser, DateTime<Utc>)>> {
    let token_hash = hash_token(raw_token);
    let row = sqlx::query(
        r#"
        SELECT s.id AS session_id, u.roles AS user_roles, s.zitadel_sub,
               u.id AS user_id, u.email, u.display_name, s.last_seen_at
        FROM sessions s
        JOIN users u ON u.id = s.user_id
        WHERE s.token_hash = $1
          AND s.revoked_at IS NULL
          AND s.expires_at > now()
          AND s.created_at > now() - interval '14 days'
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
    let last_seen_at: DateTime<Utc> = row.try_get("last_seen_at")?;

    Ok(Some((
        AuthUser {
            id: row.try_get("user_id")?,
            zitadel_sub: row.try_get("zitadel_sub")?,
            email: row.try_get("email")?,
            display_name: row.try_get("display_name")?,
            // Always reflect current authoritative roles from `users` so role revocations apply immediately.
            roles: row.try_get("user_roles")?,
            auth_method: Some(AuthMethod::Cookie),
            session_id: Some(session_id),
        },
        last_seen_at,
    )))
}

/// Sliding-session activity touch interval; mirrors the SQL predicate in `touch_session`.
pub const SESSION_TOUCH_INTERVAL_MINUTES: i64 = 5;

/// True when `last_seen_at` is older than the 5-minute throttle window (matching the SQL
/// predicate `last_seen_at < now() - interval '5 minutes'`). Lets the middleware avoid
/// spawning a background query for a touch that would be a no-op.
pub fn session_needs_touch(last_seen_at: DateTime<Utc>, now: DateTime<Utc>) -> bool {
    last_seen_at + Duration::minutes(SESSION_TOUCH_INTERVAL_MINUTES) < now
}

/// Throttled sliding-TTL refresh: at most one write per session every 5 minutes.
/// The middleware calls this from a spawned task off the request path when
/// `session_needs_touch` is true, so cookie GETs never block on this DB write.
pub async fn touch_session(pool: &PgPool, session_id: Uuid) {
    let _ = sqlx::query(
        "UPDATE sessions SET last_seen_at = now() \
         WHERE id = $1 AND last_seen_at < now() - interval '5 minutes'",
    )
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

/// Revoke every still-active session for a user. Used when fresh authoritative roles fail
/// the project-role policy, so existing cookie sessions cannot outlive role revocation.
const REVOKE_USER_SESSIONS_SQL: &str =
    "UPDATE sessions SET revoked_at = now() WHERE user_id = $1 AND revoked_at IS NULL";

pub async fn revoke_user_sessions(pool: &PgPool, user_id: Uuid) -> AppResult<()> {
    sqlx::query(REVOKE_USER_SESSIONS_SQL)
        .bind(user_id)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_touch_predicate_matches_five_minute_threshold() {
        let now = Utc::now();
        assert!(!session_needs_touch(now, now));
        assert!(!session_needs_touch(now - Duration::minutes(5), now));
        assert!(!session_needs_touch(
            now - Duration::minutes(4) - Duration::seconds(59),
            now
        ));
        assert!(session_needs_touch(
            now - Duration::minutes(5) - Duration::seconds(1),
            now
        ));
        // Future timestamps (clock skew) never trigger a write.
        assert!(!session_needs_touch(now + Duration::minutes(1), now));
    }

    #[test]
    fn roles_denied_requires_required_role_only_when_policy_enforced() {
        let required = vec![
            "passerelle:user".to_string(),
            "passerelle:admin".to_string(),
        ];
        assert!(roles_denied(true, &[], &required));
        assert!(roles_denied(true, &["passerelle:guest".into()], &required));
        assert!(roles_denied(true, &["admin".into()], &required));
        assert!(!roles_denied(true, &["passerelle:user".into()], &required));
        assert!(!roles_denied(false, &[], &required));
    }

    #[test]
    fn upsert_user_sql_overwrites_roles_authoritatively() {
        assert!(UPSERT_USER_SQL.contains("roles = EXCLUDED.roles"));
        assert!(!UPSERT_USER_SQL.contains("cardinality(EXCLUDED.roles)"));
        assert!(!UPSERT_USER_SQL.contains("ELSE users.roles"));
    }

    #[test]
    fn revoke_user_sessions_sql_targets_only_active_sessions_for_user() {
        assert_eq!(
            REVOKE_USER_SESSIONS_SQL,
            "UPDATE sessions SET revoked_at = now() WHERE user_id = $1 AND revoked_at IS NULL"
        );
    }

    #[test]
    fn oidc_state_sql_binds_browser_cookie_and_enforces_single_use() {
        assert!(STORE_OIDC_STATE_SQL.contains("browser_binding_hash"));
        assert!(PEEK_OIDC_STATE_SQL.contains("SELECT browser_binding_hash"));
        assert!(PEEK_OIDC_STATE_SQL.contains("state_hash = $1"));
        assert!(PEEK_OIDC_STATE_SQL.contains("consumed_at IS NULL"));
        assert!(PEEK_OIDC_STATE_SQL.contains("expires_at > now()"));
        assert!(CONSUME_OIDC_STATE_SQL.contains("SET consumed_at = now()"));
        assert!(CONSUME_OIDC_STATE_SQL.contains("state_hash = $1"));
        assert!(CONSUME_OIDC_STATE_SQL.contains("browser_binding_hash = $2"));
        assert!(CONSUME_OIDC_STATE_SQL.contains("consumed_at IS NULL"));
        assert!(CONSUME_OIDC_STATE_SQL.contains("expires_at > now()"));
        assert!(CONSUME_OIDC_STATE_SQL
            .contains("RETURNING nonce, pkce_verifier, return_to, browser_binding_hash"));
    }
}
