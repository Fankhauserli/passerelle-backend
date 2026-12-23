use crate::auth::RequireUser;
use crate::error::{AppError, AppResult};
use crate::study::grades::{evaluate_bestehensnorm, BestehensnormArea};
use crate::AppState;
use axum::extract::{Path, Query, State};
use axum::routing::get;
use axum::{Json, Router};
use rust_decimal::prelude::ToPrimitive;
use rust_decimal::Decimal;
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::Row;
use std::collections::HashMap;
use uuid::Uuid;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/dashboard", get(get_dashboard))
        .route("/subjects", get(list_subjects))
        .route("/subjects/{subject_slug}", get(get_subject))
        .route("/chapters/{slug}", get(get_chapter))
        .route("/documents/{slug}", get(get_document))
        .route("/schedule", get(get_schedule))
        .route("/probetests", get(list_probetests))
        .route("/probetests/{slug}", get(get_probetest))
        .route("/podcasts", get(list_podcasts))
        .route("/podcasts/{slug}", get(get_podcast))
        .route("/diagrams", get(list_diagrams))
        .route("/search", get(search))
}

fn dec_to_f64(d: Option<Decimal>) -> Option<f64> {
    d.and_then(|v| v.to_f64())
}

async fn get_dashboard(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
) -> AppResult<Json<Value>> {
    // Read-only GET: default milestones are seeded on login/POST, never mutated on GET.

    let totals_row = sqlx::query(
        r#"
        SELECT
            COUNT(*) FILTER (WHERE d.doc_type = 'chapter')::bigint AS chapters_total,
            COUNT(*) FILTER (WHERE d.doc_type = 'chapter' AND p.status = 'gemeistert')::bigint AS chapters_mastered,
            COUNT(*) FILTER (WHERE d.doc_type = 'chapter' AND p.status = 'in_arbeit')::bigint AS chapters_in_progress,
            COUNT(*) FILTER (WHERE d.doc_type = 'chapter' AND p.status = 'wiederholen')::bigint AS chapters_review,
            COALESCE(SUM(d.estimated_hours) FILTER (WHERE d.doc_type = 'chapter'), 0)::float8 AS hours_total,
            COALESCE(SUM(d.estimated_hours) FILTER (WHERE d.doc_type = 'chapter' AND COALESCE(p.status, 'offen') <> 'gemeistert'), 0)::float8 AS hours_remaining
        FROM documents d
        LEFT JOIN user_document_progress p
            ON p.document_slug = d.slug AND p.user_id = $1
        "#,
    )
    .bind(user.id)
    .fetch_one(&state.pool)
    .await?;

    let objectives_total: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM chapter_objectives")
        .fetch_one(&state.pool)
        .await?;
    let objectives_checked: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM user_objective_checks WHERE user_id = $1 AND checked = true",
    )
    .bind(user.id)
    .fetch_one(&state.pool)
    .await?;

    let due_existing: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM user_flashcards WHERE user_id = $1 AND due_at <= now()",
    )
    .bind(user.id)
    .fetch_one(&state.pool)
    .await?;
    let unstarted_vault: i64 = sqlx::query_scalar(
        r#"
        SELECT COUNT(*) FROM vault_flashcards vf
        WHERE NOT EXISTS (
            SELECT 1 FROM user_flashcards uf
            WHERE uf.user_id = $1 AND uf.vault_flashcard_id = vf.id
        )
        "#,
    )
    .bind(user.id)
    .fetch_one(&state.pool)
    .await?;

    let open_errors: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM fehlerprotokoll_entries WHERE user_id = $1 AND resolved = false",
    )
    .bind(user.id)
    .fetch_one(&state.pool)
    .await?;

    let podcasts_total: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM podcast_episodes")
        .fetch_one(&state.pool)
        .await?;
    let podcasts_completed: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM user_podcast_progress WHERE user_id = $1 AND completed = true",
    )
    .bind(user.id)
    .fetch_one(&state.pool)
    .await?;

    // Per-subject breakdown
    let subj_rows = sqlx::query(
        r#"
        SELECT
            s.slug, s.name, s.pruefungsbereich, s.accent_token, s.bm_gap_summary, s.tals_weight_pct,
            s.target_grade_range,
            COUNT(d.slug)::bigint AS chapters_total,
            COUNT(d.slug) FILTER (WHERE p.status = 'gemeistert')::bigint AS chapters_mastered,
            COUNT(d.slug) FILTER (WHERE p.status = 'in_arbeit')::bigint AS chapters_in_progress,
            COALESCE(SUM(d.estimated_hours) FILTER (WHERE COALESCE(p.status, 'offen') <> 'gemeistert'), 0)::float8 AS hours_remaining
        FROM subjects s
        LEFT JOIN documents d ON d.subject_slug = s.slug AND d.doc_type = 'chapter'
        LEFT JOIN user_document_progress p ON p.document_slug = d.slug AND p.user_id = $1
        GROUP BY s.slug
        ORDER BY s.sort_order ASC
        "#,
    )
    .bind(user.id)
    .fetch_all(&state.pool)
    .await?;

    let subjects: Vec<Value> = subj_rows
        .into_iter()
        .map(|r| {
            let total: i64 = r.get("chapters_total");
            let mastered: i64 = r.get("chapters_mastered");
            let pct = if total > 0 {
                ((mastered as f64 / total as f64) * 100.0).round() as i64
            } else {
                0
            };
            json!({
                "slug": r.get::<String, _>("slug"),
                "name": r.get::<String, _>("name"),
                "pruefungsbereich": r.get::<String, _>("pruefungsbereich"),
                "accent_token": r.get::<String, _>("accent_token"),
                "bm_gap_summary": r.get::<String, _>("bm_gap_summary"),
                "tals_weight_pct": r.get::<i16, _>("tals_weight_pct"),
                "target_grade_range": r.get::<Option<String>, _>("target_grade_range"),
                "chapters_total": total,
                "chapters_mastered": mastered,
                "chapters_in_progress": r.get::<i64, _>("chapters_in_progress"),
                "hours_remaining": r.get::<f64, _>("hours_remaining"),
                "progress_pct": pct,
            })
        })
        .collect();

    // Latest probetest grades per Prüfungsbereich for live Bestehensnorm
    let grade_rows = sqlx::query(
        r#"
        SELECT DISTINCT ON (pm.pruefungsbereich)
            pm.pruefungsbereich,
            COALESCE(pa.final_grade, pa.written_grade)::float8 AS grade
        FROM probetest_attempts pa
        JOIN probetest_meta pm ON pm.document_slug = pa.document_slug
        WHERE pa.user_id = $1 AND COALESCE(pa.final_grade, pa.written_grade) IS NOT NULL
        ORDER BY pm.pruefungsbereich, pa.started_at DESC
        "#,
    )
    .bind(user.id)
    .fetch_all(&state.pool)
    .await?;

    let mut grade_map: HashMap<String, f64> = HashMap::new();
    for r in grade_rows {
        if let Some(g) = r.get::<Option<f64>, _>("grade") {
            grade_map.insert(r.get::<String, _>("pruefungsbereich"), g);
        }
    }

    let area_defs = [
        ("mathematik", "Mathematik", 4.5),
        ("naturwissenschaften", "Naturwissenschaften", 4.5),
        ("geistes_sozial", "Geistes- & Sozialwissenschaften", 4.0),
        ("deutsch", "Deutsch", 4.5),
        ("englisch", "Englisch", 4.5),
    ];
    let areas: Vec<BestehensnormArea> = area_defs
        .iter()
        .map(|(k, label, default_g)| BestehensnormArea {
            area: (*k).into(),
            label: (*label).into(),
            grade: grade_map.get(*k).copied().unwrap_or(*default_g),
        })
        .collect();
    let bestehensnorm = evaluate_bestehensnorm(areas);

    let continue_reading = sqlx::query(
        r#"
        SELECT d.slug, d.title, d.subject_slug, p.scroll_pct::float8 AS scroll_pct
        FROM user_document_progress p
        JOIN documents d ON d.slug = p.document_slug
        WHERE p.user_id = $1 AND d.doc_type = 'chapter'
        ORDER BY p.last_opened_at DESC
        LIMIT 1
        "#,
    )
    .bind(user.id)
    .fetch_optional(&state.pool)
    .await?
    .map(|r| {
        json!({
            "slug": r.get::<String, _>("slug"),
            "title": r.get::<String, _>("title"),
            "subject_slug": r.get::<Option<String>, _>("subject_slug"),
            "scroll_pct": r.get::<f64, _>("scroll_pct"),
        })
    });

    let continue_listening = sqlx::query(
        r#"
        SELECT pe.slug, pe.episode_code, pe.title, up.position_seconds,
               COALESCE(up.duration_seconds, pe.duration_seconds) AS duration_seconds
        FROM user_podcast_progress up
        JOIN podcast_episodes pe ON pe.slug = up.episode_slug
        WHERE up.user_id = $1
        ORDER BY up.updated_at DESC
        LIMIT 1
        "#,
    )
    .bind(user.id)
    .fetch_optional(&state.pool)
    .await?
    .map(|r| {
        json!({
            "slug": r.get::<String, _>("slug"),
            "episode_code": r.get::<String, _>("episode_code"),
            "title": r.get::<String, _>("title"),
            "position_seconds": r.get::<i32, _>("position_seconds"),
            "duration_seconds": r.get::<Option<i32>, _>("duration_seconds"),
        })
    });

    let milestone_rows = sqlx::query(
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

    let milestones: Vec<Value> = milestone_rows
        .into_iter()
        .map(|r| {
            json!({
                "id": r.get::<Uuid, _>("id"),
                "milestone_key": r.get::<Option<String>, _>("milestone_key"),
                "title": r.get::<String, _>("title"),
                "target_label": r.get::<Option<String>, _>("target_label"),
                "due_date": r.get::<Option<chrono::NaiveDate>, _>("due_date"),
                "completed": r.get::<bool, _>("completed"),
                "completed_at": r.get::<Option<chrono::DateTime<chrono::Utc>>, _>("completed_at"),
                "sort_order": r.get::<i16, _>("sort_order"),
            })
        })
        .collect();

    Ok(Json(json!({
        "exam_dates": {
            "registration_open": "2027-04-20",
            "registration_close": "2027-06-01",
            "written_start": "2027-08-09",
            "written_end": "2027-08-13",
            "oral_start": "2027-08-28",
            "oral_end": "2027-09-04",
            "regional_geo_focus": "China"
        },
        "totals": {
            "chapters_total": totals_row.get::<i64, _>("chapters_total"),
            "chapters_mastered": totals_row.get::<i64, _>("chapters_mastered"),
            "chapters_in_progress": totals_row.get::<i64, _>("chapters_in_progress"),
            "chapters_review": totals_row.get::<i64, _>("chapters_review"),
            "hours_total": totals_row.get::<f64, _>("hours_total"),
            "hours_remaining": totals_row.get::<f64, _>("hours_remaining"),
            "objectives_checked": objectives_checked,
            "objectives_total": objectives_total,
            "flashcards_due": due_existing + unstarted_vault,
            "open_errors": open_errors,
            "podcasts_completed": podcasts_completed,
            "podcasts_total": podcasts_total
        },
        "subjects": subjects,
        "bestehensnorm": bestehensnorm,
        "continue_reading": continue_reading,
        "continue_listening": continue_listening,
        "milestones": milestones,
    })))
}

