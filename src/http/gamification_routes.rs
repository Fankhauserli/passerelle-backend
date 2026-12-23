use crate::auth::RequireUser;
use crate::error::{AppError, AppResult};
use crate::study::gamification::{
    compute_level, daily_cap_for_event, evaluate_achievements, newly_unlocked_ids, update_streak,
    validate_paper_style, validate_sketch_scope_and_key, xp_for_event, AchievementMetrics,
    MAX_SKETCHES_PER_USER, MAX_SKETCH_BYTES, MAX_SKETCH_STROKES,
};
use crate::AppState;
use axum::extract::{DefaultBodyLimit, Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post, put};
use axum::{Json, Router};
use chrono::{DateTime, Duration, NaiveDate, Utc};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::Row;
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/study/sketches/{scope}/{key}",
            get(get_sketch)
                .put(put_sketch)
                .delete(delete_sketch)
                .layer(DefaultBodyLimit::max(MAX_SKETCH_BYTES)),
        )
        .route("/study/guided-today", get(get_guided_today))
        .route("/study/prefs", put(put_study_prefs))
        .route("/study/gamification/event", post(post_gamification_event))
}

// Daily review/event caps share Postgres's `CURRENT_DATE` with the DB session timezone used by
// `TIMESTAMPTZ::date` casts, and all Rust-side streak/activity dates are derived from the same
// DB date so the day boundary cannot drift from UTC midnight.
const DB_TODAY_SQL: &str = "SELECT CURRENT_DATE";
const DAILY_REVIEW_COUNT_SQL: &str = r#"
    SELECT COUNT(*) FROM flashcard_review_logs
    WHERE user_id = $1 AND reviewed_at::date = CURRENT_DATE
"#;
const DAILY_EVENT_COUNT_SQL: &str = r#"
    SELECT COUNT(*) FROM gamification_events
    WHERE user_id = $1 AND event_type = $2 AND created_at::date = CURRENT_DATE
"#;

// ---------------------------------------------------------------------------
// Apple Pencil Sketches (strictly user_id-scoped)
// ---------------------------------------------------------------------------

async fn get_sketch(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    Path((scope, key)): Path<(String, String)>,
) -> AppResult<Json<Value>> {
    validate_sketch_scope_and_key(&scope, &key)?;
    let row = sqlx::query(
        r#"
        SELECT paper_style, strokes_json, updated_at
        FROM user_sketches
        WHERE user_id = $1 AND scope = $2 AND item_key = $3
        "#,
    )
    .bind(user.id)
    .bind(&scope)
    .bind(&key)
    .fetch_optional(&state.pool)
    .await?;

    if let Some(r) = row {
        Ok(Json(json!({
            "scope": scope,
            "key": key,
            "paper_style": r.get::<String, _>("paper_style"),
            "strokes": r.get::<Value, _>("strokes_json"),
            "updated_at": r.get::<DateTime<Utc>, _>("updated_at"),
        })))
    } else {
        Ok(Json(json!({
            "scope": scope,
            "key": key,
            "paper_style": "dot",
            "strokes": [],
            "updated_at": null,
        })))
    }
}

#[derive(Debug, Deserialize)]
struct PutSketchBody {
    paper_style: Option<String>,
    strokes: Value,
}

