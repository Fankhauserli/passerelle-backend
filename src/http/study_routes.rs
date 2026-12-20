use crate::auth::session::ensure_user_milestones;
use crate::auth::RequireUser;
use crate::error::{AppError, AppResult};
use crate::study::grades::{combine_written_oral, round_to_half, swiss_grade_from_points};
use crate::study::sm2::{review_sm2, Sm2Rating, Sm2State};
use crate::AppState;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::routing::{get, patch, post, put};
use axum::{Json, Router};
use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::prelude::ToPrimitive;
use rust_decimal::Decimal;
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::Row;
use uuid::Uuid;

pub fn router() -> Router<AppState> {
    Router::new()
        // Progress, objectives, notes
        .route("/study/progress/{document_slug}", put(upsert_progress))
        .route("/study/objectives/{objective_id}", put(toggle_objective))
        .route("/study/notes/{document_slug}", put(upsert_note))
        // Milestones
        .route(
            "/study/milestones",
            get(list_milestones).post(create_milestone),
        )
        .route(
            "/study/milestones/{id}",
            patch(update_milestone).delete(delete_milestone),
        )
        // Flashcards
        .route("/study/flashcards/due", get(list_due_flashcards))
        .route(
            "/study/flashcards",
            get(list_flashcards).post(create_flashcard),
        )
        .route(
            "/study/flashcards/{id}",
            patch(update_flashcard).delete(delete_flashcard),
        )
        .route("/study/flashcards/{id}/review", post(review_user_flashcard))
        .route(
            "/study/flashcards/review-vault/{vault_id}",
            post(review_vault_flashcard),
        )
        // Fehlerprotokoll
        .route(
            "/study/fehlerprotokoll",
            get(list_fehler).post(create_fehler),
        )
        .route(
            "/study/fehlerprotokoll/{id}",
            patch(update_fehler).delete(delete_fehler),
        )
        // Lektüre
        .route("/study/lektuere", get(list_lektuere).post(create_lektuere))
        .route(
            "/study/lektuere/{id}",
            patch(update_lektuere).delete(delete_lektuere),
        )
        // Wochenreviews
        .route("/study/wochenreviews", get(list_wochenreviews))
        .route(
            "/study/wochenreviews/{iso_year}/{iso_week}",
            put(upsert_wochenreview).delete(delete_wochenreview),
        )
        // Probetest attempts
        .route("/probetests/{slug}/attempts", post(create_attempt))
        .route(
            "/probetests/{slug}/attempts/{attempt_id}",
            patch(update_attempt).delete(delete_attempt),
        )
        // Podcast playback position
        .route("/podcasts/{slug}/progress", put(upsert_podcast_progress))
}

fn f64_to_dec(val: Option<f64>, dp: u32) -> Option<Decimal> {
    val.and_then(|v| Decimal::from_f64_retain(v).map(|d| d.round_dp(dp)))
}

fn dec_to_f64(val: Option<Decimal>) -> Option<f64> {
    val.and_then(|d| d.to_f64())
}

// ---------------------------------------------------------------------------
// Progress / Objectives / Notes
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
struct ProgressBody {
    status: Option<String>,
    scroll_pct: Option<f64>,
}

async fn upsert_progress(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    Path(document_slug): Path<String>,
    Json(body): Json<ProgressBody>,
) -> AppResult<Json<Value>> {
    if let Some(ref st) = body.status {
        if !matches!(
            st.as_str(),
            "offen" | "in_arbeit" | "wiederholen" | "gemeistert"
        ) {
            return Err(AppError::Validation("invalid chapter status".into()));
        }
    }
    let scroll = body.scroll_pct.map(|v| v.clamp(0.0, 100.0));
    let scroll_dec = f64_to_dec(scroll, 2);

    let exists: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM documents WHERE slug = $1)")
        .bind(&document_slug)
        .fetch_one(&state.pool)
        .await?;
    if !exists {
        return Err(AppError::NotFound("document not found".into()));
    }

    let row = sqlx::query(
        r#"
        INSERT INTO user_document_progress (user_id, document_slug, status, scroll_pct, last_opened_at, completed_at)
        VALUES (
            $1, $2, COALESCE($3, 'offen'), COALESCE($4, 0), now(),
            CASE WHEN $3 = 'gemeistert' THEN now() ELSE NULL END
        )
        ON CONFLICT (user_id, document_slug) DO UPDATE SET
            status = COALESCE($3, user_document_progress.status),
            scroll_pct = COALESCE($4, user_document_progress.scroll_pct),
            last_opened_at = now(),
            completed_at = CASE
                WHEN $3 = 'gemeistert' THEN COALESCE(user_document_progress.completed_at, now())
                WHEN $3 IS NOT NULL THEN NULL
                ELSE user_document_progress.completed_at
            END
        RETURNING status, scroll_pct::float8 AS scroll_pct, last_opened_at, completed_at
        "#,
    )
    .bind(user.id)
    .bind(&document_slug)
    .bind(body.status.as_deref())
    .bind(scroll_dec)
    .fetch_one(&state.pool)
    .await?;

    Ok(Json(json!({
        "document_slug": document_slug,
        "status": row.get::<String, _>("status"),
        "scroll_pct": row.get::<f64, _>("scroll_pct"),
        "last_opened_at": row.get::<DateTime<Utc>, _>("last_opened_at"),
        "completed_at": row.get::<Option<DateTime<Utc>>, _>("completed_at"),
    })))
}

#[derive(Debug, Deserialize)]
struct ObjectiveToggleBody {
    checked: bool,
}

async fn toggle_objective(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    Path(objective_id): Path<Uuid>,
    Json(body): Json<ObjectiveToggleBody>,
) -> AppResult<Json<Value>> {
    let exists: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM chapter_objectives WHERE id = $1)")
            .bind(objective_id)
            .fetch_one(&state.pool)
            .await?;
    if !exists {
        return Err(AppError::NotFound("objective not found".into()));
    }

    sqlx::query(
        r#"
        INSERT INTO user_objective_checks (user_id, objective_id, checked, updated_at)
        VALUES ($1, $2, $3, now())
        ON CONFLICT (user_id, objective_id) DO UPDATE SET
            checked = EXCLUDED.checked,
            updated_at = now()
        "#,
    )
    .bind(user.id)
    .bind(objective_id)
    .bind(body.checked)
    .execute(&state.pool)
    .await?;

    Ok(Json(
        json!({ "objective_id": objective_id, "checked": body.checked }),
    ))
}

#[derive(Debug, Deserialize)]
struct NoteBody {
    body_markdown: String,
}

async fn upsert_note(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    Path(document_slug): Path<String>,
    Json(body): Json<NoteBody>,
) -> AppResult<Json<Value>> {
    if body.body_markdown.len() > 100 * 1024 {
        return Err(AppError::PayloadTooLarge(
            "note exceeds 100 KB limit".into(),
        ));
    }
    let exists: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM documents WHERE slug = $1)")
        .bind(&document_slug)
        .fetch_one(&state.pool)
        .await?;
    if !exists {
        return Err(AppError::NotFound("document not found".into()));
    }

    let updated_at: DateTime<Utc> = sqlx::query_scalar(
        r#"
        INSERT INTO user_notes (user_id, document_slug, body_markdown, updated_at)
        VALUES ($1, $2, $3, now())
        ON CONFLICT (user_id, document_slug) DO UPDATE SET
            body_markdown = EXCLUDED.body_markdown,
            updated_at = now()
        RETURNING updated_at
        "#,
    )
    .bind(user.id)
    .bind(&document_slug)
    .bind(&body.body_markdown)
    .fetch_one(&state.pool)
    .await?;

    Ok(Json(json!({
        "document_slug": document_slug,
        "body_markdown": body.body_markdown,
        "updated_at": updated_at,
    })))
}