async fn list_subjects(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
) -> AppResult<Json<Value>> {
    let subj_rows = sqlx::query(
        r#"
        SELECT slug, folder_name, name, pruefungsbereich, sort_order, accent_token,
               bm_gap_summary, tals_weight_pct, target_grade_range
        FROM subjects
        ORDER BY sort_order ASC
        "#,
    )
    .fetch_all(&state.pool)
    .await?;

    let chap_rows = sqlx::query(
        r#"
        SELECT d.slug, d.subject_slug, d.chapter_number, d.title, d.bm_gap,
               d.estimated_hours::float8 AS estimated_hours,
               COALESCE(p.status, 'offen') AS status,
               COALESCE(p.scroll_pct::float8, 0) AS scroll_pct,
               (SELECT COUNT(*) FROM chapter_objectives o WHERE o.document_slug = d.slug)::bigint AS objectives_total,
               (SELECT COUNT(*) FROM chapter_objectives o
                 JOIN user_objective_checks uc ON uc.objective_id = o.id AND uc.user_id = $1 AND uc.checked = true
                 WHERE o.document_slug = d.slug)::bigint AS objectives_checked
        FROM documents d
        LEFT JOIN user_document_progress p ON p.document_slug = d.slug AND p.user_id = $1
        WHERE d.doc_type = 'chapter'
        ORDER BY d.chapter_number ASC NULLS LAST, d.slug ASC
        "#,
    )
    .bind(user.id)
    .fetch_all(&state.pool)
    .await?;

    let mut chapters_by_subject: HashMap<String, Vec<Value>> = HashMap::new();
    for r in chap_rows {
        let Some(subj) = r.get::<Option<String>, _>("subject_slug") else {
            continue;
        };
        chapters_by_subject.entry(subj).or_default().push(json!({
            "slug": r.get::<String, _>("slug"),
            "chapter_number": r.get::<Option<i16>, _>("chapter_number"),
            "title": r.get::<String, _>("title"),
            "bm_gap": r.get::<Option<String>, _>("bm_gap"),
            "estimated_hours": r.get::<Option<f64>, _>("estimated_hours"),
            "status": r.get::<String, _>("status"),
            "scroll_pct": r.get::<f64, _>("scroll_pct"),
            "objectives_total": r.get::<i64, _>("objectives_total"),
            "objectives_checked": r.get::<i64, _>("objectives_checked"),
        }));
    }

    let subjects: Vec<Value> = subj_rows
        .into_iter()
        .map(|s| {
            let slug: String = s.get("slug");
            let chapters = chapters_by_subject.remove(&slug).unwrap_or_default();
            json!({
                "slug": slug,
                "folder_name": s.get::<String, _>("folder_name"),
                "name": s.get::<String, _>("name"),
                "pruefungsbereich": s.get::<String, _>("pruefungsbereich"),
                "sort_order": s.get::<i16, _>("sort_order"),
                "accent_token": s.get::<String, _>("accent_token"),
                "bm_gap_summary": s.get::<String, _>("bm_gap_summary"),
                "tals_weight_pct": s.get::<i16, _>("tals_weight_pct"),
                "target_grade_range": s.get::<Option<String>, _>("target_grade_range"),
                "chapters": chapters,
            })
        })
        .collect();

    Ok(Json(json!({ "subjects": subjects })))
}

