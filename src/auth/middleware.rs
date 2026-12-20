use crate::auth::session::{
    extract_session_cookie, lookup_session, lookup_user_id_by_sub, revoke_user_sessions,
    roles_denied, upsert_user,
};
use crate::auth::{verify_sync_token_ct, AuthMethod, AuthUser};
use crate::error::AppError;
use crate::http::security::check_csrf;
use crate::AppState;
use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use axum::http::{header, Method};

/// Authenticated learner (cookie BFF OR Capacitor Bearer JWT).
/// Enforces:
/// 1. Valid session or verified asymmetric JWT (`iss`, `aud`, `exp`, `nbf`, `sub`).
/// 2. Strict per-project role isolation when `config.require_project_role == true`.
/// 3. CSRF Origin/Referer + `X-Requested-With` guard on all cookie-authenticated mutations.
#[derive(Debug, Clone)]
pub struct RequireUser(pub AuthUser);

impl FromRequestParts<AppState> for RequireUser {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let auth_header = parts
            .headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok());

        let user = if let Some(raw_auth) = auth_header {
            let Some(bearer) = raw_auth
                .strip_prefix("Bearer ")
                .or_else(|| raw_auth.strip_prefix("bearer "))
            else {
                return Err(AppError::Unauthorized(
                    "invalid Authorization scheme".into(),
                ));
            };
            let token = bearer.trim();
            if token.is_empty() {
                return Err(AppError::Unauthorized("empty bearer token".into()));
            }
            let auds = state.oidc.bearer_audiences();
            let claims = state.oidc.verify_jwt(token, &auds, None).await?;
            let denied = roles_denied(
                state.config.require_project_role,
                &claims.roles,
                &state.config.required_roles,
            );

            // Read-only GET requests must NEVER write user/content rows to DB (#31/#76 item #7);
            // bearer tokens are stateless and carry no session to touch. A role-denied GET is
            // rejected before any DB access, so it stays read-only too; authoritative roles and
            // session revocation are applied on OIDC callback or mutating bearer requests.
            let user_id = if is_mutating_method(&parts.method) {
                // Persist current authoritative roles before enforcing policy; a denied
                // mutating token also revokes every active session (including cookie BFF).
                let user_id = upsert_user(
                    &state.pool,
                    &claims.sub,
                    claims.email.as_deref(),
                    claims.display_name.as_deref(),
                    &claims.roles,
                )
                .await?;
                if denied {
                    revoke_user_sessions(&state.pool, user_id).await?;
                    return Err(AppError::Forbidden("missing required project role".into()));
                }
                user_id
            } else {
                if denied {
                    return Err(AppError::Forbidden("missing required project role".into()));
                }
                lookup_user_id_by_sub(&state.pool, &claims.sub)
                    .await?
                    .unwrap_or_else(uuid::Uuid::nil)
            };

            AuthUser {
                id: user_id,
                zitadel_sub: claims.sub,
                email: claims.email,
                display_name: claims.display_name,
                roles: claims.roles,
                auth_method: Some(AuthMethod::BearerJwt),
                session_id: None,
            }
        } else {
            let Some(cookie_token) = extract_session_cookie(&parts.headers, &state.config) else {
                return Err(AppError::Unauthorized("authentication required".into()));
            };
            let Some((user, last_seen_at)) = lookup_session(&state.pool, &cookie_token).await?
            else {
                return Err(AppError::Unauthorized("invalid or expired session".into()));
            };

            // CSRF guard on ALL mutating cookie-authenticated requests.
            // Sessions enforce a 7d sliding idle TTL and a 14d absolute TTL in `lookup_session`.
            // GET endpoints perform no user/content DB writes; the only DB write on reads is
            // the throttled session-activity touch (≤1 per 5 minutes per session, scheduled off
            // the request path) so active readers never expire.
            if is_mutating_method(&parts.method) {
                check_csrf(&parts.headers, &state.config)?;
            }
            if let Some(sid) = user.session_id {
                if crate::auth::session::session_needs_touch(last_seen_at, chrono::Utc::now()) {
                    let pool = state.pool.clone();
                    tokio::spawn(async move {
                        crate::auth::session::touch_session(&pool, sid).await;
                    });
                }
            }

            // `lookup_session` selects current authoritative `users.roles`, so a role
            // revocation persisted by OIDC callback/bearer upsert applies immediately.
            if roles_denied(
                state.config.require_project_role,
                &user.roles,
                &state.config.required_roles,
            ) {
                return Err(AppError::Forbidden("missing required project role".into()));
            }

            user
        };

        Ok(RequireUser(user))
    }
}

/// Separate admin sync auth extractor: ONLY accepts `SYNC_ADMIN_TOKEN`
/// via `Authorization: Bearer <token>` or `X-Sync-Token`, compared constant-time.
/// Cookie sessions are NEVER accepted.
#[derive(Debug, Clone, Copy)]
pub struct RequireAdminSync;

impl FromRequestParts<AppState> for RequireAdminSync {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let presented = parts
            .headers
            .get("x-sync-token")
            .and_then(|v| v.to_str().ok())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .or_else(|| {
                parts
                    .headers
                    .get(header::AUTHORIZATION)
                    .and_then(|v| v.to_str().ok())
                    .and_then(|v| {
                        v.strip_prefix("Bearer ")
                            .or_else(|| v.strip_prefix("bearer "))
                    })
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
            });

        let Some(token) = presented else {
            return Err(AppError::Unauthorized("sync token required".into()));
        };

        if !verify_sync_token_ct(token, &state.config.sync_admin_token) {
            return Err(AppError::Unauthorized("invalid sync token".into()));
        }

        Ok(RequireAdminSync)
    }
}

pub fn is_mutating_method(method: &Method) -> bool {
    matches!(
        *method,
        Method::POST | Method::PUT | Method::PATCH | Method::DELETE
    )
}