// ---------------------------------------------------------------------------
// Milestones
// ---------------------------------------------------------------------------

async fn list_milestones(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
) -> AppResult<Json<Value>> {
    // No user/content DB writes on this GET: unmaterialized templates are unioned in memory;
    // the middleware's throttled session-activity touch (≤1 per 5 minutes) is the only write on reads.
    let rows = sqlx::query(
        r#"
        SELECT id, milestone_key, title, target_label, due_date, completed, completed_at, sort_order
        FROM user_milestones
        WHERE user_id = $1
        UNION ALL
        SELECT gen_random_uuid() AS id, mt.milestone_key, mt.title, mt.target_label, mt.due_date,
               false AS completed, NULL::timestamptz AS completed_at, mt.sort_order
        FROM milestone_templates mt
        WHERE NOT EXISTS (
            SELECT 1 FROM user_milestones um
            WHERE um.user_id = $1 AND um.milestone_key = mt.milestone_key
        )
        ORDER BY sort_order ASC, due_date ASC NULLS LAST, id ASC
        "#,
    )
    .bind(user.id)
    .fetch_all(&state.pool)
    .await?;

    let items: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            json!({
                "id": r.get::<Uuid, _>("id"),
                "milestone_key": r.get::<Option<String>, _>("milestone_key"),
                "title": r.get::<String, _>("title"),
                "target_label": r.get::<Option<String>, _>("target_label"),
                "due_date": r.get::<Option<NaiveDate>, _>("due_date"),
                "completed": r.get::<bool, _>("completed"),
                "completed_at": r.get::<Option<DateTime<Utc>>, _>("completed_at"),
                "sort_order": r.get::<i16, _>("sort_order"),
            })
        })
        .collect();
    Ok(Json(json!({ "milestones": items })))
}

#[derive(Debug, Deserialize)]
struct CreateMilestoneBody {
    title: String,
    target_label: Option<String>,
    due_date: Option<NaiveDate>,
}

async fn create_milestone(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    Json(body): Json<CreateMilestoneBody>,
) -> AppResult<impl IntoResponse> {
    if body.title.trim().is_empty() {
        return Err(AppError::Validation("title is required".into()));
    }
    ensure_user_milestones(&state.pool, user.id).await?;
    let r = sqlx::query(
        r#"
        INSERT INTO user_milestones (user_id, title, target_label, due_date, sort_order)
        VALUES ($1, $2, $3, $4, 100)
        RETURNING id, milestone_key, title, target_label, due_date, completed, completed_at, sort_order
        "#,
    )
    .bind(user.id)
    .bind(body.title.trim())
    .bind(body.target_label.as_deref())
    .bind(body.due_date)
    .fetch_one(&state.pool)
    .await?;

    Ok((
        StatusCode::CREATED,
        Json(json!({
            "id": r.get::<Uuid, _>("id"),
            "milestone_key": r.get::<Option<String>, _>("milestone_key"),
            "title": r.get::<String, _>("title"),
            "target_label": r.get::<Option<String>, _>("target_label"),
            "due_date": r.get::<Option<NaiveDate>, _>("due_date"),
            "completed": r.get::<bool, _>("completed"),
            "completed_at": r.get::<Option<DateTime<Utc>>, _>("completed_at"),
            "sort_order": r.get::<i16, _>("sort_order"),
        })),
    ))
}

#[derive(Debug, Deserialize)]
struct UpdateMilestoneBody {
    title: Option<String>,
    target_label: Option<String>,
    due_date: Option<NaiveDate>,
    completed: Option<bool>,
}

async fn update_milestone(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    Path(id): Path<Uuid>,
    Json(body): Json<UpdateMilestoneBody>,
) -> AppResult<Json<Value>> {
    let r = sqlx::query(
        r#"
        UPDATE user_milestones
        SET title = COALESCE($3, title),
            target_label = COALESCE($4, target_label),
            due_date = COALESCE($5, due_date),
            completed = COALESCE($6, completed),
            completed_at = CASE
                WHEN $6 = true THEN COALESCE(completed_at, now())
                WHEN $6 = false THEN NULL
                ELSE completed_at
            END
        WHERE id = $1 AND user_id = $2
        RETURNING id, milestone_key, title, target_label, due_date, completed, completed_at, sort_order
        "#,
    )
    .bind(id)
    .bind(user.id)
    .bind(body.title.as_deref())
    .bind(body.target_label.as_deref())
    .bind(body.due_date)
    .bind(body.completed)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::NotFound("milestone not found".into()))?;

    Ok(Json(json!({
        "id": r.get::<Uuid, _>("id"),
        "milestone_key": r.get::<Option<String>, _>("milestone_key"),
        "title": r.get::<String, _>("title"),
        "target_label": r.get::<Option<String>, _>("target_label"),
        "due_date": r.get::<Option<NaiveDate>, _>("due_date"),
        "completed": r.get::<bool, _>("completed"),
        "completed_at": r.get::<Option<DateTime<Utc>>, _>("completed_at"),
        "sort_order": r.get::<i16, _>("sort_order"),
    })))
}

async fn delete_milestone(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    Path(id): Path<Uuid>,
) -> AppResult<StatusCode> {
    let affected = sqlx::query("DELETE FROM user_milestones WHERE id = $1 AND user_id = $2")
        .bind(id)
        .bind(user.id)
        .execute(&state.pool)
        .await?
        .rows_affected();
    if affected == 0 {
        return Err(AppError::NotFound("milestone not found".into()));
    }
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------------------
// Flashcards (SM-2)
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
struct DueFlashcardQuery {
    subject: Option<String>,
    limit: Option<i64>,
}

async fn list_due_flashcards(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    Query(query): Query<DueFlashcardQuery>,
) -> AppResult<Json<Value>> {
    let limit = query.limit.unwrap_or(30).clamp(1, 200);
    let subj = query.subject.as_deref().filter(|s| !s.is_empty());

    let due_rows = sqlx::query(
        r#"
        SELECT id, vault_flashcard_id, subject_slug, document_slug, front_markdown, back_markdown,
               is_custom, repetitions, interval_days, ease_factor::float8 AS ease_factor,
               lapses, due_at, last_reviewed_at
        FROM user_flashcards
        WHERE user_id = $1 AND due_at <= now()
          AND ($2::text IS NULL OR subject_slug = $2)
        ORDER BY due_at ASC
        LIMIT $3
        "#,
    )
    .bind(user.id)
    .bind(subj)
    .bind(limit)
    .fetch_all(&state.pool)
    .await?;

    let mut cards: Vec<Value> = due_rows
        .into_iter()
        .map(|r| {
            json!({
                "id": r.get::<Uuid, _>("id"),
                "source": "user",
                "vault_flashcard_id": r.get::<Option<Uuid>, _>("vault_flashcard_id"),
                "subject_slug": r.get::<Option<String>, _>("subject_slug"),
                "document_slug": r.get::<Option<String>, _>("document_slug"),
                "front_markdown": r.get::<String, _>("front_markdown"),
                "back_markdown": r.get::<String, _>("back_markdown"),
                "is_custom": r.get::<bool, _>("is_custom"),
                "repetitions": r.get::<i32, _>("repetitions"),
                "interval_days": r.get::<i32, _>("interval_days"),
                "ease_factor": r.get::<f64, _>("ease_factor"),
                "lapses": r.get::<i32, _>("lapses"),
                "due_at": r.get::<DateTime<Utc>, _>("due_at"),
                "last_reviewed_at": r.get::<Option<DateTime<Utc>>, _>("last_reviewed_at"),
            })
        })
        .collect();

    let remaining = (limit - cards.len() as i64).max(0);
    if remaining > 0 {
        let new_rows = sqlx::query(
            r#"
            SELECT vf.id, vf.subject_slug, vf.document_slug, vf.front_markdown, vf.back_markdown
            FROM vault_flashcards vf
            WHERE ($2::text IS NULL OR vf.subject_slug = $2)
              AND NOT EXISTS (
                  SELECT 1 FROM user_flashcards uf
                  WHERE uf.user_id = $1 AND uf.vault_flashcard_id = vf.id
              )
            ORDER BY vf.document_slug ASC, vf.sort_order ASC
            LIMIT $3
            "#,
        )
        .bind(user.id)
        .bind(subj)
        .bind(remaining)
        .fetch_all(&state.pool)
        .await?;

        for r in new_rows {
            let vid: Uuid = r.get("id");
            cards.push(json!({
                "id": vid,
                "source": "vault",
                "vault_flashcard_id": vid,
                "subject_slug": r.get::<Option<String>, _>("subject_slug"),
                "document_slug": r.get::<Option<String>, _>("document_slug"),
                "front_markdown": r.get::<String, _>("front_markdown"),
                "back_markdown": r.get::<String, _>("back_markdown"),
                "is_custom": false,
                "repetitions": 0,
                "interval_days": 0,
                "ease_factor": 2.50,
                "lapses": 0,
                "due_at": null,
                "last_reviewed_at": null,
            }));
        }
    }

    let due_total: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM user_flashcards WHERE user_id = $1 AND due_at <= now() AND ($2::text IS NULL OR subject_slug = $2)",
    )
    .bind(user.id)
    .bind(subj)
    .fetch_one(&state.pool)
    .await?;

    let new_total: i64 = sqlx::query_scalar(
        r#"
        SELECT COUNT(*) FROM vault_flashcards vf
        WHERE ($2::text IS NULL OR vf.subject_slug = $2)
          AND NOT EXISTS (
              SELECT 1 FROM user_flashcards uf
              WHERE uf.user_id = $1 AND uf.vault_flashcard_id = vf.id
          )
        "#,
    )
    .bind(user.id)
    .bind(subj)
    .fetch_one(&state.pool)
    .await?;

    Ok(Json(json!({
        "due_total": due_total,
        "new_total": new_total,
        "cards": cards,
    })))
}