async fn get_subject(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    Path(subject_slug): Path<String>,
) -> AppResult<Json<Value>> {
    let s = sqlx::query(
        r#"
        SELECT slug, folder_name, name, pruefungsbereich, sort_order, accent_token,
               bm_gap_summary, tals_weight_pct, target_grade_range
        FROM subjects
        WHERE slug = $1
        "#,
    )
    .bind(&subject_slug)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::NotFound("subject not found".into()))?;

    let moc = sqlx::query(
        "SELECT slug, title, body_markdown, toc_json FROM documents WHERE doc_type = 'moc' AND subject_slug = $1 LIMIT 1",
    )
    .bind(&subject_slug)
    .fetch_optional(&state.pool)
    .await?
    .map(|r| {
        json!({
            "slug": r.get::<String, _>("slug"),
            "title": r.get::<String, _>("title"),
            "body_markdown": r.get::<String, _>("body_markdown"),
            "toc": r.get::<Value, _>("toc_json"),
        })
    });

    let chap_rows = sqlx::query(
        r#"
        SELECT d.slug, d.chapter_number, d.title, d.bm_gap,
               d.estimated_hours::float8 AS estimated_hours,
               COALESCE(p.status, 'offen') AS status,
               COALESCE(p.scroll_pct::float8, 0) AS scroll_pct,
               (SELECT COUNT(*) FROM chapter_objectives o WHERE o.document_slug = d.slug)::bigint AS objectives_total,
               (SELECT COUNT(*) FROM chapter_objectives o
                 JOIN user_objective_checks uc ON uc.objective_id = o.id AND uc.user_id = $2 AND uc.checked = true
                 WHERE o.document_slug = d.slug)::bigint AS objectives_checked
        FROM documents d
        LEFT JOIN user_document_progress p ON p.document_slug = d.slug AND p.user_id = $2
        WHERE d.doc_type = 'chapter' AND d.subject_slug = $1
        ORDER BY d.chapter_number ASC NULLS LAST, d.slug ASC
        "#,
    )
    .bind(&subject_slug)
    .bind(user.id)
    .fetch_all(&state.pool)
    .await?;

    let chapters: Vec<Value> = chap_rows
        .into_iter()
        .map(|r| {
            json!({
                "slug": r.get::<String, _>("slug"),
                "chapter_number": r.get::<Option<i16>, _>("chapter_number"),
                "title": r.get::<String, _>("title"),
                "bm_gap": r.get::<Option<String>, _>("bm_gap"),
                "estimated_hours": r.get::<Option<f64>, _>("estimated_hours"),
                "status": r.get::<String, _>("status"),
                "scroll_pct": r.get::<f64, _>("scroll_pct"),
                "objectives_total": r.get::<i64, _>("objectives_total"),
                "objectives_checked": r.get::<i64, _>("objectives_checked"),
            })
        })
        .collect();

    let pod_rows = sqlx::query(
        r#"
        SELECT slug, episode_code, title, audio_filename, turn_count, duration_seconds
        FROM podcast_episodes
        WHERE subject_slug = $1
        ORDER BY episode_code ASC
        "#,
    )
    .bind(&subject_slug)
    .fetch_all(&state.pool)
    .await?;

    let podcasts: Vec<Value> = pod_rows
        .into_iter()
        .map(|r| {
            let af: String = r.get("audio_filename");
            json!({
                "slug": r.get::<String, _>("slug"),
                "episode_code": r.get::<String, _>("episode_code"),
                "title": r.get::<String, _>("title"),
                "audio_url": format!("/api/media/audio/{af}"),
                "turn_count": r.get::<i32, _>("turn_count"),
                "duration_seconds": r.get::<Option<i32>, _>("duration_seconds"),
            })
        })
        .collect();

    let diag_rows = sqlx::query(
        r#"
        SELECT filename, title, category, width_px, height_px, linked_doc_slugs
        FROM media_assets
        WHERE media_type = 'image' AND subject_slug = $1
        ORDER BY filename ASC
        "#,
    )
    .bind(&subject_slug)
    .fetch_all(&state.pool)
    .await?;

    let diagrams: Vec<Value> = diag_rows
        .into_iter()
        .map(|r| {
            let fname: String = r.get("filename");
            json!({
                "filename": fname,
                "title": r.get::<Option<String>, _>("title"),
                "category": r.get::<Option<String>, _>("category"),
                "width_px": r.get::<Option<i32>, _>("width_px"),
                "height_px": r.get::<Option<i32>, _>("height_px"),
                "url": format!("/api/media/diagrams/{fname}"),
                "linked_docs": r.get::<Vec<String>, _>("linked_doc_slugs"),
            })
        })
        .collect();

    Ok(Json(json!({
        "slug": s.get::<String, _>("slug"),
        "folder_name": s.get::<String, _>("folder_name"),
        "name": s.get::<String, _>("name"),
        "pruefungsbereich": s.get::<String, _>("pruefungsbereich"),
        "accent_token": s.get::<String, _>("accent_token"),
        "bm_gap_summary": s.get::<String, _>("bm_gap_summary"),
        "tals_weight_pct": s.get::<i16, _>("tals_weight_pct"),
        "target_grade_range": s.get::<Option<String>, _>("target_grade_range"),
        "moc": moc,
        "chapters": chapters,
        "podcasts": podcasts,
        "diagrams": diagrams,
    })))
}

async fn get_chapter(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    Path(slug): Path<String>,
) -> AppResult<Json<Value>> {
    fetch_document_payload(
        &state,
        user.id,
        &slug,
        Some(&["chapter", "moc", "dashboard", "welcome"]),
    )
    .await
}

async fn get_document(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    Path(slug): Path<String>,
) -> AppResult<Json<Value>> {
    fetch_document_payload(&state, user.id, &slug, None).await
}