async fn put_sketch(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    Path((scope, key)): Path<(String, String)>,
    Json(body): Json<PutSketchBody>,
) -> AppResult<Json<Value>> {
    validate_sketch_scope_and_key(&scope, &key)?;
    let paper_style = body.paper_style.as_deref().unwrap_or("dot");
    validate_paper_style(paper_style)?;

    let Some(strokes_arr) = body.strokes.as_array() else {
        return Err(AppError::Validation("strokes must be a JSON array".into()));
    };
    if strokes_arr.len() > MAX_SKETCH_STROKES {
        return Err(AppError::Validation(format!(
            "sketch exceeds maximum of {MAX_SKETCH_STROKES} strokes"
        )));
    }
    let serialized_len = serde_json::to_vec(&body.strokes)
        .map(|b| b.len())
        .unwrap_or(MAX_SKETCH_BYTES + 1);
    if serialized_len > MAX_SKETCH_BYTES {
        return Err(AppError::PayloadTooLarge(
            "sketch exceeds 2 MiB limit".into(),
        ));
    }

    // Enforce per-user sketch quota when creating a new row
    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM user_sketches WHERE user_id = $1 AND scope = $2 AND item_key = $3)",
    )
    .bind(user.id)
    .bind(&scope)
    .bind(&key)
    .fetch_one(&state.pool)
    .await?;
    if !exists {
        let count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM user_sketches WHERE user_id = $1")
                .bind(user.id)
                .fetch_one(&state.pool)
                .await?;
        if count >= MAX_SKETCHES_PER_USER {
            return Err(AppError::Validation(format!(
                "maximum of {MAX_SKETCHES_PER_USER} saved sketches per user reached"
            )));
        }
    }

    let updated_at: DateTime<Utc> = sqlx::query_scalar(
        r#"
        INSERT INTO user_sketches (user_id, scope, item_key, paper_style, strokes_json, updated_at)
        VALUES ($1, $2, $3, $4, $5, now())
        ON CONFLICT (user_id, scope, item_key) DO UPDATE SET
            paper_style = EXCLUDED.paper_style,
            strokes_json = EXCLUDED.strokes_json,
            updated_at = now()
        RETURNING updated_at
        "#,
    )
    .bind(user.id)
    .bind(&scope)
    .bind(&key)
    .bind(paper_style)
    .bind(&body.strokes)
    .fetch_one(&state.pool)
    .await?;

    Ok(Json(json!({
        "scope": scope,
        "key": key,
        "paper_style": paper_style,
        "strokes": body.strokes,
        "updated_at": updated_at,
    })))
}