#[derive(Debug, Deserialize)]
struct ListFlashcardsQuery {
    subject: Option<String>,
    q: Option<String>,
}

async fn list_flashcards(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    Query(query): Query<ListFlashcardsQuery>,
) -> AppResult<Json<Value>> {
    let subj = query.subject.as_deref().filter(|s| !s.is_empty());
    let q_like = query
        .q
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("%{}%", s.to_lowercase()));

    let vault_rows = sqlx::query(
        r#"
        SELECT vf.id AS vault_id, uf.id AS user_card_id, vf.subject_slug, vf.document_slug,
               vf.front_markdown, vf.back_markdown,
               COALESCE(uf.repetitions, 0) AS repetitions,
               COALESCE(uf.interval_days, 0) AS interval_days,
               COALESCE(uf.ease_factor::float8, 2.50) AS ease_factor,
               uf.due_at
        FROM vault_flashcards vf
        LEFT JOIN user_flashcards uf ON uf.vault_flashcard_id = vf.id AND uf.user_id = $1
        WHERE ($2::text IS NULL OR vf.subject_slug = $2)
          AND ($3::text IS NULL OR lower(vf.front_markdown) LIKE $3 OR lower(vf.back_markdown) LIKE $3)
        ORDER BY vf.document_slug ASC, vf.sort_order ASC
        "#,
    )
    .bind(user.id)
    .bind(subj)
    .bind(q_like.as_deref())
    .fetch_all(&state.pool)
    .await?;

    let custom_rows = sqlx::query(
        r#"
        SELECT id, subject_slug, document_slug, front_markdown, back_markdown,
               repetitions, interval_days, ease_factor::float8 AS ease_factor, due_at
        FROM user_flashcards
        WHERE user_id = $1 AND is_custom = true
          AND ($2::text IS NULL OR subject_slug = $2)
          AND ($3::text IS NULL OR lower(front_markdown) LIKE $3 OR lower(back_markdown) LIKE $3)
        ORDER BY created_at DESC
        "#,
    )
    .bind(user.id)
    .bind(subj)
    .bind(q_like.as_deref())
    .fetch_all(&state.pool)
    .await?;

    let mut cards: Vec<Value> = custom_rows
        .into_iter()
        .map(|r| {
            json!({
                "id": r.get::<Uuid, _>("id"),
                "source": "user",
                "is_custom": true,
                "vault_flashcard_id": null,
                "subject_slug": r.get::<Option<String>, _>("subject_slug"),
                "document_slug": r.get::<Option<String>, _>("document_slug"),
                "front_markdown": r.get::<String, _>("front_markdown"),
                "back_markdown": r.get::<String, _>("back_markdown"),
                "repetitions": r.get::<i32, _>("repetitions"),
                "interval_days": r.get::<i32, _>("interval_days"),
                "ease_factor": r.get::<f64, _>("ease_factor"),
                "due_at": r.get::<DateTime<Utc>, _>("due_at"),
            })
        })
        .collect();

    for r in vault_rows {
        let user_card_id: Option<Uuid> = r.get("user_card_id");
        let vault_id: Uuid = r.get("vault_id");
        cards.push(json!({
            "id": user_card_id.unwrap_or(vault_id),
            "source": if user_card_id.is_some() { "user" } else { "vault" },
            "is_custom": false,
            "vault_flashcard_id": vault_id,
            "subject_slug": r.get::<Option<String>, _>("subject_slug"),
            "document_slug": r.get::<Option<String>, _>("document_slug"),
            "front_markdown": r.get::<String, _>("front_markdown"),
            "back_markdown": r.get::<String, _>("back_markdown"),
            "repetitions": r.get::<i32, _>("repetitions"),
            "interval_days": r.get::<i32, _>("interval_days"),
            "ease_factor": r.get::<f64, _>("ease_factor"),
            "due_at": r.get::<Option<DateTime<Utc>>, _>("due_at"),
        }));
    }

    Ok(Json(json!({ "cards": cards })))
}

#[derive(Debug, Deserialize)]
struct CreateFlashcardBody {
    subject_slug: String,
    document_slug: Option<String>,
    front_markdown: String,
    back_markdown: String,
}

async fn create_flashcard(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    Json(body): Json<CreateFlashcardBody>,
) -> AppResult<impl IntoResponse> {
    if body.front_markdown.trim().is_empty() || body.back_markdown.trim().is_empty() {
        return Err(AppError::Validation(
            "front_markdown and back_markdown are required".into(),
        ));
    }
    let r = sqlx::query(
        r#"
        INSERT INTO user_flashcards (user_id, subject_slug, document_slug, front_markdown, back_markdown, is_custom)
        VALUES ($1, $2, $3, $4, $5, true)
        RETURNING id, subject_slug, document_slug, front_markdown, back_markdown, is_custom,
                  repetitions, interval_days, ease_factor::float8 AS ease_factor, lapses, due_at
        "#,
    )
    .bind(user.id)
    .bind(&body.subject_slug)
    .bind(body.document_slug.as_deref())
    .bind(body.front_markdown.trim())
    .bind(body.back_markdown.trim())
    .fetch_one(&state.pool)
    .await?;

    Ok((
        StatusCode::CREATED,
        Json(json!({
            "id": r.get::<Uuid, _>("id"),
            "subject_slug": r.get::<Option<String>, _>("subject_slug"),
            "document_slug": r.get::<Option<String>, _>("document_slug"),
            "front_markdown": r.get::<String, _>("front_markdown"),
            "back_markdown": r.get::<String, _>("back_markdown"),
            "is_custom": r.get::<bool, _>("is_custom"),
            "repetitions": r.get::<i32, _>("repetitions"),
            "interval_days": r.get::<i32, _>("interval_days"),
            "ease_factor": r.get::<f64, _>("ease_factor"),
            "lapses": r.get::<i32, _>("lapses"),
            "due_at": r.get::<DateTime<Utc>, _>("due_at"),
        })),
    ))
}