async fn fetch_document_payload(
    state: &AppState,
    user_id: Uuid,
    slug: &str,
    allowed_types: Option<&[&str]>,
) -> AppResult<Json<Value>> {
    let cache_key = format!("curriculum:doc:{slug}");
    let cached_shared: Option<Value> = match state.cache.as_ref() {
        Some(cache) => cache.get_json(&cache_key).await,
        None => None,
    };

    let shared = if let Some(s) = cached_shared {
        s
    } else {
        let doc = sqlx::query(
            r#"
            SELECT slug, doc_type, subject_slug, chapter_number, title, bm_gap,
                   estimated_hours::float8 AS estimated_hours, tags, aliases,
                   frontmatter_json, body_markdown, toc_json, outgoing_links, embedded_media,
                   structured_json
            FROM documents
            WHERE slug = $1
            "#,
        )
        .bind(slug)
        .fetch_optional(&state.pool)
        .await?
        .ok_or_else(|| AppError::NotFound("document not found".into()))?;

        let doc_type: String = doc.get("doc_type");
        let subject_slug: Option<String> = doc.get("subject_slug");
        let chapter_number: Option<i16> = doc.get("chapter_number");
        let raw_title: String = doc.get("title");
        let display_title =
            crate::content::structured::clean_document_title(slug, &raw_title, &doc_type);
        let discipline =
            crate::content::structured::discipline_for_subject(subject_slug.as_deref());
        let outgoing_slugs: Vec<String> = doc.get("outgoing_links");
        let embedded_media: Vec<String> = doc.get("embedded_media");

        let media_refs: Vec<Value> = if embedded_media.is_empty() {
            vec![]
        } else {
            sqlx::query(
                "SELECT filename, media_type, category, duration_seconds, width_px, height_px FROM media_assets WHERE filename = ANY($1)",
            )
            .bind(&embedded_media)
            .fetch_all(&state.pool)
            .await?
            .into_iter()
            .map(|r| {
                let fname: String = r.get("filename");
                let mtype: String = r.get("media_type");
                let url = if mtype == "audio" {
                    format!("/api/media/audio/{fname}")
                } else {
                    format!("/api/media/diagrams/{fname}")
                };
                json!({
                    "filename": fname,
                    "media_type": mtype,
                    "category": r.get::<Option<String>, _>("category"),
                    "duration_seconds": r.get::<Option<i32>, _>("duration_seconds"),
                    "width_px": r.get::<Option<i32>, _>("width_px"),
                    "height_px": r.get::<Option<i32>, _>("height_px"),
                    "url": url,
                })
            })
            .collect()
        };

        let outgoing_links: Vec<Value> = if outgoing_slugs.is_empty() {
            vec![]
        } else {
            sqlx::query(
                "SELECT slug, title, doc_type FROM documents WHERE slug = ANY($1) ORDER BY title ASC",
            )
            .bind(&outgoing_slugs)
            .fetch_all(&state.pool)
            .await?
            .into_iter()
            .map(|r| {
                let s: String = r.get("slug");
                let t: String = r.get("title");
                let dt: String = r.get("doc_type");
                json!({
                    "slug": s,
                    "title": crate::content::structured::clean_document_title(&s, &t, &dt),
                    "doc_type": dt,
                })
            })
            .collect()
        };

        let backlinks: Vec<Value> = sqlx::query(
            r#"
            SELECT slug, title, doc_type
            FROM documents
            WHERE $1 = ANY(outgoing_links) AND include_in_search = true
            ORDER BY title ASC
            "#,
        )
        .bind(slug)
        .fetch_all(&state.pool)
        .await?
        .into_iter()
        .map(|r| {
            let s: String = r.get("slug");
            let t: String = r.get("title");
            let dt: String = r.get("doc_type");
            json!({
                "slug": s,
                "title": crate::content::structured::clean_document_title(&s, &t, &dt),
                "doc_type": dt,
            })
        })
        .collect();

        let related_podcasts: Vec<Value> = sqlx::query(
            r#"
            SELECT slug, episode_code, title, audio_filename, duration_seconds
            FROM podcast_episodes
            WHERE $1 = ANY(covered_chapters)
            ORDER BY episode_code ASC
            "#,
        )
        .bind(slug)
        .fetch_all(&state.pool)
        .await?
        .into_iter()
        .map(|r| {
            let af: String = r.get("audio_filename");
            let raw_pt: String = r.get("title");
            json!({
                "slug": r.get::<String, _>("slug"),
                "episode_code": r.get::<String, _>("episode_code"),
                "title": crate::content::structured::clean_podcast_title(&raw_pt),
                "audio_url": format!("/api/media/audio/{af}"),
                "duration_seconds": r.get::<Option<i32>, _>("duration_seconds"),
            })
        })
        .collect();

        let (prev_chapter, next_chapter) = if doc_type == "chapter" {
            if let (Some(ref subj), Some(num)) = (&subject_slug, chapter_number) {
                let prev = sqlx::query(
                    "SELECT slug, title FROM documents WHERE doc_type = 'chapter' AND subject_slug = $1 AND chapter_number < $2 ORDER BY chapter_number DESC LIMIT 1",
                )
                .bind(subj)
                .bind(num)
                .fetch_optional(&state.pool)
                .await?
                .map(|r| {
                    let s: String = r.get("slug");
                    let t: String = r.get("title");
                    json!({ "slug": s, "title": crate::content::structured::clean_document_title(&s, &t, "chapter") })
                });
                let next = sqlx::query(
                    "SELECT slug, title FROM documents WHERE doc_type = 'chapter' AND subject_slug = $1 AND chapter_number > $2 ORDER BY chapter_number ASC LIMIT 1",
                )
                .bind(subj)
                .bind(num)
                .fetch_optional(&state.pool)
                .await?
                .map(|r| {
                    let s: String = r.get("slug");
                    let t: String = r.get("title");
                    json!({ "slug": s, "title": crate::content::structured::clean_document_title(&s, &t, "chapter") })
                });
                (prev, next)
            } else {
                (None, None)
            }
        } else {
            (None, None)
        };

        let val = json!({
            "slug": doc.get::<String, _>("slug"),
            "doc_type": doc_type,
            "subject_slug": subject_slug,
            "chapter_number": chapter_number,
            "title": raw_title,
            "display_title": display_title,
            "discipline": discipline,
            "bm_gap": doc.get::<Option<String>, _>("bm_gap"),
            "estimated_hours": doc.get::<Option<f64>, _>("estimated_hours"),
            "tags": doc.get::<Vec<String>, _>("tags"),
            "aliases": doc.get::<Vec<String>, _>("aliases"),
            "frontmatter": doc.get::<Value, _>("frontmatter_json"),
            "body_markdown": doc.get::<String, _>("body_markdown"),
            "structured": doc.get::<Value, _>("structured_json"),
            "toc": doc.get::<Value, _>("toc_json"),
            "media_refs": media_refs,
            "outgoing_links": outgoing_links,
            "backlinks": backlinks,
            "related_podcasts": related_podcasts,
            "prev_chapter": prev_chapter,
            "next_chapter": next_chapter,
        });

        if let Some(cache) = state.cache.as_ref() {
            cache
                .set_json(
                    &cache_key,
                    &val,
                    crate::cache::valkey::DEFAULT_CACHE_TTL_SECS,
                )
                .await;
        }
        val
    };

    let doc_type = shared.get("doc_type").and_then(Value::as_str).unwrap_or("");
    if let Some(allowed) = allowed_types {
        if !allowed.contains(&doc_type) {
            return Err(AppError::NotFound("document not found".into()));
        }
    }

    // Personal user-scoped data ALWAYS fetched fresh from PostgreSQL (never shared cache!)
    let obj_rows = sqlx::query(
        r#"
        SELECT o.id, o.stable_key, o.section_heading, o.text, o.sort_order,
               COALESCE(uc.checked, false) AS checked
        FROM chapter_objectives o
        LEFT JOIN user_objective_checks uc ON uc.objective_id = o.id AND uc.user_id = $2
        WHERE o.document_slug = $1
        ORDER BY o.sort_order ASC
        "#,
    )
    .bind(slug)
    .bind(user_id)
    .fetch_all(&state.pool)
    .await?;

    let objectives: Vec<Value> = obj_rows
        .into_iter()
        .map(|r| {
            json!({
                "id": r.get::<Uuid, _>("id"),
                "stable_key": r.get::<String, _>("stable_key"),
                "section_heading": r.get::<String, _>("section_heading"),
                "text": r.get::<String, _>("text"),
                "checked": r.get::<bool, _>("checked"),
            })
        })
        .collect();

    let progress = sqlx::query(
        "SELECT status, scroll_pct::float8 AS scroll_pct, last_opened_at, completed_at FROM user_document_progress WHERE user_id = $1 AND document_slug = $2",
    )
    .bind(user_id)
    .bind(slug)
    .fetch_optional(&state.pool)
    .await?
    .map(|r| {
        json!({
            "status": r.get::<String, _>("status"),
            "scroll_pct": r.get::<f64, _>("scroll_pct"),
            "last_opened_at": r.get::<chrono::DateTime<chrono::Utc>, _>("last_opened_at"),
            "completed_at": r.get::<Option<chrono::DateTime<chrono::Utc>>, _>("completed_at"),
        })
    })
    .unwrap_or_else(|| json!({ "status": "offen", "scroll_pct": 0.0, "last_opened_at": null, "completed_at": null }));

    let note = sqlx::query(
        "SELECT body_markdown, updated_at FROM user_notes WHERE user_id = $1 AND document_slug = $2",
    )
    .bind(user_id)
    .bind(slug)
    .fetch_optional(&state.pool)
    .await?
    .map(|r| {
        json!({
            "body_markdown": r.get::<String, _>("body_markdown"),
            "updated_at": r.get::<chrono::DateTime<chrono::Utc>, _>("updated_at"),
        })
    })
    .unwrap_or_else(|| json!({ "body_markdown": "", "updated_at": null }));

    let mut out = shared;
    if let Some(obj) = out.as_object_mut() {
        obj.insert("objectives".into(), Value::Array(objectives));
        obj.insert("progress".into(), progress);
        obj.insert("note".into(), note);
    }
    Ok(Json(out))
}

