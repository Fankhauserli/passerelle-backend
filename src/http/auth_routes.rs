use crate::auth::oidc::{generate_random_token, pkce_s256_challenge, sanitize_return_to};
use crate::auth::session::{
    build_clear_oidc_state_cookie, build_clear_session_cookie, build_oidc_state_cookie,
    build_session_cookie, consume_oidc_state_bound, create_rotated_session, ensure_user_milestones,
    extract_oidc_state_cookie, extract_session_cookie, revoke_session, revoke_user_sessions,
    roles_denied, store_oidc_state, upsert_user,
};
use crate::auth::{AuthUser, RequireUser};
use crate::error::{AppError, AppResult};
use crate::AppState;
use axum::extract::{Query, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::{PgPool, Row};

pub(crate) const LEGAL_CONSENT_KEY: &str = "terms_privacy_age";
pub(crate) const LEGAL_CONSENT_VERSION: &str = "2026-12-23";

pub fn auth_router() -> Router<AppState> {
    Router::new()
        .route("/login", get(login))
        .route("/callback", get(callback))
        .route("/logout", post(logout))
}

pub fn api_router() -> Router<AppState> {
    Router::new()
        .route("/me", get(get_me).patch(patch_me).delete(delete_me))
        .route("/me/consent", post(post_consent))
        .route("/me/export", get(export_me))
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

#[derive(Debug, Clone, PartialEq, Serialize)]
struct LegalConsentStatus {
    required_version: &'static str,
    accepted: bool,
    accepted_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize)]
struct MeResponse {
    id: uuid::Uuid,
    email: Option<String>,
    display_name: Option<String>,
    preferred_lang: String,
    theme: String,
    roles: Vec<String>,
    legal_consent: LegalConsentStatus,
}

const LATEST_CONSENT_SQL: &str = r#"
SELECT version, accepted_at
FROM user_consents
WHERE user_id = $1 AND consent_key = $2
ORDER BY accepted_at DESC
LIMIT 1
"#;

const INSERT_CONSENT_SQL: &str = r#"
INSERT INTO user_consents (user_id, consent_key, version)
VALUES ($1, $2, $3)
ON CONFLICT DO NOTHING
"#;

/// Map the latest stored consent row (if any) to the public `/api/me` status object.
/// Acceptance is true only for the exact current `LEGAL_CONSENT_VERSION`.
fn legal_consent_status(latest: Option<(&str, DateTime<Utc>)>) -> LegalConsentStatus {
    match latest {
        Some((version, accepted_at)) => LegalConsentStatus {
            required_version: LEGAL_CONSENT_VERSION,
            accepted: version == LEGAL_CONSENT_VERSION,
            accepted_at: Some(accepted_at),
        },
        None => LegalConsentStatus {
            required_version: LEGAL_CONSENT_VERSION,
            accepted: false,
            accepted_at: None,
        },
    }
}

async fn fetch_legal_consent(pool: &PgPool, user_id: uuid::Uuid) -> AppResult<LegalConsentStatus> {
    let row = sqlx::query(LATEST_CONSENT_SQL)
        .bind(user_id)
        .bind(LEGAL_CONSENT_KEY)
        .fetch_optional(pool)
        .await?;

    match row {
        Some(row) => {
            let version: String = row.try_get("version")?;
            let accepted_at: DateTime<Utc> = row.try_get("accepted_at")?;
            Ok(legal_consent_status(Some((&version, accepted_at))))
        }
        None => Ok(legal_consent_status(None)),
    }
}

fn ensure_age_confirmed(age_confirmed: bool) -> AppResult<()> {
    if age_confirmed {
        Ok(())
    } else {
        Err(AppError::Validation(
            "age_confirmed must be true to accept the terms and privacy policy".into(),
        ))
    }
}

/// Shared response builder for get_me, patch_me and post_consent.
async fn me_response(state: &AppState, user: &AuthUser) -> AppResult<MeResponse> {
    // Use fetch_optional so a first-time Bearer GET before any POST returns 200 cleanly (never 500!).
    let row =
        sqlx::query("SELECT email, display_name, preferred_lang, theme FROM users WHERE id = $1")
            .bind(user.id)
            .fetch_optional(&state.pool)
            .await?;
    let legal_consent = fetch_legal_consent(&state.pool, user.id).await?;

    if let Some(row) = row {
        Ok(MeResponse {
            id: user.id,
            email: row.try_get("email")?,
            display_name: row.try_get("display_name")?,
            preferred_lang: row.try_get("preferred_lang")?,
            theme: row.try_get("theme")?,
            roles: user.roles.clone(),
            legal_consent,
        })
    } else {
        Ok(MeResponse {
            id: user.id,
            email: user.email.clone(),
            display_name: user.display_name.clone(),
            preferred_lang: "de".to_string(),
            theme: "system".to_string(),
            roles: user.roles.clone(),
            legal_consent,
        })
    }
}

async fn get_me(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
) -> AppResult<Json<MeResponse>> {
    Ok(Json(me_response(&state, &user).await?))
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

    sqlx::query(
        r#"
        UPDATE users
        SET preferred_lang = COALESCE($2, preferred_lang),
            theme = COALESCE($3, theme)
        WHERE id = $1
        "#,
    )
    .bind(user.id)
    .bind(body.preferred_lang.as_deref())
    .bind(body.theme.as_deref())
    .execute(&state.pool)
    .await?;

    Ok(Json(me_response(&state, &user).await?))
}

#[derive(Debug, Deserialize)]
struct ConsentBody {
    age_confirmed: bool,
}

async fn post_consent(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    Json(body): Json<ConsentBody>,
) -> AppResult<Json<MeResponse>> {
    ensure_age_confirmed(body.age_confirmed)?;
    sqlx::query(INSERT_CONSENT_SQL)
        .bind(user.id)
        .bind(LEGAL_CONSENT_KEY)
        .bind(LEGAL_CONSENT_VERSION)
        .execute(&state.pool)
        .await?;
    Ok(Json(me_response(&state, &user).await?))
}

const EXPORT_CONSENTS_SQL: &str = r#"
SELECT COALESCE(jsonb_agg(to_jsonb(t)), '[]'::jsonb)
FROM (
    SELECT consent_key, version, accepted_at
    FROM user_consents
    WHERE user_id = $1
    ORDER BY accepted_at DESC, consent_key, version
) t
"#;

/// Every user-scoped table exported for GDPR/revFADP portability. Each query returns a single
/// JSONB array scoped to the requesting user.
const EXPORT_TABLE_QUERIES: &[(&str, &str)] = &[
    (
        "user_document_progress",
        r#"SELECT COALESCE(jsonb_agg(to_jsonb(t)), '[]'::jsonb)
FROM (
    SELECT user_id, document_slug, status, scroll_pct, last_opened_at, completed_at
    FROM user_document_progress
    WHERE user_id = $1
    ORDER BY last_opened_at DESC, document_slug
) t"#,
    ),
    (
        "user_objective_checks",
        r#"SELECT COALESCE(jsonb_agg(to_jsonb(t)), '[]'::jsonb)
FROM (
    SELECT uoc.user_id, uoc.objective_id, uoc.checked, uoc.updated_at,
           co.document_slug, co.stable_key, co.section_heading, co.text, co.sort_order
    FROM user_objective_checks uoc
    LEFT JOIN chapter_objectives co ON co.id = uoc.objective_id
    WHERE user_id = $1
    ORDER BY co.document_slug, co.sort_order, uoc.objective_id
) t"#,
    ),
    (
        "user_milestones",
        r#"SELECT COALESCE(jsonb_agg(to_jsonb(t)), '[]'::jsonb)
FROM (
    SELECT id, user_id, milestone_key, title, target_label, due_date,
           completed, completed_at, sort_order
    FROM user_milestones
    WHERE user_id = $1
    ORDER BY sort_order, id
) t"#,
    ),
    (
        "user_flashcards",
        r#"SELECT COALESCE(jsonb_agg(to_jsonb(t)), '[]'::jsonb)
FROM (
    SELECT id, user_id, vault_flashcard_id, subject_slug, document_slug,
           front_markdown, back_markdown, is_custom, repetitions, interval_days,
           ease_factor, lapses, due_at, last_reviewed_at, created_at
    FROM user_flashcards
    WHERE user_id = $1
    ORDER BY created_at, id
) t"#,
    ),
    (
        "flashcard_review_logs",
        r#"SELECT COALESCE(jsonb_agg(to_jsonb(t)), '[]'::jsonb)
FROM (
    SELECT id, user_id, user_flashcard_id, rating, prev_interval_days,
           new_interval_days, prev_ease_factor, new_ease_factor, reviewed_at
    FROM flashcard_review_logs
    WHERE user_id = $1
    ORDER BY reviewed_at, id
) t"#,
    ),
    (
        "user_notes",
        r#"SELECT COALESCE(jsonb_agg(to_jsonb(t)), '[]'::jsonb)
FROM (
    SELECT id, user_id, document_slug, body_markdown, updated_at
    FROM user_notes
    WHERE user_id = $1
    ORDER BY document_slug
) t"#,
    ),
    (
        "fehlerprotokoll_entries",
        r#"SELECT COALESCE(jsonb_agg(to_jsonb(t)), '[]'::jsonb)
FROM (
    SELECT id, user_id, occurred_on, subject_slug, document_slug,
           probetest_attempt_id, task_ref, error_category, what_went_wrong,
           correct_principle, resolved, resolved_at, created_at, updated_at
    FROM fehlerprotokoll_entries
    WHERE user_id = $1
    ORDER BY occurred_on DESC, created_at DESC, id
) t"#,
    ),
    (
        "lektuere_books",
        r#"SELECT COALESCE(jsonb_agg(to_jsonb(t)), '[]'::jsonb)
FROM (
    SELECT id, user_id, subject_slug, title, author, year, epoch, genre, status,
           pages_read, pages_total, historical_context, summary_markdown,
           characters_markdown, themes_markdown, style_markdown, quotes_json,
           oral_questions_json, created_at, updated_at
    FROM lektuere_books
    WHERE user_id = $1
    ORDER BY created_at, id
) t"#,
    ),
    (
        "wochenreviews",
        r#"SELECT COALESCE(jsonb_agg(to_jsonb(t)), '[]'::jsonb)
FROM (
    SELECT id, user_id, iso_year, iso_week, hours_logged, hours_target,
           pages_read, completed_chapters, went_well, hurdles, priorities_json,
           updated_at
    FROM wochenreviews
    WHERE user_id = $1
    ORDER BY iso_year DESC, iso_week DESC
) t"#,
    ),
    (
        "probetest_attempts",
        r#"SELECT COALESCE(jsonb_agg(to_jsonb(t)), '[]'::jsonb)
FROM (
    SELECT id, user_id, document_slug, started_at, completed_at,
           elapsed_seconds, section_scores_json, written_points, written_max_points,
           written_grade, oral_grade, final_grade, notes
    FROM probetest_attempts
    WHERE user_id = $1
    ORDER BY started_at DESC, id
) t"#,
    ),
    (
        "user_podcast_progress",
        r#"SELECT COALESCE(jsonb_agg(to_jsonb(t)), '[]'::jsonb)
FROM (
    SELECT user_id, episode_slug, position_seconds, duration_seconds,
           playback_rate, completed, updated_at
    FROM user_podcast_progress
    WHERE user_id = $1
    ORDER BY updated_at DESC, episode_slug
) t"#,
    ),
    (
        "user_sketches",
        r#"SELECT COALESCE(jsonb_agg(to_jsonb(t)), '[]'::jsonb)
FROM (
    SELECT user_id, scope, item_key, paper_style, strokes_json, updated_at
    FROM user_sketches
    WHERE user_id = $1
    ORDER BY updated_at DESC, scope, item_key
) t"#,
    ),
    (
        "user_study_prefs",
        r#"SELECT COALESCE(jsonb_agg(to_jsonb(t)), '[]'::jsonb)
FROM (
    SELECT user_id, weekly_hours_goal, focus_mode, daily_xp_goal,
           onboarding_completed, updated_at
    FROM user_study_prefs
    WHERE user_id = $1
) t"#,
    ),
    (
        "user_gamification",
        r#"SELECT COALESCE(jsonb_agg(to_jsonb(t)), '[]'::jsonb)
FROM (
    SELECT user_id, total_xp, current_streak, longest_streak, last_active_date,
           updated_at
    FROM user_gamification
    WHERE user_id = $1
) t"#,
    ),
    (
        "user_daily_activity",
        r#"SELECT COALESCE(jsonb_agg(to_jsonb(t)), '[]'::jsonb)
FROM (
    SELECT user_id, activity_date, xp_earned, minutes_studied, actions_count
    FROM user_daily_activity
    WHERE user_id = $1
    ORDER BY activity_date
) t"#,
    ),
    (
        "user_achievements",
        r#"SELECT COALESCE(jsonb_agg(to_jsonb(t)), '[]'::jsonb)
FROM (
    SELECT user_id, achievement_id, unlocked_at
    FROM user_achievements
    WHERE user_id = $1
    ORDER BY unlocked_at, achievement_id
) t"#,
    ),
    (
        "gamification_events",
        r#"SELECT COALESCE(jsonb_agg(to_jsonb(t)), '[]'::jsonb)
FROM (
    SELECT id, user_id, event_type, ref_id, xp_awarded, created_at
    FROM gamification_events
    WHERE user_id = $1
    ORDER BY created_at, id
) t"#,
    ),
];

async fn fetch_export_table(pool: &PgPool, sql: &str, user_id: uuid::Uuid) -> AppResult<Value> {
    let value = sqlx::query_scalar::<_, Value>(sql)
        .bind(user_id)
        .fetch_one(pool)
        .await?;
    Ok(value)
}

async fn export_me(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
) -> AppResult<Response> {
    let profile_row = sqlx::query(
        r#"
        SELECT id, zitadel_sub, email, display_name, preferred_lang, theme,
               roles, created_at, last_login_at
        FROM users
        WHERE id = $1
        "#,
    )
    .bind(user.id)
    .fetch_optional(&state.pool)
    .await?;

    let profile = match profile_row {
        Some(row) => json!({
            "id": row.try_get::<uuid::Uuid, _>("id")?,
            "zitadel_sub": row.try_get::<String, _>("zitadel_sub")?,
            "email": row.try_get::<Option<String>, _>("email")?,
            "display_name": row.try_get::<Option<String>, _>("display_name")?,
            "preferred_lang": row.try_get::<String, _>("preferred_lang")?,
            "theme": row.try_get::<String, _>("theme")?,
            "roles": row.try_get::<Vec<String>, _>("roles")?,
            "created_at": row.try_get::<DateTime<Utc>, _>("created_at")?,
            "last_login_at": row.try_get::<DateTime<Utc>, _>("last_login_at")?,
        }),
        None => json!({
            "id": user.id,
            "zitadel_sub": user.zitadel_sub,
            "email": user.email,
            "display_name": user.display_name,
            "preferred_lang": "de",
            "theme": "system",
            "roles": user.roles,
            "created_at": Value::Null,
            "last_login_at": Value::Null,
        }),
    };

    let consents = fetch_export_table(&state.pool, EXPORT_CONSENTS_SQL, user.id).await?;
    let mut payload = serde_json::Map::new();
    payload.insert("format_version".to_string(), json!(1));
    payload.insert("exported_at".to_string(), json!(Utc::now()));
    payload.insert("profile".to_string(), profile);
    payload.insert("consents".to_string(), consents);
    for (table, sql) in EXPORT_TABLE_QUERIES {
        let rows = fetch_export_table(&state.pool, sql, user.id).await?;
        payload.insert((*table).to_string(), rows);
    }

    let mut resp = Json(Value::Object(payload)).into_response();
    resp.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    resp.headers_mut().insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_static("attachment; filename=\"passerelle-datenexport.json\""),
    );
    Ok(resp)
}