#[derive(Debug, Deserialize)]
struct UpdateFlashcardBody {
    front_markdown: Option<String>,
    back_markdown: Option<String>,
}

async fn update_flashcard(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    Path(id): Path<Uuid>,
    Json(body): Json<UpdateFlashcardBody>,
) -> AppResult<Json<Value>> {
    let r = sqlx::query(
        r#"
        UPDATE user_flashcards
        SET front_markdown = COALESCE($3, front_markdown),
            back_markdown = COALESCE($4, back_markdown)
        WHERE id = $1 AND user_id = $2 AND is_custom = true
        RETURNING id, subject_slug, document_slug, front_markdown, back_markdown, is_custom
        "#,
    )
    .bind(id)
    .bind(user.id)
    .bind(body.front_markdown.as_deref())
    .bind(body.back_markdown.as_deref())
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::NotFound("custom flashcard not found".into()))?;

    Ok(Json(json!({
        "id": r.get::<Uuid, _>("id"),
        "subject_slug": r.get::<Option<String>, _>("subject_slug"),
        "document_slug": r.get::<Option<String>, _>("document_slug"),
        "front_markdown": r.get::<String, _>("front_markdown"),
        "back_markdown": r.get::<String, _>("back_markdown"),
        "is_custom": r.get::<bool, _>("is_custom"),
    })))
}

async fn delete_flashcard(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    Path(id): Path<Uuid>,
) -> AppResult<StatusCode> {
    let affected = sqlx::query(
        "DELETE FROM user_flashcards WHERE id = $1 AND user_id = $2 AND is_custom = true",
    )
    .bind(id)
    .bind(user.id)
    .execute(&state.pool)
    .await?
    .rows_affected();
    if affected == 0 {
        return Err(AppError::NotFound("custom flashcard not found".into()));
    }
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Debug, Deserialize)]
struct ReviewBody {
    rating: i16,
}

async fn review_user_flashcard(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    Path(id): Path<Uuid>,
    Json(body): Json<ReviewBody>,
) -> AppResult<Json<Value>> {
    let rating = Sm2Rating::from_i16(body.rating)
        .ok_or_else(|| AppError::Validation("rating must be 1, 3, 4, or 5".into()))?;

    // Check if id refers directly to user_flashcards; otherwise lazily materialize from vault_flashcards
    let existing = sqlx::query("SELECT id FROM user_flashcards WHERE id = $1 AND user_id = $2")
        .bind(id)
        .bind(user.id)
        .fetch_optional(&state.pool)
        .await?;

    let target_id = if existing.is_some() {
        id
    } else {
        materialize_vault_card(&state, user.id, id).await?
    };

    apply_sm2_review(&state, user.id, target_id, rating).await
}

async fn review_vault_flashcard(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    Path(vault_id): Path<Uuid>,
    Json(body): Json<ReviewBody>,
) -> AppResult<Json<Value>> {
    let rating = Sm2Rating::from_i16(body.rating)
        .ok_or_else(|| AppError::Validation("rating must be 1, 3, 4, or 5".into()))?;
    let target_id = materialize_vault_card(&state, user.id, vault_id).await?;
    apply_sm2_review(&state, user.id, target_id, rating).await
}

async fn materialize_vault_card(
    state: &AppState,
    user_id: Uuid,
    vault_id: Uuid,
) -> AppResult<Uuid> {
    let vf = sqlx::query(
        "SELECT id, subject_slug, document_slug, front_markdown, back_markdown FROM vault_flashcards WHERE id = $1",
    )
    .bind(vault_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::NotFound("flashcard not found".into()))?;

    sqlx::query(
        r#"
        INSERT INTO user_flashcards (user_id, vault_flashcard_id, subject_slug, document_slug, front_markdown, back_markdown, is_custom)
        VALUES ($1, $2, $3, $4, $5, $6, false)
        ON CONFLICT (user_id, vault_flashcard_id) DO NOTHING
        "#,
    )
    .bind(user_id)
    .bind(vault_id)
    .bind(vf.get::<Option<String>, _>("subject_slug"))
    .bind(vf.get::<Option<String>, _>("document_slug"))
    .bind(vf.get::<String, _>("front_markdown"))
    .bind(vf.get::<String, _>("back_markdown"))
    .execute(&state.pool)
    .await?;

    let uid: Uuid = sqlx::query_scalar(
        "SELECT id FROM user_flashcards WHERE user_id = $1 AND vault_flashcard_id = $2",
    )
    .bind(user_id)
    .bind(vault_id)
    .fetch_one(&state.pool)
    .await?;

    Ok(uid)
}

async fn apply_sm2_review(
    state: &AppState,
    user_id: Uuid,
    card_id: Uuid,
    rating: Sm2Rating,
) -> AppResult<Json<Value>> {
    let mut tx = state.pool.begin().await?;
    let row = sqlx::query(
        r#"
        SELECT repetitions, interval_days, ease_factor::float8 AS ease_factor, lapses
        FROM user_flashcards
        WHERE id = $1 AND user_id = $2
        FOR UPDATE
        "#,
    )
    .bind(card_id)
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::NotFound("flashcard not found".into()))?;

    let prev = Sm2State {
        repetitions: row.get("repetitions"),
        interval_days: row.get("interval_days"),
        ease_factor: row.get("ease_factor"),
        lapses: row.get("lapses"),
    };
    let outcome = review_sm2(prev, rating, Utc::now());

    let new_ef_dec = Decimal::from_f64_retain(outcome.state.ease_factor)
        .unwrap_or(Decimal::new(250, 2))
        .round_dp(2);
    let prev_ef_dec = Decimal::from_f64_retain(prev.ease_factor)
        .unwrap_or(Decimal::new(250, 2))
        .round_dp(2);

    sqlx::query(
        r#"
        UPDATE user_flashcards
        SET repetitions = $3,
            interval_days = $4,
            ease_factor = $5,
            lapses = $6,
            due_at = $7,
            last_reviewed_at = now()
        WHERE id = $1 AND user_id = $2
        "#,
    )
    .bind(card_id)
    .bind(user_id)
    .bind(outcome.state.repetitions)
    .bind(outcome.state.interval_days)
    .bind(new_ef_dec)
    .bind(outcome.state.lapses)
    .bind(outcome.due_at)
    .execute(&mut *tx)
    .await?;

    sqlx::query(
        r#"
        INSERT INTO flashcard_review_logs
            (user_id, user_flashcard_id, rating, prev_interval_days, new_interval_days, prev_ease_factor, new_ease_factor)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        "#,
    )
    .bind(user_id)
    .bind(card_id)
    .bind(rating as i16)
    .bind(prev.interval_days)
    .bind(outcome.state.interval_days)
    .bind(prev_ef_dec)
    .bind(new_ef_dec)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;

    Ok(Json(json!({
        "id": card_id,
        "rating": rating as i16,
        "repetitions": outcome.state.repetitions,
        "interval_days": outcome.state.interval_days,
        "ease_factor": outcome.state.ease_factor,
        "lapses": outcome.state.lapses,
        "due_at": outcome.due_at,
    })))
}