async fn get_schedule(
    State(state): State<AppState>,
    RequireUser(_user): RequireUser,
) -> AppResult<Json<Value>> {
    let rows = sqlx::query(
        "SELECT id, phase_number, phase_name, week_range_label, sort_order, payload_json FROM schedule_weeks ORDER BY sort_order ASC",
    )
    .fetch_all(&state.pool)
    .await?;

    let weeks: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            json!({
                "id": r.get::<Uuid, _>("id"),
                "phase_number": r.get::<i16, _>("phase_number"),
                "phase_name": r.get::<String, _>("phase_name"),
                "week_range_label": r.get::<String, _>("week_range_label"),
                "sort_order": r.get::<i16, _>("sort_order"),
                "payload": r.get::<Value, _>("payload_json"),
            })
        })
        .collect();

    let schedule_doc = sqlx::query(
        "SELECT slug, title, body_markdown FROM documents WHERE slug = '03_Zeitplan_Passerelle_2027' LIMIT 1",
    )
    .fetch_optional(&state.pool)
    .await?
    .map(|r| json!({
        "slug": r.get::<String, _>("slug"),
        "title": r.get::<String, _>("title"),
        "body_markdown": r.get::<String, _>("body_markdown"),
    }));

    let connections_doc = sqlx::query(
        "SELECT slug, title, body_markdown FROM documents WHERE slug = '04_Vernetzung_Interdisziplinaer' LIMIT 1",
    )
    .fetch_optional(&state.pool)
    .await?
    .map(|r| json!({
        "slug": r.get::<String, _>("slug"),
        "title": r.get::<String, _>("title"),
        "body_markdown": r.get::<String, _>("body_markdown"),
    }));

    Ok(Json(json!({
        "weeks": weeks,
        "schedule_document": schedule_doc,
        "connections_document": connections_doc,
    })))
}