async fn delete_sketch(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    Path((scope, key)): Path<(String, String)>,
) -> AppResult<StatusCode> {
    validate_sketch_scope_and_key(&scope, &key)?;
    sqlx::query("DELETE FROM user_sketches WHERE user_id = $1 AND scope = $2 AND item_key = $3")
        .bind(user.id)
        .bind(&scope)
        .bind(&key)
        .execute(&state.pool)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------------------
// Guided Study Coach Prefs & Onboarding
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
struct StudyPrefsBody {
    weekly_hours_goal: Option<i32>,
    focus_mode: Option<String>,
    daily_xp_goal: Option<i32>,
    onboarding_completed: Option<bool>,
}

async fn put_study_prefs(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    Json(body): Json<StudyPrefsBody>,
) -> AppResult<Json<Value>> {
    if let Some(ref fm) = body.focus_mode {
        if !matches!(fm.as_str(), "tals_gaps" | "balanced" | "exam_sprint") {
            return Err(AppError::Validation(
                "focus_mode must be 'tals_gaps', 'balanced', or 'exam_sprint'".into(),
            ));
        }
    }
    let hours = body.weekly_hours_goal.map(|h| h.clamp(1, 80));
    let daily_xp = body.daily_xp_goal.map(|x| x.clamp(20, 2000));

    let row = sqlx::query(
        r#"
        INSERT INTO user_study_prefs (user_id, weekly_hours_goal, focus_mode, daily_xp_goal, onboarding_completed, updated_at)
        VALUES ($1, COALESCE($2, 22), COALESCE($3, 'tals_gaps'), COALESCE($4, 200), COALESCE($5, false), now())
        ON CONFLICT (user_id) DO UPDATE SET
            weekly_hours_goal = COALESCE($2, user_study_prefs.weekly_hours_goal),
            focus_mode = COALESCE($3, user_study_prefs.focus_mode),
            daily_xp_goal = COALESCE($4, user_study_prefs.daily_xp_goal),
            onboarding_completed = COALESCE($5, user_study_prefs.onboarding_completed),
            updated_at = now()
        RETURNING weekly_hours_goal, focus_mode, daily_xp_goal, onboarding_completed, updated_at
        "#,
    )
    .bind(user.id)
    .bind(hours)
    .bind(body.focus_mode.as_deref())
    .bind(daily_xp)
    .bind(body.onboarding_completed)
    .fetch_one(&state.pool)
    .await?;

    Ok(Json(json!({
        "weekly_hours_goal": row.get::<i32, _>("weekly_hours_goal"),
        "focus_mode": row.get::<String, _>("focus_mode"),
        "daily_xp_goal": row.get::<i32, _>("daily_xp_goal"),
        "onboarding_completed": row.get::<bool, _>("onboarding_completed"),
        "updated_at": row.get::<DateTime<Utc>, _>("updated_at"),
    })))
}

// ---------------------------------------------------------------------------
// Guided Today Plan + Gamification Snapshot (no user/content DB writes on GET; the
// middleware's throttled session-activity touch ≤1 per 5 minutes is the only write on reads)
// ---------------------------------------------------------------------------

async fn get_guided_today(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
) -> AppResult<Json<Value>> {
    let today: NaiveDate = sqlx::query_scalar(DB_TODAY_SQL)
        .fetch_one(&state.pool)
        .await?;

    let prefs_row = sqlx::query(
        "SELECT weekly_hours_goal, focus_mode, daily_xp_goal, onboarding_completed FROM user_study_prefs WHERE user_id = $1",
    )
    .bind(user.id)
    .fetch_optional(&state.pool)
    .await?;

    let (weekly_hours_goal, focus_mode, daily_xp_goal, onboarding_completed) =
        if let Some(r) = prefs_row {
            (
                r.get::<i32, _>("weekly_hours_goal"),
                r.get::<String, _>("focus_mode"),
                r.get::<i32, _>("daily_xp_goal"),
                r.get::<bool, _>("onboarding_completed"),
            )
        } else {
            (22, "tals_gaps".to_string(), 200, false)
        };

    // Smart Daily Step 1: Due SM-2 flashcards
    let due_cards: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM user_flashcards WHERE user_id = $1 AND due_at <= now()",
    )
    .bind(user.id)
    .fetch_one(&state.pool)
    .await?;
    let reviewed_today: i64 = sqlx::query_scalar(DAILY_REVIEW_COUNT_SQL)
        .bind(user.id)
        .fetch_one(&state.pool)
        .await?;

    // Smart Daily Step 2: Top incomplete chapter prioritized by focus_mode
    let chapter_order = match focus_mode.as_str() {
        "tals_gaps" => {
            "CASE WHEN d.bm_gap = 'sehr hoch' THEN 0 WHEN d.bm_gap = 'hoch' THEN 1 WHEN d.bm_gap = 'mittel' THEN 2 ELSE 3 END ASC, d.chapter_number ASC NULLS LAST"
        }
        "exam_sprint" => {
            "CASE WHEN COALESCE(p.status, 'offen') = 'wiederholen' THEN 0 WHEN COALESCE(p.status, 'offen') = 'in_arbeit' THEN 1 ELSE 2 END ASC, d.chapter_number ASC NULLS LAST"
        }
        _ => "COALESCE(p.last_opened_at, '1970-01-01'::timestamptz) ASC, d.subject_slug ASC, d.chapter_number ASC NULLS LAST",
    };

    let chap_sql = format!(
        r#"
        SELECT d.slug, d.title, d.doc_type, d.subject_slug, d.bm_gap, d.structured_json,
               COALESCE(p.status, 'offen') AS status
        FROM documents d
        LEFT JOIN user_document_progress p ON p.document_slug = d.slug AND p.user_id = $1
        WHERE d.doc_type = 'chapter' AND COALESCE(p.status, 'offen') <> 'gemeistert'
        ORDER BY {chapter_order}
        LIMIT 1
        "#
    );
    let next_chap = sqlx::query(&chap_sql)
        .bind(user.id)
        .fetch_optional(&state.pool)
        .await?;

    let (chap_slug, chap_title, chap_reason, chap_lab_id, chap_podcast_slug) =
        if let Some(r) = next_chap {
            let slug: String = r.get("slug");
            let raw_t: String = r.get("title");
            let dt: String = r.get("doc_type");
            let clean_t = crate::content::structured::clean_document_title(&slug, &raw_t, &dt);
            let gap: Option<String> = r.get("bm_gap");
            let structured: Value = r.get("structured_json");
            let lab_id = structured
                .pointer("/lab_ids/0")
                .and_then(Value::as_str)
                .map(String::from);
            let pod_slug = structured
                .pointer("/linked_podcasts/0/episode_slug")
                .and_then(Value::as_str)
                .map(String::from);
            let reason = match gap.as_deref() {
                Some("sehr hoch") => "Grösste GIBB-TALS-Lücke — hohe Prüfungswirkung".to_string(),
                Some("hoch") => "Hohe Priorität für die Sommersession 2027".to_string(),
                _ => "Nächstes offenes Kapitel in deinem Lernplan".to_string(),
            };
            (slug, clean_t, reason, lab_id, pod_slug)
        } else {
            (
                "01_Zellbiologie_und_Biomembranen".to_string(),
                "Zellbiologie wiederholen".to_string(),
                "Alle Kapitel gemeistert — gezielte Vertiefung".to_string(),
                Some("cell-3d".to_string()),
                None,
            )
        };

    // Smart Daily Step 3: Matching 3D lab, podcast, or open Fehlerprotokoll
    let open_errors: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM fehlerprotokoll_entries WHERE user_id = $1 AND resolved = false",
    )
    .bind(user.id)
    .fetch_one(&state.pool)
    .await?;

    let step3 = if focus_mode == "exam_sprint" && open_errors > 0 {
        json!({
            "id": "step_errors",
            "kind": "fehlerprotokoll",
            "title": format!("{open_errors} offene Fehler prüfen"),
            "subtitle": "Gezielt aus dem Fehlerprotokoll nachlernen",
            "duration_min": 10,
            "xp_reward": 25,
            "href": "/werkzeuge?tab=fehler",
            "completed": false,
            "reason": "Typische Prüfungsfehler vor dem nächsten Probetest schliessen"
        })
    } else if let Some(lab) = chap_lab_id {
        json!({
            "id": "step_lab",
            "kind": "lab",
            "title": "Passendes 3D-/2D-Labor öffnen",
            "subtitle": "Konzept interaktiv erkunden",
            "duration_min": 8,
            "xp_reward": 30,
            "href": format!("/labore?lab={lab}"),
            "completed": false,
            "reason": "Anschauliches Verstehen direkt nach der Theorie"
        })
    } else if let Some(pod) = chap_podcast_slug {
        json!({
            "id": "step_podcast",
            "kind": "podcast",
            "title": "Lernpodcast zur Wiederholung",
            "subtitle": "Auditiv vertiefen mit Lina & Alex",
            "duration_min": 14,
            "xp_reward": 40,
            "href": format!("/podcasts/{pod}"),
            "completed": false,
            "reason": "Spaced Repetition für unterwegs"
        })
    } else {
        json!({
            "id": "step_podcast",
            "kind": "podcast",
            "title": "Podcast-Episode anhören",
            "subtitle": "Aktive Wiederholung für unterwegs",
            "duration_min": 14,
            "xp_reward": 40,
            "href": "/podcasts",
            "completed": false,
            "reason": "Auditives Lernen ergänzt deine Lesephase"
        })
    };

    let steps = vec![
        json!({
            "id": "step_flashcards",
            "kind": "flashcards",
            "title": if due_cards > 0 { format!("{} fällige Karteikarten", due_cards.min(10)) } else { "5 Karteikarten zum Aufwärmen".to_string() },
            "subtitle": "Active Recall (SM-2)",
            "duration_min": 5,
            "xp_reward": 25,
            "href": "/werkzeuge?tab=karten",
            "completed": reviewed_today >= 5,
            "reason": "Kurzes Warm-up aktiviert dein Langzeitgedächtnis"
        }),
        json!({
            "id": "step_chapter",
            "kind": "chapter",
            "title": chap_title,
            "subtitle": "Kernmodul durcharbeiten",
            "duration_min": 25,
            "xp_reward": 45,
            "href": format!("/kapitel/{chap_slug}"),
            "completed": false,
            "reason": chap_reason
        }),
        step3,
    ];

    let gamification =
        build_gamification_snapshot(&state, user.id, daily_xp_goal, today, false).await?;

    Ok(Json(json!({
        "onboarding_completed": onboarding_completed,
        "prefs": {
            "weekly_hours_goal": weekly_hours_goal,
            "focus_mode": focus_mode,
            "daily_xp_goal": daily_xp_goal,
        },
        "steps": steps,
        "gamification": gamification,
    })))
}