// ---------------------------------------------------------------------------
// Fehlerprotokoll CRUD
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
struct FehlerQuery {
    subject: Option<String>,
    resolved: Option<bool>,
}

async fn list_fehler(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    Query(query): Query<FehlerQuery>,
) -> AppResult<Json<Value>> {
    let rows = sqlx::query(
        r#"
        SELECT id, occurred_on, subject_slug, document_slug, probetest_attempt_id,
               task_ref, error_category, what_went_wrong, correct_principle,
               resolved, resolved_at, created_at, updated_at
        FROM fehlerprotokoll_entries
        WHERE user_id = $1
          AND ($2::text IS NULL OR subject_slug = $2)
          AND ($3::bool IS NULL OR resolved = $3)
        ORDER BY resolved ASC, occurred_on DESC, created_at DESC
        "#,
    )
    .bind(user.id)
    .bind(query.subject.as_deref().filter(|s| !s.is_empty()))
    .bind(query.resolved)
    .fetch_all(&state.pool)
    .await?;

    let entries: Vec<Value> = rows.into_iter().map(fehler_row_to_json).collect();
    Ok(Json(json!({ "entries": entries })))
}

fn fehler_row_to_json(r: sqlx::postgres::PgRow) -> Value {
    json!({
        "id": r.get::<Uuid, _>("id"),
        "occurred_on": r.get::<NaiveDate, _>("occurred_on"),
        "subject_slug": r.get::<String, _>("subject_slug"),
        "document_slug": r.get::<Option<String>, _>("document_slug"),
        "probetest_attempt_id": r.get::<Option<Uuid>, _>("probetest_attempt_id"),
        "task_ref": r.get::<String, _>("task_ref"),
        "error_category": r.get::<String, _>("error_category"),
        "what_went_wrong": r.get::<String, _>("what_went_wrong"),
        "correct_principle": r.get::<String, _>("correct_principle"),
        "resolved": r.get::<bool, _>("resolved"),
        "resolved_at": r.get::<Option<DateTime<Utc>>, _>("resolved_at"),
        "created_at": r.get::<DateTime<Utc>, _>("created_at"),
        "updated_at": r.get::<DateTime<Utc>, _>("updated_at"),
    })
}

#[derive(Debug, Deserialize)]
struct CreateFehlerBody {
    occurred_on: Option<NaiveDate>,
    subject_slug: String,
    document_slug: Option<String>,
    probetest_attempt_id: Option<Uuid>,
    task_ref: String,
    error_category: String,
    what_went_wrong: String,
    correct_principle: String,
}

async fn create_fehler(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    Json(body): Json<CreateFehlerBody>,
) -> AppResult<impl IntoResponse> {
    if !matches!(
        body.error_category.as_str(),
        "wissensluecke" | "fluechtigkeit" | "zeit" | "lesefehler"
    ) {
        return Err(AppError::Validation("invalid error_category".into()));
    }
    if let Some(attempt_id) = body.probetest_attempt_id {
        let owns_attempt: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM probetest_attempts WHERE id = $1 AND user_id = $2)",
        )
        .bind(attempt_id)
        .bind(user.id)
        .fetch_one(&state.pool)
        .await?;
        if !owns_attempt {
            return Err(AppError::NotFound("probetest attempt not found".into()));
        }
    }

    let occurred_on = body.occurred_on.unwrap_or_else(|| Utc::now().date_naive());
    let row = sqlx::query(
        r#"
        INSERT INTO fehlerprotokoll_entries (
            user_id, occurred_on, subject_slug, document_slug, probetest_attempt_id,
            task_ref, error_category, what_went_wrong, correct_principle
        )
        VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9)
        RETURNING id, occurred_on, subject_slug, document_slug, probetest_attempt_id,
                  task_ref, error_category, what_went_wrong, correct_principle,
                  resolved, resolved_at, created_at, updated_at
        "#,
    )
    .bind(user.id)
    .bind(occurred_on)
    .bind(&body.subject_slug)
    .bind(body.document_slug.as_deref())
    .bind(body.probetest_attempt_id)
    .bind(body.task_ref.trim())
    .bind(&body.error_category)
    .bind(body.what_went_wrong.trim())
    .bind(body.correct_principle.trim())
    .fetch_one(&state.pool)
    .await?;

    Ok((StatusCode::CREATED, Json(fehler_row_to_json(row))))
}

#[derive(Debug, Deserialize)]
struct UpdateFehlerBody {
    occurred_on: Option<NaiveDate>,
    subject_slug: Option<String>,
    document_slug: Option<String>,
    task_ref: Option<String>,
    error_category: Option<String>,
    what_went_wrong: Option<String>,
    correct_principle: Option<String>,
    resolved: Option<bool>,
}

async fn update_fehler(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    Path(id): Path<Uuid>,
    Json(body): Json<UpdateFehlerBody>,
) -> AppResult<Json<Value>> {
    if let Some(ref cat) = body.error_category {
        if !matches!(
            cat.as_str(),
            "wissensluecke" | "fluechtigkeit" | "zeit" | "lesefehler"
        ) {
            return Err(AppError::Validation("invalid error_category".into()));
        }
    }
    let row = sqlx::query(
        r#"
        UPDATE fehlerprotokoll_entries
        SET occurred_on = COALESCE($3, occurred_on),
            subject_slug = COALESCE($4, subject_slug),
            document_slug = COALESCE($5, document_slug),
            task_ref = COALESCE($6, task_ref),
            error_category = COALESCE($7, error_category),
            what_went_wrong = COALESCE($8, what_went_wrong),
            correct_principle = COALESCE($9, correct_principle),
            resolved = COALESCE($10, resolved),
            resolved_at = CASE
                WHEN $10 = true THEN COALESCE(resolved_at, now())
                WHEN $10 = false THEN NULL
                ELSE resolved_at
            END,
            updated_at = now()
        WHERE id = $1 AND user_id = $2
        RETURNING id, occurred_on, subject_slug, document_slug, probetest_attempt_id,
                  task_ref, error_category, what_went_wrong, correct_principle,
                  resolved, resolved_at, created_at, updated_at
        "#,
    )
    .bind(id)
    .bind(user.id)
    .bind(body.occurred_on)
    .bind(body.subject_slug.as_deref())
    .bind(body.document_slug.as_deref())
    .bind(body.task_ref.as_deref())
    .bind(body.error_category.as_deref())
    .bind(body.what_went_wrong.as_deref())
    .bind(body.correct_principle.as_deref())
    .bind(body.resolved)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::NotFound("fehlerprotokoll entry not found".into()))?;

    Ok(Json(fehler_row_to_json(row)))
}