async fn list_probetests(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
) -> AppResult<Json<Value>> {
    let rows = sqlx::query(
        r#"
        SELECT pm.document_slug, pm.pruefungsbereich, pm.written_minutes, pm.written_max_points,
               pm.has_oral, pm.oral_prep_minutes, pm.oral_exam_minutes, pm.sections_json,
               pm.allowed_aids_json, pm.sort_order, d.title, d.bm_gap,
               (SELECT MAX(COALESCE(pa.final_grade, pa.written_grade))::float8
                FROM probetest_attempts pa
                WHERE pa.user_id = $1 AND pa.document_slug = pm.document_slug) AS best_grade,
               (SELECT COUNT(*)::bigint
                FROM probetest_attempts pa
                WHERE pa.user_id = $1 AND pa.document_slug = pm.document_slug) AS attempt_count
        FROM probetest_meta pm
        JOIN documents d ON d.slug = pm.document_slug
        ORDER BY pm.sort_order ASC
        "#,
    )
    .bind(user.id)
    .fetch_all(&state.pool)
    .await?;

    let latest_rows = sqlx::query(
        r#"
        SELECT DISTINCT ON (pa.document_slug)
               pa.document_slug, pa.id, pa.started_at, pa.completed_at, pa.elapsed_seconds,
               pa.section_scores_json, pa.written_points, pa.written_max_points,
               pa.written_grade, pa.oral_grade, pa.final_grade, pa.notes
        FROM probetest_attempts pa
        WHERE pa.user_id = $1
        ORDER BY pa.document_slug, pa.started_at DESC, pa.id DESC
        "#,
    )
    .bind(user.id)
    .fetch_all(&state.pool)
    .await?;

    let mut latest_attempts: HashMap<String, Value> = HashMap::new();
    for r in latest_rows {
        let slug: String = r.get("document_slug");
        latest_attempts.insert(
            slug.clone(),
            json!({
                "id": r.get::<Uuid, _>("id"),
                "document_slug": slug,
                "started_at": r.get::<chrono::DateTime<chrono::Utc>, _>("started_at"),
                "completed_at": r.get::<Option<chrono::DateTime<chrono::Utc>>, _>("completed_at"),
                "elapsed_seconds": r.get::<i32, _>("elapsed_seconds"),
                "section_scores": r.get::<Value, _>("section_scores_json"),
                "written_points": dec_to_f64(r.get::<Option<Decimal>, _>("written_points")),
                "written_max_points": dec_to_f64(r.get::<Option<Decimal>, _>("written_max_points")),
                "written_grade": dec_to_f64(r.get::<Option<Decimal>, _>("written_grade")),
                "oral_grade": dec_to_f64(r.get::<Option<Decimal>, _>("oral_grade")),
                "final_grade": dec_to_f64(r.get::<Option<Decimal>, _>("final_grade")),
                "notes": r.get::<String, _>("notes"),
            }),
        );
    }

    let probetests: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            let slug: String = r.get("document_slug");
            let latest_attempt = latest_attempts.get(&slug).cloned().unwrap_or(Value::Null);
            json!({
                "slug": slug,
                "title": r.get::<String, _>("title"),
                "pruefungsbereich": r.get::<String, _>("pruefungsbereich"),
                "bm_gap": r.get::<Option<String>, _>("bm_gap"),
                "written_minutes": r.get::<i16, _>("written_minutes"),
                "written_max_points": dec_to_f64(r.get::<Option<Decimal>, _>("written_max_points")),
                "has_oral": r.get::<bool, _>("has_oral"),
                "oral_prep_minutes": r.get::<Option<i16>, _>("oral_prep_minutes"),
                "oral_exam_minutes": r.get::<Option<i16>, _>("oral_exam_minutes"),
                "sections": r.get::<Value, _>("sections_json"),
                "allowed_aids": r.get::<Value, _>("allowed_aids_json"),
                "sort_order": r.get::<i16, _>("sort_order"),
                "latest_attempt": latest_attempt,
                "best_grade": r.get::<Option<f64>, _>("best_grade"),
                "attempt_count": r.get::<i64, _>("attempt_count"),
            })
        })
        .collect();

    Ok(Json(json!({ "probetests": probetests })))
}

async fn get_probetest(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    Path(slug): Path<String>,
) -> AppResult<Json<Value>> {
    let row = sqlx::query(
        r#"
        SELECT pm.document_slug, pm.pruefungsbereich, pm.written_minutes, pm.written_max_points,
               pm.has_oral, pm.oral_prep_minutes, pm.oral_exam_minutes, pm.sections_json,
               pm.allowed_aids_json, d.title, d.body_markdown, d.toc_json, d.bm_gap
        FROM probetest_meta pm
        JOIN documents d ON d.slug = pm.document_slug
        WHERE pm.document_slug = $1
        "#,
    )
    .bind(&slug)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::NotFound("probetest not found".into()))?;

    let attempts = sqlx::query(
        r#"
        SELECT id, started_at, completed_at, elapsed_seconds, section_scores_json,
               written_points, written_max_points, written_grade, oral_grade, final_grade, notes
        FROM probetest_attempts
        WHERE user_id = $1 AND document_slug = $2
        ORDER BY started_at DESC
        "#,
    )
    .bind(user.id)
    .bind(&slug)
    .fetch_all(&state.pool)
    .await?
    .into_iter()
    .map(|r| {
        json!({
            "id": r.get::<Uuid, _>("id"),
            "started_at": r.get::<chrono::DateTime<chrono::Utc>, _>("started_at"),
            "completed_at": r.get::<Option<chrono::DateTime<chrono::Utc>>, _>("completed_at"),
            "elapsed_seconds": r.get::<i32, _>("elapsed_seconds"),
            "section_scores": r.get::<Value, _>("section_scores_json"),
            "written_points": dec_to_f64(r.get::<Option<Decimal>, _>("written_points")),
            "written_max_points": dec_to_f64(r.get::<Option<Decimal>, _>("written_max_points")),
            "written_grade": dec_to_f64(r.get::<Option<Decimal>, _>("written_grade")),
            "oral_grade": dec_to_f64(r.get::<Option<Decimal>, _>("oral_grade")),
            "final_grade": dec_to_f64(r.get::<Option<Decimal>, _>("final_grade")),
            "notes": r.get::<String, _>("notes"),
        })
    })
    .collect::<Vec<_>>();

    Ok(Json(json!({
        "slug": row.get::<String, _>("document_slug"),
        "title": row.get::<String, _>("title"),
        "pruefungsbereich": row.get::<String, _>("pruefungsbereich"),
        "bm_gap": row.get::<Option<String>, _>("bm_gap"),
        "written_minutes": row.get::<i16, _>("written_minutes"),
        "written_max_points": dec_to_f64(row.get::<Option<Decimal>, _>("written_max_points")),
        "has_oral": row.get::<bool, _>("has_oral"),
        "oral_prep_minutes": row.get::<Option<i16>, _>("oral_prep_minutes"),
        "oral_exam_minutes": row.get::<Option<i16>, _>("oral_exam_minutes"),
        "sections": row.get::<Value, _>("sections_json"),
        "allowed_aids": row.get::<Value, _>("allowed_aids_json"),
        "body_markdown": row.get::<String, _>("body_markdown"),
        "toc": row.get::<Value, _>("toc_json"),
        "attempts": attempts,
    })))
}

async fn list_podcasts(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
) -> AppResult<Json<Value>> {
    let rows = sqlx::query(
        r#"
        SELECT pe.slug, pe.episode_code, pe.subject_slug, pe.title, pe.audio_filename,
               pe.turn_count, pe.word_count, pe.duration_seconds, pe.covered_chapters,
               up.position_seconds, up.playback_rate::float8 AS playback_rate,
               COALESCE(up.completed, false) AS completed
        FROM podcast_episodes pe
        LEFT JOIN user_podcast_progress up
            ON up.episode_slug = pe.slug AND up.user_id = $1
        ORDER BY pe.episode_code ASC
        "#,
    )
    .bind(user.id)
    .fetch_all(&state.pool)
    .await?;

    let episodes: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            let af: String = r.get("audio_filename");
            json!({
                "slug": r.get::<String, _>("slug"),
                "episode_code": r.get::<String, _>("episode_code"),
                "subject_slug": r.get::<Option<String>, _>("subject_slug"),
                "title": r.get::<String, _>("title"),
                "audio_filename": af,
                "audio_url": format!("/api/media/audio/{af}"),
                "turn_count": r.get::<i32, _>("turn_count"),
                "word_count": r.get::<i32, _>("word_count"),
                "duration_seconds": r.get::<Option<i32>, _>("duration_seconds"),
                "covered_chapters": r.get::<Vec<String>, _>("covered_chapters"),
                "progress": {
                    "position_seconds": r.get::<Option<i32>, _>("position_seconds").unwrap_or(0),
                    "playback_rate": r.get::<Option<f64>, _>("playback_rate").unwrap_or(1.0),
                    "completed": r.get::<bool, _>("completed"),
                }
            })
        })
        .collect();

    Ok(Json(json!({ "episodes": episodes })))
}

