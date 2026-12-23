use crate::auth::oidc::{generate_random_token, pkce_s256_challenge, sanitize_return_to};
use crate::auth::session::{
    build_clear_oidc_state_cookie, build_clear_session_cookie, build_oidc_state_cookie,
    build_session_cookie, consume_oidc_state_bound, create_rotated_session, ensure_user_milestones,
    extract_oidc_state_cookie, extract_session_cookie, revoke_session, revoke_user_sessions,
    roles_denied, store_oidc_state, upsert_user,
};
use crate::auth::RequireUser;
use crate::error::{AppError, AppResult};
use crate::AppState;
use axum::extract::{Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::Row;

pub fn auth_router() -> Router<AppState> {
    Router::new()
        .route("/login", get(login))
        .route("/callback", get(callback))
        .route("/logout", post(logout))
}

pub fn api_router() -> Router<AppState> {
    Router::new().route("/me", get(get_me).patch(patch_me))
}

#[derive(Debug, Deserialize)]
struct LoginQuery {
    return_to: Option<String>,
}

async fn login(
    State(state): State<AppState>,
    Query(query): Query<LoginQuery>,
) -> AppResult<Response> {
    let return_to = sanitize_return_to(query.return_to.as_deref());
    let oauth_state = generate_random_token(32);
    let nonce = generate_random_token(32);
    let pkce_verifier = generate_random_token(48);
    let browser_binding = generate_random_token(32);
    let challenge = pkce_s256_challenge(&pkce_verifier);

    store_oidc_state(
        &state.pool,
        &oauth_state,
        &nonce,
        &pkce_verifier,
        &return_to,
        &browser_binding,
        state.config.oidc_state_ttl_minutes,
    )
    .await?;

    let auth_url = state
        .oidc
        .build_authorization_url(&oauth_state, &nonce, &challenge)
        .await?;

    let state_cookie = build_oidc_state_cookie(
        &state.config,
        &browser_binding,
        state.config.oidc_state_ttl_minutes * 60,
    );

    // Return HTTP 302 Found per API_CONTRACT.md with browser-bound OIDC state cookie.
    let mut resp = (StatusCode::FOUND, [(header::LOCATION, auth_url)]).into_response();
    if let Ok(val) = state_cookie.parse() {
        resp.headers_mut().append(header::SET_COOKIE, val);
    }
    Ok(resp)
}

#[derive(Debug, Deserialize)]
struct CallbackQuery {
    code: Option<String>,
    state: Option<String>,
    error: Option<String>,
}

async fn callback(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<CallbackQuery>,
) -> AppResult<Response> {
    if let Some(err) = query.error {
        tracing::warn!(oidc_error = %err, "OIDC provider returned error");
        return Err(AppError::Unauthorized(
            "authentication cancelled or failed".into(),
        ));
    }

    let oauth_state = query
        .state
        .as_deref()
        .ok_or_else(|| AppError::Unauthorized("missing OAuth state".into()))?;
    let code = query
        .code
        .as_deref()
        .ok_or_else(|| AppError::Unauthorized("missing authorization code".into()))?;

    // Verify browser-binding cookie is present and matches BEFORE consuming the state row
    // so a forged cross-browser callback cannot DoS a victim's legitimate login flow.
    let presented_binding = extract_oidc_state_cookie(&headers, &state.config)
        .ok_or_else(|| AppError::Unauthorized("missing OIDC state binding cookie".into()))?;
    let consumed = consume_oidc_state_bound(&state.pool, oauth_state, &presented_binding).await?;

    let tokens = state
        .oidc
        .exchange_code(code, &consumed.pkce_verifier)
        .await?;

    let id_token = tokens
        .id_token
        .as_deref()
        .ok_or_else(|| AppError::Unauthorized("missing id_token from provider".into()))?;

    let id_audiences = vec![state.config.oidc_client_id.clone()];
    let mut claims = state
        .oidc
        .verify_jwt(id_token, &id_audiences, Some(&consumed.nonce))
        .await?;

    // Zitadel sometimes carries project roles in access_token if not asserted in id_token
    if claims.roles.is_empty() {
        let access_auds = state.oidc.bearer_audiences();
        if let Ok(access_claims) = state
            .oidc
            .verify_jwt(&tokens.access_token, &access_auds, None)
            .await
        {
            if access_claims.sub == claims.sub && !access_claims.roles.is_empty() {
                claims.roles = access_claims.roles;
            }
        }
    }

    // Persist fresh authoritative roles BEFORE authorization: a login whose project roles
    // were revoked must overwrite `users.roles` (including clearing them) and invalidate
    // every existing session, instead of being rejected while old roles stay in place.
    let user_id = upsert_user(
        &state.pool,
        &claims.sub,
        claims.email.as_deref(),
        claims.display_name.as_deref(),
        &claims.roles,
    )
    .await?;

    if roles_denied(
        state.config.require_project_role,
        &claims.roles,
        &state.config.required_roles,
    ) {
        revoke_user_sessions(&state.pool, user_id).await?;
        tracing::warn!(
            user_id = %user_id,
            "login denied by project role policy; revoked all active sessions"
        );
        return Err(AppError::Forbidden(
            "account lacks required Passerelle project role".into(),
        ));
    }

    ensure_user_milestones(&state.pool, user_id).await?;

    let previous_token = extract_session_cookie(&headers, &state.config);
    let user_agent = headers
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok());

    let (raw_session, _exp) = create_rotated_session(
        &state.pool,
        user_id,
        &claims.sub,
        &claims.roles,
        previous_token.as_deref(),
        user_agent,
        state.config.session_ttl_days,
    )
    .await?;

    let cookie = build_session_cookie(
        &state.config,
        &raw_session,
        state.config.session_ttl_days * 86_400,
    );
    let safe_return = sanitize_return_to(Some(&consumed.return_to));
    let redirect_target = format!("{}{}", state.config.frontend_origin, safe_return);

    let clear_state_cookie = build_clear_oidc_state_cookie(&state.config);
    let mut resp = (StatusCode::FOUND, [(header::LOCATION, redirect_target)]).into_response();
    if let Ok(val) = cookie.parse() {
        resp.headers_mut().append(header::SET_COOKIE, val);
    }
    if let Ok(val) = clear_state_cookie.parse() {
        resp.headers_mut().append(header::SET_COOKIE, val);
    }
    Ok(resp)
}