async fn delete_fehler(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    Path(id): Path<Uuid>,
) -> AppResult<StatusCode> {
    let affected =
        sqlx::query("DELETE FROM fehlerprotokoll_entries WHERE id = $1 AND user_id = $2")
            .bind(id)
            .bind(user.id)
            .execute(&state.pool)
            .await?
            .rows_affected();
    if affected == 0 {
        return Err(AppError::NotFound("fehlerprotokoll entry not found".into()));
    }
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------------------
// Lektüre CRUD
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
struct LektuereQuery {
    subject: Option<String>,
    status: Option<String>,
}

async fn list_lektuere(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    Query(query): Query<LektuereQuery>,
) -> AppResult<Json<Value>> {
    let rows = sqlx::query(
        r#"
        SELECT id, subject_slug, title, author, year, epoch, genre, status,
               pages_read, pages_total, historical_context, summary_markdown,
               characters_markdown, themes_markdown, style_markdown,
               quotes_json, oral_questions_json, created_at, updated_at
        FROM lektuere_books
        WHERE user_id = $1
          AND ($2::text IS NULL OR subject_slug = $2)
          AND ($3::text IS NULL OR status = $3)
        ORDER BY updated_at DESC
        "#,
    )
    .bind(user.id)
    .bind(query.subject.as_deref().filter(|s| !s.is_empty()))
    .bind(query.status.as_deref().filter(|s| !s.is_empty()))
    .fetch_all(&state.pool)
    .await?;

    let books: Vec<Value> = rows.into_iter().map(lektuere_row_to_json).collect();
    Ok(Json(json!({ "books": books })))
}

fn lektuere_row_to_json(r: sqlx::postgres::PgRow) -> Value {
    json!({
        "id": r.get::<Uuid, _>("id"),
        "subject_slug": r.get::<String, _>("subject_slug"),
        "title": r.get::<String, _>("title"),
        "author": r.get::<String, _>("author"),
        "year": r.get::<Option<String>, _>("year"),
        "epoch": r.get::<Option<String>, _>("epoch"),
        "genre": r.get::<Option<String>, _>("genre"),
        "status": r.get::<String, _>("status"),
        "pages_read": r.get::<i32, _>("pages_read"),
        "pages_total": r.get::<Option<i32>, _>("pages_total"),
        "historical_context": r.get::<String, _>("historical_context"),
        "summary_markdown": r.get::<String, _>("summary_markdown"),
        "characters_markdown": r.get::<String, _>("characters_markdown"),
        "themes_markdown": r.get::<String, _>("themes_markdown"),
        "style_markdown": r.get::<String, _>("style_markdown"),
        "quotes_json": r.get::<Value, _>("quotes_json"),
        "oral_questions_json": r.get::<Value, _>("oral_questions_json"),
        "created_at": r.get::<DateTime<Utc>, _>("created_at"),
        "updated_at": r.get::<DateTime<Utc>, _>("updated_at"),
    })
}

#[derive(Debug, Deserialize)]
struct CreateLektuereBody {
    subject_slug: String,
    title: String,
    author: String,
    year: Option<String>,
    epoch: Option<String>,
    genre: Option<String>,
    status: Option<String>,
    pages_read: Option<i32>,
    pages_total: Option<i32>,
    historical_context: Option<String>,
    summary_markdown: Option<String>,
    characters_markdown: Option<String>,
    themes_markdown: Option<String>,
    style_markdown: Option<String>,
    quotes_json: Option<Value>,
    oral_questions_json: Option<Value>,
}

async fn create_lektuere(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    Json(body): Json<CreateLektuereBody>,
) -> AppResult<impl IntoResponse> {
    if !matches!(body.subject_slug.as_str(), "deutsch" | "englisch") {
        return Err(AppError::Validation(
            "subject_slug must be 'deutsch' or 'englisch'".into(),
        ));
    }
    let status = body.status.as_deref().unwrap_or("offen");
    if !matches!(status, "offen" | "lesen" | "fertig" | "wiederholen") {
        return Err(AppError::Validation("invalid book status".into()));
    }
    let row = sqlx::query(
        r#"
        INSERT INTO lektuere_books (
            user_id, subject_slug, title, author, year, epoch, genre, status,
            pages_read, pages_total, historical_context, summary_markdown,
            characters_markdown, themes_markdown, style_markdown,
            quotes_json, oral_questions_json
        )
        VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17)
        RETURNING id, subject_slug, title, author, year, epoch, genre, status,
                  pages_read, pages_total, historical_context, summary_markdown,
                  characters_markdown, themes_markdown, style_markdown,
                  quotes_json, oral_questions_json, created_at, updated_at
        "#,
    )
    .bind(user.id)
    .bind(&body.subject_slug)
    .bind(body.title.trim())
    .bind(body.author.trim())
    .bind(body.year.as_deref())
    .bind(body.epoch.as_deref())
    .bind(body.genre.as_deref())
    .bind(status)
    .bind(body.pages_read.unwrap_or(0).max(0))
    .bind(body.pages_total)
    .bind(body.historical_context.as_deref().unwrap_or(""))
    .bind(body.summary_markdown.as_deref().unwrap_or(""))
    .bind(body.characters_markdown.as_deref().unwrap_or(""))
    .bind(body.themes_markdown.as_deref().unwrap_or(""))
    .bind(body.style_markdown.as_deref().unwrap_or(""))
    .bind(body.quotes_json.unwrap_or_else(|| json!([])))
    .bind(body.oral_questions_json.unwrap_or_else(|| json!([])))
    .fetch_one(&state.pool)
    .await?;

    Ok((StatusCode::CREATED, Json(lektuere_row_to_json(row))))
}

#[derive(Debug, Deserialize)]
struct UpdateLektuereBody {
    title: Option<String>,
    author: Option<String>,
    year: Option<String>,
    epoch: Option<String>,
    genre: Option<String>,
    status: Option<String>,
    pages_read: Option<i32>,
    pages_total: Option<i32>,
    historical_context: Option<String>,
    summary_markdown: Option<String>,
    characters_markdown: Option<String>,
    themes_markdown: Option<String>,
    style_markdown: Option<String>,
    quotes_json: Option<Value>,
    oral_questions_json: Option<Value>,
}

async fn update_lektuere(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    Path(id): Path<Uuid>,
    Json(body): Json<UpdateLektuereBody>,
) -> AppResult<Json<Value>> {
    if let Some(ref st) = body.status {
        if !matches!(st.as_str(), "offen" | "lesen" | "fertig" | "wiederholen") {
            return Err(AppError::Validation("invalid book status".into()));
        }
    }
    let row = sqlx::query(
        r#"
        UPDATE lektuere_books
        SET title = COALESCE($3, title),
            author = COALESCE($4, author),
            year = COALESCE($5, year),
            epoch = COALESCE($6, epoch),
            genre = COALESCE($7, genre),
            status = COALESCE($8, status),
            pages_read = COALESCE($9, pages_read),
            pages_total = COALESCE($10, pages_total),
            historical_context = COALESCE($11, historical_context),
            summary_markdown = COALESCE($12, summary_markdown),
            characters_markdown = COALESCE($13, characters_markdown),
            themes_markdown = COALESCE($14, themes_markdown),
            style_markdown = COALESCE($15, style_markdown),
            quotes_json = COALESCE($16, quotes_json),
            oral_questions_json = COALESCE($17, oral_questions_json),
            updated_at = now()
        WHERE id = $1 AND user_id = $2
        RETURNING id, subject_slug, title, author, year, epoch, genre, status,
                  pages_read, pages_total, historical_context, summary_markdown,
                  characters_markdown, themes_markdown, style_markdown,
                  quotes_json, oral_questions_json, created_at, updated_at
        "#,
    )
    .bind(id)
    .bind(user.id)
    .bind(body.title.as_deref())
    .bind(body.author.as_deref())
    .bind(body.year.as_deref())
    .bind(body.epoch.as_deref())
    .bind(body.genre.as_deref())
    .bind(body.status.as_deref())
    .bind(body.pages_read)
    .bind(body.pages_total)
    .bind(body.historical_context.as_deref())
    .bind(body.summary_markdown.as_deref())
    .bind(body.characters_markdown.as_deref())
    .bind(body.themes_markdown.as_deref())
    .bind(body.style_markdown.as_deref())
    .bind(body.quotes_json.as_ref())
    .bind(body.oral_questions_json.as_ref())
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::NotFound("book not found".into()))?;

    Ok(Json(lektuere_row_to_json(row)))
}