async fn get_podcast(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    Path(slug): Path<String>,
) -> AppResult<Json<Value>> {
    let r = sqlx::query(
        r#"
        SELECT pe.slug, pe.episode_code, pe.subject_slug, pe.title, pe.audio_filename,
               pe.turn_count, pe.word_count, pe.duration_seconds, pe.covered_chapters,
               pe.transcript_json,
               up.position_seconds, up.playback_rate::float8 AS playback_rate,
               COALESCE(up.completed, false) AS completed
        FROM podcast_episodes pe
        LEFT JOIN user_podcast_progress up
            ON up.episode_slug = pe.slug AND up.user_id = $2
        WHERE pe.slug = $1 OR pe.episode_code = upper($1)
        LIMIT 1
        "#,
    )
    .bind(&slug)
    .bind(user.id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::NotFound("podcast episode not found".into()))?;

    let af: String = r.get("audio_filename");
    Ok(Json(json!({
        "slug": r.get::<String, _>("slug"),
        "episode_code": r.get::<String, _>("episode_code"),
        "subject_slug": r.get::<Option<String>, _>("subject_slug"),
        "title": r.get::<String, _>("title"),
        "audio_filename": af,
        "audio_url": format!("/api/media/audio/{af}"),
        "turn_count": r.get::<i32, _>("turn_count"),
        "word_count": r.get::<i32, _>("word_count"),
        "duration_seconds": r.get::<Option<i32>, _>("duration_seconds"),
        "covered_chapters": r.get::<Vec<String>, _>("covered_chapters"),
        "transcript": r.get::<Value, _>("transcript_json"),
        "progress": {
            "position_seconds": r.get::<Option<i32>, _>("position_seconds").unwrap_or(0),
            "playback_rate": r.get::<Option<f64>, _>("playback_rate").unwrap_or(1.0),
            "completed": r.get::<bool, _>("completed"),
        }
    })))
}

#[derive(Debug, Deserialize)]
struct DiagramQuery {
    subject: Option<String>,
    category: Option<String>,
    q: Option<String>,
}

async fn list_diagrams(
    State(state): State<AppState>,
    RequireUser(_user): RequireUser,
    Query(query): Query<DiagramQuery>,
) -> AppResult<Json<Value>> {
    let q_like = query
        .q
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("%{}%", s.to_lowercase()));

    let rows = sqlx::query(
        r#"
        SELECT filename, title, category, subject_slug, width_px, height_px, byte_size, linked_doc_slugs
        FROM media_assets
        WHERE media_type = 'image'
          AND ($1::text IS NULL OR subject_slug = $1)
          AND ($2::text IS NULL OR category = $2)
          AND ($3::text IS NULL OR lower(filename) LIKE $3 OR lower(COALESCE(title, '')) LIKE $3)
        ORDER BY filename ASC
        "#,
    )
    .bind(query.subject.as_deref().filter(|s| !s.is_empty()))
    .bind(query.category.as_deref().filter(|s| !s.is_empty()))
    .bind(q_like.as_deref())
    .fetch_all(&state.pool)
    .await?;

    let diagrams: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            let fname: String = r.get("filename");
            json!({
                "filename": fname,
                "title": r.get::<Option<String>, _>("title"),
                "category": r.get::<Option<String>, _>("category"),
                "subject_slug": r.get::<Option<String>, _>("subject_slug"),
                "width_px": r.get::<Option<i32>, _>("width_px"),
                "height_px": r.get::<Option<i32>, _>("height_px"),
                "byte_size": r.get::<i64, _>("byte_size"),
                "url": format!("/api/media/diagrams/{fname}"),
                "linked_docs": r.get::<Vec<String>, _>("linked_doc_slugs"),
            })
        })
        .collect();

    Ok(Json(json!({ "diagrams": diagrams })))
}

#[derive(Debug, Deserialize)]
struct SearchQuery {
    q: Option<String>,
    #[serde(rename = "type")]
    kind: Option<String>,
    subject: Option<String>,
    limit: Option<i64>,
    offset: Option<i64>,
}