// ---------------------------------------------------------------------------
// Server-Authoritative Gamification Events (never trusts client XP amount!)
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
struct GamificationEventBody {
    event_type: String,
    ref_id: Option<String>,
    minutes_studied: Option<i32>,
}

/// Trim and truncate `ref_id` to at most 128 Unicode scalar values (never panics on multi-byte UTF-8).
fn truncate_ref_id(raw: Option<&str>) -> Option<String> {
    raw.map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().take(128).collect::<String>())
}

async fn post_gamification_event(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    Json(body): Json<GamificationEventBody>,
) -> AppResult<Json<Value>> {
    let Some((xp_award, default_mins)) = xp_for_event(&body.event_type) else {
        return Err(AppError::Validation(
            "unsupported gamification event_type".into(),
        ));
    };
    let ref_id = truncate_ref_id(body.ref_id.as_deref());
    let minutes = body
        .minutes_studied
        .map(|m| m.clamp(0, 240))
        .unwrap_or(default_mins);
    let daily_cap = daily_cap_for_event(&body.event_type);

    let mut tx = state.pool.begin().await?;
    let today: NaiveDate = sqlx::query_scalar(DB_TODAY_SQL).fetch_one(&mut *tx).await?;

    // Serialize daily-cap checks and inserts per (user, event_type, day) to prevent TOCTOU races.
    let lock_key = format!("gamification:{}:{}:{}", user.id, body.event_type, today);
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1, 0))")
        .bind(&lock_key)
        .execute(&mut *tx)
        .await?;

    // Check daily cap for this event type first (prevents XP farming!)
    let today_count: i64 = sqlx::query_scalar(DAILY_EVENT_COUNT_SQL)
        .bind(user.id)
        .bind(&body.event_type)
        .fetch_one(&mut *tx)
        .await?;

    if today_count >= daily_cap {
        tx.rollback().await?;
        let daily_xp_goal: i32 = sqlx::query_scalar(
            "SELECT COALESCE((SELECT daily_xp_goal FROM user_study_prefs WHERE user_id = $1), 200)",
        )
        .bind(user.id)
        .fetch_one(&state.pool)
        .await?;
        let snapshot =
            build_gamification_snapshot(&state, user.id, daily_xp_goal, today, false).await?;
        return Ok(Json(json!({
            "event_type": body.event_type,
            "xp_awarded": 0,
            "capped": true,
            "duplicate": false,
            "gamification": snapshot,
        })));
    }

    // Deduplicate event by (user_id, event_type, ref_id) when ref_id is provided
    let inserted_event_id: Option<i64> = sqlx::query_scalar(
        r#"
        INSERT INTO gamification_events (user_id, event_type, ref_id, xp_awarded)
        VALUES ($1, $2, $3, $4)
        ON CONFLICT (user_id, event_type, ref_id) WHERE ref_id IS NOT NULL DO NOTHING
        RETURNING id
        "#,
    )
    .bind(user.id)
    .bind(&body.event_type)
    .bind(ref_id.as_deref())
    .bind(xp_award)
    .fetch_optional(&mut *tx)
    .await?;

    if inserted_event_id.is_none() {
        tx.rollback().await?;
        let daily_xp_goal: i32 = sqlx::query_scalar(
            "SELECT COALESCE((SELECT daily_xp_goal FROM user_study_prefs WHERE user_id = $1), 200)",
        )
        .bind(user.id)
        .fetch_one(&state.pool)
        .await?;
        let snapshot =
            build_gamification_snapshot(&state, user.id, daily_xp_goal, today, false).await?;
        return Ok(Json(json!({
            "event_type": body.event_type,
            "xp_awarded": 0,
            "capped": false,
            "duplicate": true,
            "gamification": snapshot,
        })));
    }

    let g_row = sqlx::query(
        r#"
        SELECT total_xp, current_streak, longest_streak, last_active_date
        FROM user_gamification
        WHERE user_id = $1
        FOR UPDATE
        "#,
    )
    .bind(user.id)
    .fetch_optional(&mut *tx)
    .await?;

    let (prev_xp, prev_streak, prev_longest, prev_date) = if let Some(r) = g_row {
        (
            r.get::<i32, _>("total_xp"),
            r.get::<i32, _>("current_streak"),
            r.get::<i32, _>("longest_streak"),
            r.get::<Option<NaiveDate>, _>("last_active_date"),
        )
    } else {
        (0, 0, 0, None)
    };

    let (new_streak, new_longest, active_date) =
        update_streak(prev_streak, prev_longest, prev_date, today);
    let new_total_xp = prev_xp.saturating_add(xp_award);

    sqlx::query(
        r#"
        INSERT INTO user_gamification (user_id, total_xp, current_streak, longest_streak, last_active_date, updated_at)
        VALUES ($1, $2, $3, $4, $5, now())
        ON CONFLICT (user_id) DO UPDATE SET
            total_xp = EXCLUDED.total_xp,
            current_streak = EXCLUDED.current_streak,
            longest_streak = EXCLUDED.longest_streak,
            last_active_date = EXCLUDED.last_active_date,
            updated_at = now()
        "#,
    )
    .bind(user.id)
    .bind(new_total_xp)
    .bind(new_streak)
    .bind(new_longest)
    .bind(active_date)
    .execute(&mut *tx)
    .await?;

    sqlx::query(
        r#"
        INSERT INTO user_daily_activity (user_id, activity_date, xp_earned, minutes_studied, actions_count)
        VALUES ($1, $2, $3, $4, 1)
        ON CONFLICT (user_id, activity_date) DO UPDATE SET
            xp_earned = user_daily_activity.xp_earned + EXCLUDED.xp_earned,
            minutes_studied = user_daily_activity.minutes_studied + EXCLUDED.minutes_studied,
            actions_count = user_daily_activity.actions_count + 1
        "#,
    )
    .bind(user.id)
    .bind(today)
    .bind(xp_award)
    .bind(minutes)
    .execute(&mut *tx)
    .await?;

    // Track event-specific achievements cleanly
    if body.event_type == "lab" {
        sqlx::query(
            "INSERT INTO user_achievements (user_id, achievement_id) VALUES ($1, 'drei_d_entdecker') ON CONFLICT DO NOTHING",
        )
        .bind(user.id)
        .execute(&mut *tx)
        .await?;
    } else if body.event_type == "daily_plan_complete" {
        sqlx::query(
            "INSERT INTO user_achievements (user_id, achievement_id) VALUES ($1, 'tagesplan_komplett') ON CONFLICT DO NOTHING",
        )
        .bind(user.id)
        .execute(&mut *tx)
        .await?;
    }

    tx.commit().await?;

    let daily_xp_goal: i32 = sqlx::query_scalar(
        "SELECT COALESCE((SELECT daily_xp_goal FROM user_study_prefs WHERE user_id = $1), 200)",
    )
    .bind(user.id)
    .fetch_one(&state.pool)
    .await?;

    let snapshot = build_gamification_snapshot(&state, user.id, daily_xp_goal, today, true).await?;

    Ok(Json(json!({
        "event_type": body.event_type,
        "xp_awarded": xp_award,
        "gamification": snapshot,
    })))
}