async fn delete_lektuere(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    Path(id): Path<Uuid>,
) -> AppResult<StatusCode> {
    let affected = sqlx::query("DELETE FROM lektuere_books WHERE id = $1 AND user_id = $2")
        .bind(id)
        .bind(user.id)
        .execute(&state.pool)
        .await?
        .rows_affected();
    if affected == 0 {
        return Err(AppError::NotFound("book not found".into()));
    }
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------------------
// Wochenreviews CRUD
// ---------------------------------------------------------------------------

async fn list_wochenreviews(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
) -> AppResult<Json<Value>> {
    let rows = sqlx::query(
        r#"
        SELECT id, iso_year, iso_week, hours_logged::float8 AS hours_logged,
               hours_target::float8 AS hours_target, pages_read, completed_chapters,
               went_well, hurdles, priorities_json, updated_at
        FROM wochenreviews
        WHERE user_id = $1
        ORDER BY iso_year DESC, iso_week DESC
        "#,
    )
    .bind(user.id)
    .fetch_all(&state.pool)
    .await?;

    let reviews: Vec<Value> = rows.into_iter().map(wochenreview_row_to_json).collect();
    Ok(Json(json!({ "reviews": reviews })))
}

fn wochenreview_row_to_json(r: sqlx::postgres::PgRow) -> Value {
    json!({
        "id": r.get::<Uuid, _>("id"),
        "iso_year": r.get::<i16, _>("iso_year"),
        "iso_week": r.get::<i16, _>("iso_week"),
        "hours_logged": r.get::<f64, _>("hours_logged"),
        "hours_target": r.get::<f64, _>("hours_target"),
        "pages_read": r.get::<i32, _>("pages_read"),
        "completed_chapters": r.get::<Vec<String>, _>("completed_chapters"),
        "went_well": r.get::<String, _>("went_well"),
        "hurdles": r.get::<String, _>("hurdles"),
        "priorities_json": r.get::<Value, _>("priorities_json"),
        "updated_at": r.get::<DateTime<Utc>, _>("updated_at"),
    })
}

#[derive(Debug, Deserialize)]
struct UpsertWochenreviewBody {
    hours_logged: Option<f64>,
    hours_target: Option<f64>,
    pages_read: Option<i32>,
    completed_chapters: Option<Vec<String>>,
    went_well: Option<String>,
    hurdles: Option<String>,
    priorities_json: Option<Value>,
}

async fn upsert_wochenreview(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    Path((iso_year, iso_week)): Path<(i16, i16)>,
    Json(body): Json<UpsertWochenreviewBody>,
) -> AppResult<Json<Value>> {
    if !(2020..=2100).contains(&iso_year) {
        return Err(AppError::Validation(
            "iso_year must be between 2020 and 2100".into(),
        ));
    }
    if !(1..=53).contains(&iso_week) {
        return Err(AppError::Validation(
            "iso_week must be between 1 and 53".into(),
        ));
    }
    let hours_logged =
        f64_to_dec(Some(body.hours_logged.unwrap_or(0.0).max(0.0)), 2).unwrap_or(Decimal::ZERO);
    let hours_target = f64_to_dec(Some(body.hours_target.unwrap_or(22.0).max(0.0)), 2)
        .unwrap_or(Decimal::new(2200, 2));

    let row = sqlx::query(
        r#"
        INSERT INTO wochenreviews (
            user_id, iso_year, iso_week, hours_logged, hours_target, pages_read,
            completed_chapters, went_well, hurdles, priorities_json, updated_at
        )
        VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,now())
        ON CONFLICT (user_id, iso_year, iso_week) DO UPDATE SET
            hours_logged = EXCLUDED.hours_logged,
            hours_target = EXCLUDED.hours_target,
            pages_read = EXCLUDED.pages_read,
            completed_chapters = EXCLUDED.completed_chapters,
            went_well = EXCLUDED.went_well,
            hurdles = EXCLUDED.hurdles,
            priorities_json = EXCLUDED.priorities_json,
            updated_at = now()
        RETURNING id, iso_year, iso_week, hours_logged::float8 AS hours_logged,
                  hours_target::float8 AS hours_target, pages_read, completed_chapters,
                  went_well, hurdles, priorities_json, updated_at
        "#,
    )
    .bind(user.id)
    .bind(iso_year)
    .bind(iso_week)
    .bind(hours_logged)
    .bind(hours_target)
    .bind(body.pages_read.unwrap_or(0).max(0))
    .bind(body.completed_chapters.unwrap_or_default())
    .bind(body.went_well.as_deref().unwrap_or(""))
    .bind(body.hurdles.as_deref().unwrap_or(""))
    .bind(body.priorities_json.unwrap_or_else(|| json!({})))
    .fetch_one(&state.pool)
    .await?;

    Ok(Json(wochenreview_row_to_json(row)))
}

async fn delete_wochenreview(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    Path((iso_year, iso_week)): Path<(i16, i16)>,
) -> AppResult<StatusCode> {
    let affected = sqlx::query(
        "DELETE FROM wochenreviews WHERE user_id = $1 AND iso_year = $2 AND iso_week = $3",
    )
    .bind(user.id)
    .bind(iso_year)
    .bind(iso_week)
    .execute(&state.pool)
    .await?
    .rows_affected();
    if affected == 0 {
        return Err(AppError::NotFound("wochenreview not found".into()));
    }
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------------------
// Probetest Attempts (Swiss Grade Calculator)
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
struct CreateAttemptBody {
    started_at: Option<DateTime<Utc>>,
    completed_at: Option<DateTime<Utc>>,
    elapsed_seconds: Option<i32>,
    section_scores: Option<Value>,
    written_points: Option<f64>,
    written_max_points: Option<f64>,
    written_grade: Option<f64>,
    oral_grade: Option<f64>,
    notes: Option<String>,
}

async fn create_attempt(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    Path(slug): Path<String>,
    Json(body): Json<CreateAttemptBody>,
) -> AppResult<impl IntoResponse> {
    let meta = sqlx::query(
        "SELECT written_max_points, has_oral FROM probetest_meta WHERE document_slug = $1",
    )
    .bind(&slug)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::NotFound("probetest not found".into()))?;

    let default_max = dec_to_f64(meta.get::<Option<Decimal>, _>("written_max_points"));
    let has_oral: bool = meta.get("has_oral");

    let max_pts = body.written_max_points.or(default_max);
    let computed_written = match (body.written_points, max_pts) {
        (Some(earned), Some(max)) => {
            if earned < 0.0 || earned > max {
                return Err(AppError::ValidationDetails {
                    message: "earned points out of range".into(),
                    details: json!({ "field": "written_points", "reason": "must be between 0 and max_points" }),
                });
            }
            swiss_grade_from_points(earned, max)
        }
        _ => body.written_grade.map(round_to_half),
    };
    let oral = body.oral_grade.map(round_to_half);
    let final_grade = match (computed_written, oral, has_oral) {
        (Some(w), Some(o), true) => Some(combine_written_oral(w, o)),
        (Some(w), _, _) => Some(w),
        _ => None,
    };

    let row = sqlx::query(
        r#"
        INSERT INTO probetest_attempts (
            user_id, document_slug, started_at, completed_at, elapsed_seconds,
            section_scores_json, written_points, written_max_points,
            written_grade, oral_grade, final_grade, notes
        )
        VALUES ($1,$2,COALESCE($3, now()),$4,$5,$6,$7,$8,$9,$10,$11,$12)
        RETURNING id, started_at, completed_at, elapsed_seconds, section_scores_json,
                  written_points, written_max_points, written_grade, oral_grade, final_grade, notes
        "#,
    )
    .bind(user.id)
    .bind(&slug)
    .bind(body.started_at)
    .bind(body.completed_at)
    .bind(body.elapsed_seconds.unwrap_or(0).max(0))
    .bind(body.section_scores.unwrap_or_else(|| json!({})))
    .bind(f64_to_dec(body.written_points, 2))
    .bind(f64_to_dec(max_pts, 2))
    .bind(f64_to_dec(computed_written, 1))
    .bind(f64_to_dec(oral, 1))
    .bind(f64_to_dec(final_grade, 1))
    .bind(body.notes.as_deref().unwrap_or(""))
    .fetch_one(&state.pool)
    .await?;

    Ok((StatusCode::CREATED, Json(attempt_row_to_json(row))))
}