async fn search(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    Query(query): Query<SearchQuery>,
) -> AppResult<Json<Value>> {
    let raw_q = query.q.as_deref().unwrap_or("").trim();
    if raw_q.is_empty() {
        let engine = if state.opensearch.is_some() {
            "opensearch"
        } else {
            "postgres"
        };
        return Ok(Json(json!({
            "query": "",
            "engine": engine,
            "total": 0,
            "results": []
        })));
    }
    let limit = query.limit.unwrap_or(30).clamp(1, 100);
    let offset = query.offset.unwrap_or(0).max(0);
    let subject = query.subject.as_deref().filter(|s| !s.is_empty());
    let kind_filter = query.kind.as_deref().filter(|s| !s.is_empty());

    let mut results: Vec<Value> = Vec::new();
    let mut engine: &'static str = "postgres";
    let mut used_opensearch = false;
    // OpenSearch reports a real raw matching-document count and kind/subject facets.
    let mut opensearch_total: Option<usize> = None;
    let mut opensearch_facets: Option<crate::search::opensearch::SearchFacets> = None;
    let mut note_count: usize = 0;

    // 1. Try OpenSearch for shared curriculum content (strictly never stores user notes/errors!)
    if kind_filter != Some("note") {
        if let Some(os) = state.opensearch.as_ref() {
            match os.search(raw_q, kind_filter, subject, limit, offset).await {
                Ok(outcome) => {
                    used_opensearch = true;
                    engine = "opensearch";
                    opensearch_total = Some(outcome.total);
                    if !outcome.facets.is_empty() {
                        opensearch_facets = Some(outcome.facets);
                    }
                    for h in outcome.hits {
                        let mut row = json!({
                            "kind": h.kind,
                            "slug": h.slug,
                            "title": h.title,
                            "subject_slug": h.subject_slug,
                            "snippet": h.snippet,
                            "rank": h.rank,
                        });
                        if let Some(group_count) = h.group_count {
                            row["group_count"] = json!(group_count);
                        }
                        results.push(row);
                    }
                }
                Err(e) => {
                    tracing::warn!(error = %e, "OpenSearch query failed; falling back to PostgreSQL FTS");
                }
            }
        }
    }

    // 2. Graceful PostgreSQL FTS fallback when OpenSearch is unset or unavailable
    if !used_opensearch {
        if matches!(
            kind_filter,
            None | Some("chapter") | Some("probetest") | Some("podcast")
        ) {
            let doc_rows = sqlx::query(
                r#"
                SELECT slug, doc_type, subject_slug, title,
                       ts_headline('german', plain_text, websearch_to_tsquery('german', $1),
                                   'StartSel=<mark>, StopSel=</mark>, MaxWords=26, MinWords=10') AS snippet,
                       ts_rank(search_vector, websearch_to_tsquery('german', $1))::float8 AS rank
                FROM documents
                WHERE include_in_search = true
                  AND search_vector @@ websearch_to_tsquery('german', $1)
                  AND ($2::text IS NULL OR subject_slug = $2)
                  AND ($3::text IS NULL OR doc_type = $3)
                ORDER BY rank DESC
                LIMIT $4 OFFSET $5
                "#,
            )
            .bind(raw_q)
            .bind(subject)
            .bind(kind_filter)
            .bind(limit)
            .bind(offset)
            .fetch_all(&state.pool)
            .await?;

            for r in doc_rows {
                results.push(json!({
                    "kind": r.get::<String, _>("doc_type"),
                    "slug": r.get::<String, _>("slug"),
                    "title": r.get::<String, _>("title"),
                    "subject_slug": r.get::<Option<String>, _>("subject_slug"),
                    "snippet": crate::search::opensearch::sanitize_highlight_snippet(
                        &crate::search::opensearch::clean_snippet_text(&r.get::<String, _>("snippet")),
                    ),
                    "rank": r.get::<f64, _>("rank"),
                }));
            }
        }

        if matches!(kind_filter, None | Some("transcript")) {
            let pod_rows = sqlx::query(
                r#"
                SELECT slug, episode_code, subject_slug, title,
                       ts_rank(search_vector, websearch_to_tsquery('german', $1))::float8 AS rank
                FROM podcast_episodes
                WHERE search_vector @@ websearch_to_tsquery('german', $1)
                  AND ($2::text IS NULL OR subject_slug = $2)
                ORDER BY rank DESC
                LIMIT 10
                "#,
            )
            .bind(raw_q)
            .bind(subject)
            .fetch_all(&state.pool)
            .await?;

            for r in pod_rows {
                results.push(json!({
                    "kind": "transcript",
                    "slug": r.get::<String, _>("slug"),
                    "title": format!("{} — {}", r.get::<String, _>("episode_code"), r.get::<String, _>("title")),
                    "subject_slug": r.get::<Option<String>, _>("subject_slug"),
                    "snippet": "",
                    "rank": r.get::<f64, _>("rank"),
                }));
            }
        }

        if matches!(kind_filter, None | Some("diagram")) {
            let like_q = format!("%{}%", raw_q.to_lowercase());
            let diag_rows = sqlx::query(
                r#"
                SELECT filename, title, subject_slug
                FROM media_assets
                WHERE media_type = 'image'
                  AND ($2::text IS NULL OR subject_slug = $2)
                  AND (lower(filename) LIKE $1 OR lower(COALESCE(title, '')) LIKE $1)
                LIMIT 10
                "#,
            )
            .bind(&like_q)
            .bind(subject)
            .fetch_all(&state.pool)
            .await?;

            for r in diag_rows {
                let fname: String = r.get("filename");
                results.push(json!({
                    "kind": "diagram",
                    "slug": fname,
                    "title": r.get::<Option<String>, _>("title").unwrap_or(fname),
                    "subject_slug": r.get::<Option<String>, _>("subject_slug"),
                    "snippet": "",
                    "rank": 0.4,
                }));
            }
        }
    }

    // 3. Personal user-scoped notes always come strictly from PostgreSQL (filtered by verified user.id).
    if matches!(kind_filter, None | Some("note")) {
        let like_q = format!("%{}%", raw_q.to_lowercase());
        let note_rows = sqlx::query(
            r#"
            SELECT n.document_slug, d.title, d.subject_slug, left(n.body_markdown, 180) AS snippet
            FROM user_notes n
            JOIN documents d ON d.slug = n.document_slug
            WHERE n.user_id = $1
              AND lower(n.body_markdown) LIKE $2
              AND ($3::text IS NULL OR d.subject_slug = $3)
            LIMIT 10
            "#,
        )
        .bind(user.id)
        .bind(&like_q)
        .bind(subject)
        .fetch_all(&state.pool)
        .await?;

        for r in note_rows {
            note_count += 1;
            results.push(json!({
                "kind": "note",
                "slug": r.get::<String, _>("document_slug"),
                "title": format!("Notiz: {}", r.get::<String, _>("title")),
                "subject_slug": r.get::<Option<String>, _>("subject_slug"),
                "snippet": crate::search::opensearch::sanitize_highlight_snippet(
                    &crate::search::opensearch::clean_snippet_text(&r.get::<String, _>("snippet")),
                ),
                "rank": 0.5,
            }));
        }
    }

    // `total` semantics: with OpenSearch it is the real number of raw matching documents
    // after filters (transcript turns count individually; collapsed rows in `results` carry
    // `group_count`), plus personal notes which are never indexed. In the PostgreSQL
    // fallback it remains the number of returned rows.
    let total = match opensearch_total {
        Some(os_total) => os_total + note_count,
        None => results.len(),
    };
    let mut response = json!({
        "query": raw_q,
        "engine": engine,
        "total": total,
        "results": results,
    });
    if let Some(facets) = opensearch_facets {
        response["facets"] = json!({
            "kinds": facets.kinds,
            "subjects": facets.subjects,
        });
    }
    Ok(Json(response))
}

#[cfg(test)]
mod tests {
    const SOURCE: &str = include_str!("content_routes.rs");

    fn list_probetests_source() -> &'static str {
        let start = SOURCE
            .find("async fn list_probetests(")
            .expect("list_probetests handler");
        let end = SOURCE
            .find("async fn get_probetest(")
            .expect("get_probetest handler");
        assert!(start < end);
        &SOURCE[start..end]
    }

    #[test]
    fn list_probetests_exposes_sort_order_latest_attempt_and_document_slug() {
        let body = list_probetests_source();
        assert!(body.contains("pm.document_slug"));
        assert!(body.contains("pm.sort_order"));
        assert!(body.contains("ORDER BY pm.sort_order ASC"));
        assert!(body.contains("SELECT DISTINCT ON (pa.document_slug)"));
        assert!(body.contains("ORDER BY pa.document_slug, pa.started_at DESC, pa.id DESC"));

        assert!(body.contains("\"slug\": slug,"));
        assert!(body.contains("\"sort_order\": r.get::<i16, _>(\"sort_order\"),"));
        assert!(body.contains("\"latest_attempt\": latest_attempt,"));
        assert!(body.contains("\"document_slug\": slug,"));
        assert!(body.contains("\"latest_attempt\": latest_attempt"));
    }
}