async fn delete_me(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
) -> AppResult<Response> {
    let mut tx = state.pool.begin().await?;
    sqlx::query("DELETE FROM users WHERE id = $1")
        .bind(user.id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;

    let logout_url = state.oidc.end_session_url().await;
    let clear_cookie = build_clear_session_cookie(&state.config);
    let mut resp = (
        StatusCode::OK,
        Json(json!({ "ok": true, "deleted": true, "logout_url": logout_url })),
    )
        .into_response();
    if let Ok(val) = clear_cookie.parse() {
        resp.headers_mut().append(header::SET_COOKIE, val);
    }
    Ok(resp)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOURCE: &str = include_str!("auth_routes.rs");
    const MIGRATION_0001: &str = include_str!("../../migrations/0001_init.sql");
    const MIGRATION_0003: &str =
        include_str!("../../migrations/0003_sketches_and_gamification.sql");
    const MIGRATION_0004: &str =
        include_str!("../../migrations/0004_gamification_dedupe_and_oidc_binding.sql");
    const MIGRATION_0005: &str = include_str!("../../migrations/0005_legal_privacy.sql");

    const USER_SCOPED_TABLES: &[&str] = &[
        "user_document_progress",
        "user_objective_checks",
        "user_milestones",
        "user_flashcards",
        "flashcard_review_logs",
        "user_notes",
        "fehlerprotokoll_entries",
        "lektuere_books",
        "wochenreviews",
        "probetest_attempts",
        "user_podcast_progress",
        "user_sketches",
        "user_study_prefs",
        "user_gamification",
        "user_daily_activity",
        "user_achievements",
        "gamification_events",
    ];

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

    fn export_source() -> &'static str {
        let start = SOURCE
            .find("const EXPORT_CONSENTS_SQL")
            .expect("export SQL constants");
        let end = SOURCE.find("async fn delete_me(").expect("delete handler");
        assert!(start < end);
        &SOURCE[start..end]
    }

    fn delete_source() -> &'static str {
        let start = SOURCE.find("async fn delete_me(").expect("delete handler");
        let end = SOURCE.find("#[cfg(test)]").expect("test module");
        assert!(start < end);
        &SOURCE[start..end]
    }

    #[test]
    fn legal_consent_constants_and_routes_are_wired() {
        assert_eq!(LEGAL_CONSENT_KEY, "terms_privacy_age");
        assert_eq!(LEGAL_CONSENT_VERSION, "2026-12-23");
        assert!(SOURCE.contains(".route(\"/me\", get(get_me).patch(patch_me).delete(delete_me))"));
        assert!(SOURCE.contains(".route(\"/me/consent\", post(post_consent))"));
        assert!(SOURCE.contains(".route(\"/me/export\", get(export_me))"));
        assert!(INSERT_CONSENT_SQL.contains("INSERT INTO user_consents"));
        assert!(INSERT_CONSENT_SQL.contains("ON CONFLICT DO NOTHING"));

        let post_multiline = SOURCE.find("async fn post_consent(").unwrap();
        let export_start = SOURCE.find("const EXPORT_CONSENTS_SQL").unwrap();
        let post = &SOURCE[post_multiline..export_start];
        assert!(post.contains("ensure_age_confirmed(body.age_confirmed)?"));
        assert!(post.contains(".bind(user.id)"));
        assert!(post.contains(".bind(LEGAL_CONSENT_KEY)"));
        assert!(post.contains(".bind(LEGAL_CONSENT_VERSION)"));
        assert!(post.contains("me_response(&state, &user)"));
    }

    #[test]
    fn consent_requires_explicit_age_confirmation() {
        assert!(ensure_age_confirmed(true).is_ok());
        assert!(matches!(
            ensure_age_confirmed(false),
            Err(AppError::Validation(_))
        ));
    }

    #[test]
    fn legal_consent_status_tracks_latest_version_and_timestamp() {
        let ts = Utc::now();
        let current = legal_consent_status(Some((LEGAL_CONSENT_VERSION, ts)));
        assert_eq!(current.required_version, LEGAL_CONSENT_VERSION);
        assert!(current.accepted);
        assert_eq!(current.accepted_at, Some(ts));

        let outdated = legal_consent_status(Some(("2025-01-01", ts)));
        assert_eq!(outdated.required_version, LEGAL_CONSENT_VERSION);
        assert!(!outdated.accepted);
        assert_eq!(outdated.accepted_at, Some(ts));

        let missing = legal_consent_status(None);
        assert_eq!(missing.required_version, LEGAL_CONSENT_VERSION);
        assert!(!missing.accepted);
        assert_eq!(missing.accepted_at, None);
        assert!(LATEST_CONSENT_SQL.contains("ORDER BY accepted_at DESC"));
        assert!(LATEST_CONSENT_SQL.contains("LIMIT 1"));
    }

    #[test]
    fn me_response_serializes_legal_consent_object() {
        let ts = DateTime::parse_from_rfc3339("2026-12-23T10:15:30Z")
            .unwrap()
            .with_timezone(&Utc);
        let response = MeResponse {
            id: uuid::Uuid::nil(),
            email: Some("learner@example.ch".into()),
            display_name: Some("Learner".into()),
            preferred_lang: "de".into(),
            theme: "system".into(),
            roles: vec!["passerelle:user".into()],
            legal_consent: legal_consent_status(Some((LEGAL_CONSENT_VERSION, ts))),
        };
        let value = serde_json::to_value(&response).unwrap();
        assert_eq!(value["id"], uuid::Uuid::nil().to_string());
        assert_eq!(
            value["legal_consent"]["required_version"],
            LEGAL_CONSENT_VERSION
        );
        assert_eq!(value["legal_consent"]["accepted"], true);
        assert_eq!(
            value["legal_consent"]["accepted_at"],
            "2026-12-23T10:15:30Z"
        );
    }

    #[test]
    fn export_includes_all_user_scoped_tables_and_no_secret_columns() {
        let export = export_source();
        assert!(export.contains("format_version"));
        assert!(export.contains("exported_at"));
        assert!(export.contains("profile"));
        assert!(export.contains("consents"));
        assert!(export.contains("COALESCE(jsonb_agg(to_jsonb(t)), '[]'::jsonb)"));
        assert_eq!(export.matches("WHERE user_id = $1").count(), 18);
        assert!(export.contains("header::CACHE_CONTROL"));
        assert!(export.contains("no-store"));
        assert!(export.contains("header::CONTENT_DISPOSITION"));
        assert!(export.contains("passerelle-datenexport.json"));

        for table in USER_SCOPED_TABLES {
            assert!(
                export.contains(&format!("FROM {table}")),
                "export must include user-scoped table {table}"
            );
            assert!(
                EXPORT_TABLE_QUERIES
                    .iter()
                    .any(|(name, sql)| name == table && sql.contains(table)),
                "export query table list must include {table}"
            );
        }
        assert!(export.contains("FROM user_consents"));
        assert!(export.contains("LEFT JOIN chapter_objectives"));

        for forbidden in [
            "token_hash",
            "csrf_secret_hash",
            "user_agent_hash",
            "password_hash",
            "FROM sessions",
            "FROM oidc_auth_states",
        ] {
            assert!(
                !export.contains(forbidden),
                "export must never include secret/session source {forbidden}"
            );
        }
        let profile = export
            .find("let profile_row = sqlx::query(")
            .map(|i| &export[i..])
            .unwrap();
        let profile_query_end = profile.find(".await?;").expect("profile query end");
        let profile_query = &profile[..profile_query_end];
        for column in [
            "id,",
            "zitadel_sub",
            "email",
            "display_name",
            "preferred_lang",
            "theme",
            "roles",
            "created_at",
            "last_login_at",
        ] {
            assert!(
                profile_query.contains(column),
                "profile export must include {column}"
            );
        }
        for forbidden in ["token", "secret", "password", "hash"] {
            assert!(
                !profile_query.contains(forbidden),
                "profile export must not include {forbidden}"
            );
        }
    }

    #[test]
    fn delete_me_is_transactional_cascades_and_clears_session_cookie() {
        let delete = delete_source();
        let begin = delete
            .find("let mut tx = state.pool.begin().await?;")
            .expect("transaction begin");
        let delete_user = delete
            .find("DELETE FROM users WHERE id = $1")
            .expect("user row delete");
        let commit = delete
            .find("tx.commit().await?;")
            .expect("transaction commit");
        let logout = delete
            .find("state.oidc.end_session_url().await")
            .expect("logout URL");
        let clear = delete
            .find("build_clear_session_cookie(&state.config)")
            .expect("session cookie clear");
        assert!(
            begin < delete_user && delete_user < commit && commit < logout && logout < clear,
            "delete must transact user deletion, commit, then build logout URL and clear cookie"
        );
        assert!(delete.contains("deleted"));
        assert!(delete.contains("\"ok\": true"));

        assert!(MIGRATION_0005.contains("CREATE TABLE IF NOT EXISTS user_consents"));
        assert!(MIGRATION_0005.contains("REFERENCES users(id) ON DELETE CASCADE"));
        assert!(MIGRATION_0005.contains("PRIMARY KEY (user_id, consent_key, version)"));
        assert!(!MIGRATION_0005.contains("token_hash"));

        let migrations = [
            MIGRATION_0001,
            MIGRATION_0003,
            MIGRATION_0004,
            MIGRATION_0005,
        ]
        .join("\n");
        for table in USER_SCOPED_TABLES.iter().chain(["user_consents"].iter()) {
            let marker = format!("CREATE TABLE {table}");
            let marker_if_not_exists = format!("CREATE TABLE IF NOT EXISTS {table}");
            let start = migrations
                .find(&marker)
                .or_else(|| migrations.find(&marker_if_not_exists))
                .unwrap_or_else(|| panic!("missing table definition for {table}"));
            let end = migrations[start..]
                .find(");")
                .map(|offset| start + offset)
                .unwrap_or_else(|| panic!("unterminated table definition for {table}"));
            let definition = &migrations[start..end];
            assert!(
                definition.contains("REFERENCES users(id) ON DELETE CASCADE"),
                "{table} must cascade when a user is deleted"
            );
        }
    }
}