async fn build_gamification_snapshot(
    state: &AppState,
    user_id: Uuid,
    daily_xp_goal: i32,
    today: NaiveDate,
    persist_unlocks: bool,
) -> AppResult<Value> {
    let g_row = sqlx::query(
        "SELECT total_xp, current_streak, longest_streak FROM user_gamification WHERE user_id = $1",
    )
    .bind(user_id)
    .fetch_optional(&state.pool)
    .await?;

    let (total_xp, current_streak, longest_streak) = if let Some(r) = g_row {
        (
            r.get::<i32, _>("total_xp"),
            r.get::<i32, _>("current_streak"),
            r.get::<i32, _>("longest_streak"),
        )
    } else {
        (0, 0, 0)
    };

    let start_date = today - Duration::days(83); // 12 weeks = 84 days
    let activity_rows = sqlx::query(
        r#"
        SELECT activity_date, xp_earned, actions_count
        FROM user_daily_activity
        WHERE user_id = $1 AND activity_date >= $2
        ORDER BY activity_date ASC
        "#,
    )
    .bind(user_id)
    .bind(start_date)
    .fetch_all(&state.pool)
    .await?;

    let mut activity_map: HashMap<NaiveDate, (i32, i32)> = HashMap::new();
    for r in activity_rows {
        activity_map.insert(
            r.get("activity_date"),
            (r.get("xp_earned"), r.get("actions_count")),
        );
    }

    let today_xp = activity_map.get(&today).map(|(xp, _)| *xp).unwrap_or(0);
    let mut heatmap = Vec::with_capacity(84);
    for i in 0..84 {
        let d = start_date + Duration::days(i);
        let (xp, actions) = activity_map.get(&d).copied().unwrap_or((0, 0));
        heatmap.push(json!({
            "date": d.to_string(),
            "xp": xp,
            "actions": actions,
        }));
    }

    let stats_row = sqlx::query(
        r#"
        SELECT
            (SELECT COALESCE(SUM(actions_count), 0)::bigint FROM user_daily_activity WHERE user_id = $1) AS total_actions,
            (SELECT COUNT(*)::bigint FROM user_document_progress p JOIN documents d ON d.slug = p.document_slug
              WHERE p.user_id = $1 AND d.doc_type = 'chapter' AND p.status = 'gemeistert') AS chapters_mastered,
            (SELECT COUNT(*)::bigint FROM user_document_progress p JOIN documents d ON d.slug = p.document_slug
              WHERE p.user_id = $1 AND d.doc_type = 'chapter' AND p.status = 'gemeistert'
                AND d.subject_slug IN ('biologie', 'geografie')) AS bio_geo_mastered,
            (SELECT COUNT(*)::bigint FROM user_objective_checks WHERE user_id = $1 AND checked = true) AS objectives_checked,
            (SELECT COUNT(*)::bigint FROM flashcard_review_logs WHERE user_id = $1) AS flashcards_reviewed,
            (SELECT COUNT(*)::bigint FROM user_podcast_progress WHERE user_id = $1 AND completed = true) AS podcasts_completed,
            (SELECT COUNT(*)::bigint FROM fehlerprotokoll_entries WHERE user_id = $1 AND resolved = true) AS fehler_resolved,
            (SELECT COUNT(DISTINCT document_slug)::bigint FROM probetest_attempts WHERE user_id = $1) AS probetests_done,
            (SELECT COUNT(*)::bigint FROM user_sketches WHERE user_id = $1) AS sketches_saved
        "#,
    )
    .bind(user_id)
    .fetch_one(&state.pool)
    .await?;

    let saved_rows = sqlx::query(
        "SELECT achievement_id, unlocked_at::text AS unlocked_at FROM user_achievements WHERE user_id = $1",
    )
    .bind(user_id)
    .fetch_all(&state.pool)
    .await?;

    let mut existing_map: HashMap<String, String> = HashMap::new();
    let mut existing_set: HashSet<String> = HashSet::new();
    for r in saved_rows {
        let id: String = r.get("achievement_id");
        let at: String = r.get("unlocked_at");
        existing_set.insert(id.clone());
        existing_map.insert(id, at);
    }

    let metrics = AchievementMetrics {
        total_actions: stats_row.get("total_actions"),
        total_xp,
        current_streak,
        longest_streak,
        chapters_mastered: stats_row.get("chapters_mastered"),
        bio_geo_mastered: stats_row.get("bio_geo_mastered"),
        objectives_checked: stats_row.get("objectives_checked"),
        flashcards_reviewed: stats_row.get("flashcards_reviewed"),
        podcasts_completed: stats_row.get("podcasts_completed"),
        fehler_resolved: stats_row.get("fehler_resolved"),
        probetests_done: stats_row.get("probetests_done"),
        sketches_saved: stats_row.get("sketches_saved"),
        labs_used: if existing_set.contains("drei_d_entdecker") {
            1
        } else {
            0
        },
        daily_plans_done: if existing_set.contains("tagesplan_komplett") {
            1
        } else {
            0
        },
        focus_blocks_done: 0,
    };

    let achievements = evaluate_achievements(&metrics, &existing_map);
    if persist_unlocks {
        let newly_unlocked = newly_unlocked_ids(&achievements, &existing_set);
        for id in newly_unlocked {
            let _ = sqlx::query(
                "INSERT INTO user_achievements (user_id, achievement_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
            )
            .bind(user_id)
            .bind(id)
            .execute(&state.pool)
            .await;
        }
    }

    let lvl = compute_level(total_xp);
    let unlocked_achievements: Vec<&'static str> = achievements
        .iter()
        .filter(|a| a.unlocked)
        .map(|a| a.id)
        .collect();

    Ok(json!({
        "total_xp": total_xp,
        "level": lvl.level,
        "level_title": lvl.level_title,
        "current_level_xp": lvl.current_level_xp,
        "next_level_xp": lvl.next_level_xp,
        "current_streak": current_streak,
        "longest_streak": longest_streak,
        "today_xp": today_xp,
        "daily_xp_goal": daily_xp_goal,
        "heatmap": heatmap,
        "achievements": achievements,
        "unlocked_achievements": unlocked_achievements,
    }))
}