async fn logout(
    State(state): State<AppState>,
    headers: HeaderMap,
    RequireUser(user): RequireUser,
) -> AppResult<Response> {
    if user.auth_method == Some(crate::auth::AuthMethod::Cookie) {
        if let Some(raw_token) = extract_session_cookie(&headers, &state.config) {
            revoke_session(&state.pool, &raw_token).await?;
        }
    }
    let logout_url = state.oidc.end_session_url().await;
    let clear_cookie = build_clear_session_cookie(&state.config);
    let mut resp = (
        StatusCode::OK,
        Json(json!({ "ok": true, "logout_url": logout_url })),
    )
        .into_response();
    if let Ok(val) = clear_cookie.parse() {
        resp.headers_mut().append(header::SET_COOKIE, val);
    }
    Ok(resp)
}

#[derive(Debug, Serialize)]
struct MeResponse {
    id: uuid::Uuid,
    email: Option<String>,
    display_name: Option<String>,
    preferred_lang: String,
    theme: String,
    roles: Vec<String>,
}

async fn get_me(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
) -> AppResult<Json<MeResponse>> {
    // Use fetch_optional so a first-time Bearer GET before any POST returns 200 cleanly (never 500!).
    let row =
        sqlx::query("SELECT email, display_name, preferred_lang, theme FROM users WHERE id = $1")
            .bind(user.id)
            .fetch_optional(&state.pool)
            .await?;

    if let Some(row) = row {
        Ok(Json(MeResponse {
            id: user.id,
            email: row.try_get("email")?,
            display_name: row.try_get("display_name")?,
            preferred_lang: row.try_get("preferred_lang")?,
            theme: row.try_get("theme")?,
            roles: user.roles,
        }))
    } else {
        Ok(Json(MeResponse {
            id: user.id,
            email: user.email,
            display_name: user.display_name,
            preferred_lang: "de".to_string(),
            theme: "system".to_string(),
            roles: user.roles,
        }))
    }
}