async fn update_attempt(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    Path((slug, attempt_id)): Path<(String, Uuid)>,
    Json(body): Json<CreateAttemptBody>,
) -> AppResult<Json<Value>> {
    let existing = sqlx::query(
        r#"
        SELECT pa.written_points, pa.written_max_points, pa.written_grade, pa.oral_grade,
               pm.has_oral
        FROM probetest_attempts pa
        JOIN probetest_meta pm ON pm.document_slug = pa.document_slug
        WHERE pa.id = $1 AND pa.user_id = $2 AND pa.document_slug = $3
        "#,
    )
    .bind(attempt_id)
    .bind(user.id)
    .bind(&slug)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::NotFound("attempt not found".into()))?;

    let has_oral: bool = existing.get("has_oral");
    let max_pts = body
        .written_max_points
        .or_else(|| dec_to_f64(existing.get("written_max_points")));
    let pts = body
        .written_points
        .or_else(|| dec_to_f64(existing.get("written_points")));

    let written_grade = if body.written_points.is_some() || body.written_max_points.is_some() {
        match (pts, max_pts) {
            (Some(e), Some(m)) => swiss_grade_from_points(e, m),
            _ => body
                .written_grade
                .map(round_to_half)
                .or_else(|| dec_to_f64(existing.get("written_grade"))),
        }
    } else {
        body.written_grade
            .map(round_to_half)
            .or_else(|| dec_to_f64(existing.get("written_grade")))
    };

    let oral_grade = body
        .oral_grade
        .map(round_to_half)
        .or_else(|| dec_to_f64(existing.get("oral_grade")));
    let final_grade = match (written_grade, oral_grade, has_oral) {
        (Some(w), Some(o), true) => Some(combine_written_oral(w, o)),
        (Some(w), _, _) => Some(w),
        _ => None,
    };

    let row = sqlx::query(
        r#"
        UPDATE probetest_attempts
        SET completed_at = COALESCE($4, completed_at),
            elapsed_seconds = COALESCE($5, elapsed_seconds),
            section_scores_json = COALESCE($6, section_scores_json),
            written_points = $7,
            written_max_points = $8,
            written_grade = $9,
            oral_grade = $10,
            final_grade = $11,
            notes = COALESCE($12, notes)
        WHERE id = $1 AND user_id = $2 AND document_slug = $3
        RETURNING id, started_at, completed_at, elapsed_seconds, section_scores_json,
                  written_points, written_max_points, written_grade, oral_grade, final_grade, notes
        "#,
    )
    .bind(attempt_id)
    .bind(user.id)
    .bind(&slug)
    .bind(body.completed_at)
    .bind(body.elapsed_seconds)
    .bind(body.section_scores.as_ref())
    .bind(f64_to_dec(pts, 2))
    .bind(f64_to_dec(max_pts, 2))
    .bind(f64_to_dec(written_grade, 1))
    .bind(f64_to_dec(oral_grade, 1))
    .bind(f64_to_dec(final_grade, 1))
    .bind(body.notes.as_deref())
    .fetch_one(&state.pool)
    .await?;

    Ok(Json(attempt_row_to_json(row)))
}

async fn delete_attempt(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    Path((slug, attempt_id)): Path<(String, Uuid)>,
) -> AppResult<StatusCode> {
    let affected = sqlx::query(
        "DELETE FROM probetest_attempts WHERE id = $1 AND user_id = $2 AND document_slug = $3",
    )
    .bind(attempt_id)
    .bind(user.id)
    .bind(&slug)
    .execute(&state.pool)
    .await?
    .rows_affected();
    if affected == 0 {
        return Err(AppError::NotFound("attempt not found".into()));
    }
    Ok(StatusCode::NO_CONTENT)
}

fn attempt_row_to_json(r: sqlx::postgres::PgRow) -> Value {
    json!({
        "id": r.get::<Uuid, _>("id"),
        "started_at": r.get::<DateTime<Utc>, _>("started_at"),
        "completed_at": r.get::<Option<DateTime<Utc>>, _>("completed_at"),
        "elapsed_seconds": r.get::<i32, _>("elapsed_seconds"),
        "section_scores": r.get::<Value, _>("section_scores_json"),
        "written_points": dec_to_f64(r.get::<Option<Decimal>, _>("written_points")),
        "written_max_points": dec_to_f64(r.get::<Option<Decimal>, _>("written_max_points")),
        "written_grade": dec_to_f64(r.get::<Option<Decimal>, _>("written_grade")),
        "oral_grade": dec_to_f64(r.get::<Option<Decimal>, _>("oral_grade")),
        "final_grade": dec_to_f64(r.get::<Option<Decimal>, _>("final_grade")),
        "notes": r.get::<String, _>("notes"),
    })
}

// ---------------------------------------------------------------------------
// Podcast playback progress
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
struct PodcastProgressBody {
    position_seconds: i32,
    duration_seconds: Option<i32>,
    playback_rate: Option<f64>,
    completed: Option<bool>,
}

async fn upsert_podcast_progress(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    Path(slug): Path<String>,
    Json(body): Json<PodcastProgressBody>,
) -> AppResult<Json<Value>> {
    let ep_slug: Option<String> = sqlx::query_scalar(
        "SELECT slug FROM podcast_episodes WHERE slug = $1 OR episode_code = upper($1) LIMIT 1",
    )
    .bind(&slug)
    .fetch_optional(&state.pool)
    .await?;

    let Some(episode_slug) = ep_slug else {
        return Err(AppError::NotFound("podcast episode not found".into()));
    };

    let pos = body.position_seconds.max(0);
    let duration_secs = body.duration_seconds.filter(|d| *d >= 0);
    let rate = body.playback_rate.unwrap_or(1.0).clamp(0.5, 3.0);
    let rate_dec = f64_to_dec(Some(rate), 2).unwrap_or(Decimal::ONE);
    let completed = body.completed.unwrap_or(false);

    sqlx::query(
        r#"
        INSERT INTO user_podcast_progress (user_id, episode_slug, position_seconds, duration_seconds, playback_rate, completed, updated_at)
        VALUES ($1, $2, $3, $4, $5, $6, now())
        ON CONFLICT (user_id, episode_slug) DO UPDATE SET
            position_seconds = EXCLUDED.position_seconds,
            duration_seconds = COALESCE(EXCLUDED.duration_seconds, user_podcast_progress.duration_seconds),
            playback_rate = EXCLUDED.playback_rate,
            completed = EXCLUDED.completed,
            updated_at = now()
        "#,
    )
    .bind(user.id)
    .bind(&episode_slug)
    .bind(pos)
    .bind(duration_secs)
    .bind(rate_dec)
    .bind(completed)
    .execute(&state.pool)
    .await?;

    Ok(Json(json!({
        "episode_slug": episode_slug,
        "position_seconds": pos,
        "duration_seconds": duration_secs,
        "playback_rate": rate,
        "completed": completed,
    })))
}
