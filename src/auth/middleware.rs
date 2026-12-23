use crate::auth::session::{
    extract_session_cookie, lookup_session, lookup_user_id_by_sub, revoke_user_sessions,
    roles_denied, upsert_user,
};
use crate::auth::{verify_sync_token_ct, AuthMethod, AuthUser};
use crate::error::{AppError, AppResult};
use crate::http::auth_routes::{LEGAL_CONSENT_KEY, LEGAL_CONSENT_VERSION};
use crate::http::security::check_csrf;
use crate::AppState;
use axum::extract::{FromRequestParts, OriginalUri};
use axum::http::request::Parts;
use axum::http::{header, Method};
use sqlx::PgPool;
use uuid::Uuid;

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

        if path_requires_legal_consent(request_path_for_consent(parts))
            && !has_current_legal_consent(&state.pool, user.id).await?
        {
            return Err(AppError::Forbidden("legal consent required".into()));
        }

        Ok(RequireUser(user))
    }
}

/// The `/api` router is mounted with `Router::nest`, whose `StripPrefix` layer rewrites
/// `parts.uri` (e.g. `/api/study/...` becomes `/study/...`) before handlers/extractors run.
/// `OriginalUri` preserves the full request path so the consent gate cannot be bypassed.
fn request_path_for_consent(parts: &Parts) -> &str {
    parts
        .extensions
        .get::<OriginalUri>()
        .map(|original| original.0.path())
        .unwrap_or_else(|| parts.uri.path())
}

/// Account profile, consent and export routes stay reachable before consent is accepted so
/// existing users can read `/api/me`, accept via `/api/me/consent`, or exercise GDPR rights.
/// Non-API routes (e.g. `/auth/logout`, health, metrics) are outside the consent gate.
pub fn path_requires_legal_consent(path: &str) -> bool {
    if !path.starts_with("/api/") {
        return false;
    }
    if path == "/api/me"
        || path.starts_with("/api/me/consent")
        || path.starts_with("/api/me/export")
    {
        return false;
    }
    true
}

pub(crate) const HAS_CURRENT_LEGAL_CONSENT_SQL: &str = r#"
SELECT EXISTS(
    SELECT 1
    FROM user_consents
    WHERE user_id = $1 AND consent_key = $2 AND version = $3
)
"#;

/// True iff the user has accepted the current required legal consent version.
pub(crate) async fn has_current_legal_consent(pool: &PgPool, user_id: Uuid) -> AppResult<bool> {
    let accepted = sqlx::query_scalar::<_, bool>(HAS_CURRENT_LEGAL_CONSENT_SQL)
        .bind(user_id)
        .bind(LEGAL_CONSENT_KEY)
        .bind(LEGAL_CONSENT_VERSION)
        .fetch_one(pool)
        .await?;
    Ok(accepted)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legal_consent_gate_exempts_account_routes_and_non_api_paths() {
        for path in [
            "/api/me",
            "/api/me/consent",
            "/api/me/consent/extra",
            "/api/me/export",
            "/api/me/export/extra",
            "/auth/logout",
            "/auth/login",
            "/health",
            "/metrics",
            "/",
            "/api",
        ] {
            assert!(
                !path_requires_legal_consent(path),
                "{path} must remain reachable without legal consent"
            );
        }
    }

    #[test]
    fn legal_consent_gate_requires_consent_for_other_api_routes() {
        for path in [
            "/api/",
            "/api/dashboard",
            "/api/study/guided-today",
            "/api/study/sketches/chapter/01_Zellbiologie",
            "/api/media/audio/EP01_Test.mp3",
            "/api/me/",
            "/api/me/other",
        ] {
            assert!(
                path_requires_legal_consent(path),
                "{path} must require current legal consent"
            );
        }
    }

    #[test]
    fn consent_gate_uses_original_uri_when_axum_nest_strips_api_prefix() {
        let (mut parts, _) = axum::http::Request::builder()
            .uri("/api/study/guided-today")
            .body(())
            .unwrap()
            .into_parts();
        // Simulate axum's StripPrefix layer for Router::nest("/api", ...).
        parts.uri = axum::http::Uri::from_static("/study/guided-today");
        assert_eq!(
            request_path_for_consent(&parts),
            "/study/guided-today",
            "fallback uses the (stripped) URI when no OriginalUri extension exists"
        );
        assert!(
            !path_requires_legal_consent(request_path_for_consent(&parts)),
            "stripped path alone would bypass the /api consent gate"
        );
        parts
            .extensions
            .insert(OriginalUri(axum::http::Uri::from_static(
                "/api/study/guided-today",
            )));
        assert_eq!(request_path_for_consent(&parts), "/api/study/guided-today");
        assert!(path_requires_legal_consent(request_path_for_consent(
            &parts
        )));

        let (mut exempt_parts, _) = axum::http::Request::builder()
            .uri("/me/export")
            .body(())
            .unwrap()
            .into_parts();
        exempt_parts
            .extensions
            .insert(OriginalUri(axum::http::Uri::from_static("/api/me/export")));
        assert!(!path_requires_legal_consent(request_path_for_consent(
            &exempt_parts
        )));
    }

    #[test]
    fn consent_gate_runs_after_auth_and_role_checks_before_success() {
        let source = include_str!("middleware.rs");
        let start = source.find("async fn from_request_parts(").unwrap();
        let end = source.find("pub struct RequireAdminSync").unwrap();
        assert!(start < end);
        let extractor = &source[start..end];

        let role_check = extractor.rfind("roles_denied(").expect("role policy check");
        let consent_path = extractor
            .find("path_requires_legal_consent(")
            .expect("consent path gate");
        let consent_query = extractor
            .find("has_current_legal_consent(")
            .expect("consent lookup");
        let success = extractor
            .rfind("Ok(RequireUser(user))")
            .expect("successful extraction");
        assert!(
            role_check < consent_path && consent_path < consent_query && consent_query < success,
            "consent gate must run after auth/role checks and before Ok(RequireUser)"
        );
        assert!(extractor.contains("AppError::Forbidden(\"legal consent required\".into())"));
        assert!(HAS_CURRENT_LEGAL_CONSENT_SQL.contains("FROM user_consents"));
        assert!(HAS_CURRENT_LEGAL_CONSENT_SQL.contains("user_id = $1"));
        assert!(HAS_CURRENT_LEGAL_CONSENT_SQL.contains("consent_key = $2"));
        assert!(HAS_CURRENT_LEGAL_CONSENT_SQL.contains("version = $3"));
    }
}