#[derive(Debug, Deserialize)]
struct PatchMeBody {
    preferred_lang: Option<String>,
    theme: Option<String>,
}

async fn patch_me(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    Json(body): Json<PatchMeBody>,
) -> AppResult<Json<MeResponse>> {
    if let Some(ref lang) = body.preferred_lang {
        if !matches!(lang.as_str(), "de" | "en") {
            return Err(AppError::Validation(
                "preferred_lang must be 'de' or 'en'".into(),
            ));
        }
    }
    if let Some(ref theme) = body.theme {
        if !matches!(theme.as_str(), "light" | "dark" | "system") {
            return Err(AppError::Validation(
                "theme must be 'light', 'dark', or 'system'".into(),
            ));
        }
    }

    let row = sqlx::query(
        r#"
        UPDATE users
        SET preferred_lang = COALESCE($2, preferred_lang),
            theme = COALESCE($3, theme)
        WHERE id = $1
        RETURNING email, display_name, preferred_lang, theme
        "#,
    )
    .bind(user.id)
    .bind(body.preferred_lang.as_deref())
    .bind(body.theme.as_deref())
    .fetch_one(&state.pool)
    .await?;

    Ok(Json(MeResponse {
        id: user.id,
        email: row.try_get("email")?,
        display_name: row.try_get("display_name")?,
        preferred_lang: row.try_get("preferred_lang")?,
        theme: row.try_get("theme")?,
        roles: user.roles,
    }))
}

#[cfg(test)]
mod tests {
    const SOURCE: &str = include_str!("auth_routes.rs");

    fn callback_source() -> &'static str {
        let start = SOURCE.find("async fn callback(").expect("callback handler");
        let end = SOURCE.find("async fn logout(").expect("logout handler");
        assert!(start < end);
        &SOURCE[start..end]
    }

    #[test]
    fn oidc_callback_binds_cookie_before_consuming_state_and_exchanging_code() {
        let callback = callback_source();
        let extract_cookie = callback
            .find("extract_oidc_state_cookie")
            .expect("state binding cookie extraction");
        let consume_state = callback
            .find("consume_oidc_state_bound")
            .expect("browser-bound state consumption");
        let exchange = callback.find("exchange_code").expect("token exchange");
        assert!(
            extract_cookie < consume_state && consume_state < exchange,
            "callback must require binding cookie, then consume state, then exchange code"
        );
        assert!(callback.contains("missing OIDC state binding cookie"));
    }

    #[test]
    fn oidc_callback_persists_roles_and_revokes_all_sessions_on_role_denial() {
        let callback = callback_source();
        let upsert = callback
            .find("upsert_user(")
            .expect("authoritative role upsert");
        let denied = callback.find("roles_denied(").expect("role policy check");
        let revoke = callback
            .find("revoke_user_sessions(")
            .expect("session revocation on denied login");
        let create_session = callback
            .find("create_rotated_session(")
            .expect("session creation");
        assert!(
            upsert < denied && denied < revoke && revoke < create_session,
            "roles must be overwritten before the role gate; denied logins revoke sessions before creating new ones"
        );
        assert!(callback.contains("if roles_denied("));
        assert!(callback.contains("revoke_user_sessions(&state.pool, user_id).await?;"));
        assert!(callback.contains("AppError::Forbidden("));
    }
}