#[cfg(test)]
mod tests {
    use super::{truncate_ref_id, DAILY_EVENT_COUNT_SQL, DAILY_REVIEW_COUNT_SQL, DB_TODAY_SQL};

    #[test]
    fn daily_counts_use_db_current_date_boundary() {
        assert_eq!(DB_TODAY_SQL, "SELECT CURRENT_DATE");
        assert!(DAILY_REVIEW_COUNT_SQL.contains("reviewed_at::date = CURRENT_DATE"));
        assert!(!DAILY_REVIEW_COUNT_SQL.contains("::date = $"));
        assert!(DAILY_EVENT_COUNT_SQL.contains("created_at::date = CURRENT_DATE"));
        assert!(!DAILY_EVENT_COUNT_SQL.contains("::date = $"));
    }

    #[test]
    fn truncate_ref_id_handles_multibyte_utf8_without_panicking() {
        let emoji = "🎯".repeat(60); // 240 bytes, 60 chars
        assert_eq!(
            truncate_ref_id(Some(&emoji)).as_deref(),
            Some(emoji.as_str())
        );

        let long_utf8 = format!("{}äöü{}", "a".repeat(126), "🧪".repeat(10));
        let truncated = truncate_ref_id(Some(&long_utf8)).expect("non-empty");
        assert_eq!(truncated.chars().count(), 128);
        assert!(truncated.ends_with("äö"));

        assert_eq!(truncate_ref_id(Some("   ")), None);
        assert_eq!(truncate_ref_id(None), None);
    }
}
