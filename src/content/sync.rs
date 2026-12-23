use crate::content::SyncContentPayload;
use crate::error::{AppError, AppResult};
use crate::media::validate_media_filename;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use sqlx::{PgConnection, PgPool, Row};
use std::collections::HashMap;
use std::path::Path;
use subtle::ConstantTimeEq;

#[derive(Debug, Clone, Serialize)]
pub struct SyncResult {
    pub sync_log_id: i64,
    pub upserted: usize,
    pub unchanged: usize,
    pub deleted: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncStatusManifest {
    pub document_hashes: HashMap<String, String>,
    pub media_hashes: HashMap<String, String>,
    pub recent_logs: Vec<SyncLogEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncLogEntry {
    pub id: i64,
    pub sync_kind: String,
    pub status: String,
    pub items_upserted: i32,
    pub items_unchanged: i32,
    pub items_deleted: i32,
    pub started_at: String,
    pub finished_at: Option<String>,
}

pub async fn get_sync_status(pool: &PgPool) -> AppResult<SyncStatusManifest> {
    let doc_rows = sqlx::query("SELECT slug, content_hash FROM documents")
        .fetch_all(pool)
        .await?;
    let mut document_hashes = HashMap::with_capacity(doc_rows.len());
    for row in doc_rows {
        document_hashes.insert(row.try_get("slug")?, row.try_get("content_hash")?);
    }

    let media_rows = sqlx::query("SELECT filename, sha256_hex FROM media_assets")
        .fetch_all(pool)
        .await?;
    let mut media_hashes = HashMap::with_capacity(media_rows.len());
    for row in media_rows {
        media_hashes.insert(row.try_get("filename")?, row.try_get("sha256_hex")?);
    }

    let log_rows = sqlx::query(
        r#"
        SELECT id, sync_kind, status, items_upserted, items_unchanged, items_deleted,
               started_at::text AS started_at, finished_at::text AS finished_at
        FROM sync_audit_log
        ORDER BY id DESC
        LIMIT 20
        "#,
    )
    .fetch_all(pool)
    .await?;

    let mut recent_logs = Vec::with_capacity(log_rows.len());
    for row in log_rows {
        recent_logs.push(SyncLogEntry {
            id: row.try_get("id")?,
            sync_kind: row.try_get("sync_kind")?,
            status: row.try_get("status")?,
            items_upserted: row.try_get("items_upserted")?,
            items_unchanged: row.try_get("items_unchanged")?,
            items_deleted: row.try_get("items_deleted")?,
            started_at: row.try_get("started_at")?,
            finished_at: row.try_get("finished_at")?,
        });
    }

    Ok(SyncStatusManifest {
        document_hashes,
        media_hashes,
        recent_logs,
    })
}

pub async fn upsert_content_batch(
    pool: &PgPool,
    payload: &SyncContentPayload,
) -> AppResult<SyncResult> {
    let log_id: i64 = sqlx::query_scalar(
        "INSERT INTO sync_audit_log (sync_kind, status) VALUES ('content', 'running') RETURNING id",
    )
    .fetch_one(pool)
    .await?;

    let res = upsert_content_inner(pool, payload).await;
    match res {
        Ok((upserted, unchanged, deleted)) => {
            sqlx::query(
                r#"
                UPDATE sync_audit_log
                SET finished_at = now(), status = 'ok',
                    items_upserted = $2, items_unchanged = $3, items_deleted = $4
                WHERE id = $1
                "#,
            )
            .bind(log_id)
            .bind(upserted as i32)
            .bind(unchanged as i32)
            .bind(deleted as i32)
            .execute(pool)
            .await?;

            Ok(SyncResult {
                sync_log_id: log_id,
                upserted,
                unchanged,
                deleted,
            })
        }
        Err(e) => {
            let _ = sqlx::query(
                "UPDATE sync_audit_log SET finished_at = now(), status = 'error', error_message = $2 WHERE id = $1",
            )
            .bind(log_id)
            .bind(e.to_string())
            .execute(pool)
            .await;
            Err(e)
        }
    }
}

/// Unchanged documents are skipped unless `force_resync` explicitly requests re-upsert.
fn should_skip_document(
    force_resync: bool,
    existing_hash: Option<&str>,
    incoming_hash: &str,
) -> bool {
    !force_resync && existing_hash == Some(incoming_hash)
}

async fn upsert_content_inner(
    pool: &PgPool,
    payload: &SyncContentPayload,
) -> AppResult<(usize, usize, usize)> {
    let mut tx = pool.begin().await?;
    let mut upserted = 0usize;
    let mut unchanged = 0usize;

    // 1. Subjects
    for s in &payload.subjects {
        sqlx::query(
            r#"
            INSERT INTO subjects (slug, folder_name, name, pruefungsbereich, sort_order,
                                  accent_token, bm_gap_summary, tals_weight_pct, target_grade_range, updated_at)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, now())
            ON CONFLICT (slug) DO UPDATE SET
                folder_name = EXCLUDED.folder_name,
                name = EXCLUDED.name,
                pruefungsbereich = EXCLUDED.pruefungsbereich,
                sort_order = EXCLUDED.sort_order,
                accent_token = EXCLUDED.accent_token,
                bm_gap_summary = EXCLUDED.bm_gap_summary,
                tals_weight_pct = EXCLUDED.tals_weight_pct,
                target_grade_range = EXCLUDED.target_grade_range,
                updated_at = now()
            "#,
        )
        .bind(&s.slug)
        .bind(&s.folder_name)
        .bind(&s.name)
        .bind(&s.pruefungsbereich)
        .bind(s.sort_order)
        .bind(&s.accent_token)
        .bind(&s.bm_gap_summary)
        .bind(s.tals_weight_pct)
        .bind(&s.target_grade_range)
        .execute(&mut *tx)
        .await?;
    }

    // 2. Existing document hashes for diffing
    let existing_rows = sqlx::query("SELECT slug, content_hash FROM documents")
        .fetch_all(&mut *tx)
        .await?;
    let mut existing_hashes: HashMap<String, String> = HashMap::with_capacity(existing_rows.len());
    for row in existing_rows {
        existing_hashes.insert(row.try_get("slug")?, row.try_get("content_hash")?);
    }

    // 3. Documents
    for doc in &payload.documents {
        if should_skip_document(
            payload.force_resync,
            existing_hashes.get(&doc.slug).map(String::as_str),
            &doc.content_hash,
        ) {
            unchanged += 1;
            continue;
        }
        let est_hours = doc
            .estimated_hours
            .and_then(|h| rust_decimal::Decimal::from_f64_retain(h).map(|d| d.round_dp(2)));

        sqlx::query(
            r#"
            INSERT INTO documents (
                slug, vault_path, doc_type, subject_slug, chapter_number, title, bm_gap,
                estimated_hours, tags, aliases, frontmatter_json, body_markdown, plain_text,
                toc_json, outgoing_links, embedded_media, include_in_search, content_hash,
                structured_json, synced_at
            )
            VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19,now())
            ON CONFLICT (slug) DO UPDATE SET
                vault_path = EXCLUDED.vault_path,
                doc_type = EXCLUDED.doc_type,
                subject_slug = EXCLUDED.subject_slug,
                chapter_number = EXCLUDED.chapter_number,
                title = EXCLUDED.title,
                bm_gap = EXCLUDED.bm_gap,
                estimated_hours = EXCLUDED.estimated_hours,
                tags = EXCLUDED.tags,
                aliases = EXCLUDED.aliases,
                frontmatter_json = EXCLUDED.frontmatter_json,
                body_markdown = EXCLUDED.body_markdown,
                plain_text = EXCLUDED.plain_text,
                toc_json = EXCLUDED.toc_json,
                outgoing_links = EXCLUDED.outgoing_links,
                embedded_media = EXCLUDED.embedded_media,
                include_in_search = EXCLUDED.include_in_search,
                content_hash = EXCLUDED.content_hash,
                structured_json = EXCLUDED.structured_json,
                synced_at = now()
            "#,
        )
        .bind(&doc.slug)
        .bind(&doc.vault_path)
        .bind(&doc.doc_type)
        .bind(&doc.subject_slug)
        .bind(doc.chapter_number)
        .bind(&doc.title)
        .bind(&doc.bm_gap)
        .bind(est_hours)
        .bind(&doc.tags)
        .bind(&doc.aliases)
        .bind(&doc.frontmatter_json)
        .bind(&doc.body_markdown)
        .bind(&doc.plain_text)
        .bind(&doc.toc_json)
        .bind(&doc.outgoing_links)
        .bind(&doc.embedded_media)
        .bind(doc.include_in_search)
        .bind(&doc.content_hash)
        .bind(&doc.structured_json)
        .execute(&mut *tx)
        .await?;
        upserted += 1;
    }

    // 4. Objectives (preserves user_objective_checks via stable_key!)
    for obj in &payload.objectives {
        sqlx::query(
            r#"
            INSERT INTO chapter_objectives (document_slug, stable_key, section_heading, text, sort_order)
            VALUES ($1, $2, $3, $4, $5)
            ON CONFLICT (document_slug, stable_key) DO UPDATE SET
                section_heading = EXCLUDED.section_heading,
                text = EXCLUDED.text,
                sort_order = EXCLUDED.sort_order
            "#,
        )
        .bind(&obj.document_slug)
        .bind(&obj.stable_key)
        .bind(&obj.section_heading)
        .bind(&obj.text)
        .bind(obj.sort_order)
        .execute(&mut *tx)
        .await?;
    }

    // 5. Probetest metadata
    for pt in &payload.probetests {
        let max_pts = pt
            .written_max_points
            .and_then(|p| rust_decimal::Decimal::from_f64_retain(p).map(|d| d.round_dp(2)));
        sqlx::query(
            r#"
            INSERT INTO probetest_meta (
                document_slug, pruefungsbereich, written_minutes, written_max_points,
                has_oral, oral_prep_minutes, oral_exam_minutes, sections_json,
                allowed_aids_json, sort_order
            )
            VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)
            ON CONFLICT (document_slug) DO UPDATE SET
                pruefungsbereich = EXCLUDED.pruefungsbereich,
                written_minutes = EXCLUDED.written_minutes,
                written_max_points = EXCLUDED.written_max_points,
                has_oral = EXCLUDED.has_oral,
                oral_prep_minutes = EXCLUDED.oral_prep_minutes,
                oral_exam_minutes = EXCLUDED.oral_exam_minutes,
                sections_json = EXCLUDED.sections_json,
                allowed_aids_json = EXCLUDED.allowed_aids_json,
                sort_order = EXCLUDED.sort_order
            "#,
        )
        .bind(&pt.document_slug)
        .bind(&pt.pruefungsbereich)
        .bind(pt.written_minutes)
        .bind(max_pts)
        .bind(pt.has_oral)
        .bind(pt.oral_prep_minutes)
        .bind(pt.oral_exam_minutes)
        .bind(&pt.sections_json)
        .bind(&pt.allowed_aids_json)
        .bind(pt.sort_order)
        .execute(&mut *tx)
        .await?;
    }

    // 6. Media metadata upsert (preserves uploaded files, enriches duration/dimensions/linked_doc_slugs)
    for m in &payload.media_metadata {
        sqlx::query(
            r#"
            INSERT INTO media_assets (
                filename, media_type, category, mime_type, byte_size, sha256_hex,
                storage_rel_path, subject_slug, title, duration_seconds, width_px, height_px,
                linked_doc_slugs, synced_at
            )
            VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,now())
            ON CONFLICT (filename) DO UPDATE SET
                media_type = EXCLUDED.media_type,
                category = EXCLUDED.category,
                mime_type = EXCLUDED.mime_type,
                byte_size = EXCLUDED.byte_size,
                sha256_hex = EXCLUDED.sha256_hex,
                storage_rel_path = EXCLUDED.storage_rel_path,
                subject_slug = COALESCE(EXCLUDED.subject_slug, media_assets.subject_slug),
                title = COALESCE(EXCLUDED.title, media_assets.title),
                duration_seconds = COALESCE(EXCLUDED.duration_seconds, media_assets.duration_seconds),
                width_px = COALESCE(EXCLUDED.width_px, media_assets.width_px),
                height_px = COALESCE(EXCLUDED.height_px, media_assets.height_px),
                linked_doc_slugs = EXCLUDED.linked_doc_slugs,
                synced_at = now()
            "#,
        )
        .bind(&m.filename)
        .bind(&m.media_type)
        .bind(&m.category)
        .bind(&m.mime_type)
        .bind(m.byte_size)
        .bind(&m.sha256_hex)
        .bind(&m.storage_rel_path)
        .bind(&m.subject_slug)
        .bind(&m.title)
        .bind(m.duration_seconds)
        .bind(m.width_px)
        .bind(m.height_px)
        .bind(&m.linked_doc_slugs)
        .execute(&mut *tx)
        .await?;
    }

    // 7. Podcasts (insert only when referenced media_assets row exists)
    for ep in &payload.podcasts {
        let transcript_text = transcript_plain_text(&ep.transcript_json);
        let media_exists: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM media_assets WHERE filename = $1)")
                .bind(&ep.audio_filename)
                .fetch_one(&mut *tx)
                .await?;
        if !media_exists {
            continue;
        }
        sqlx::query(
            r#"
            INSERT INTO podcast_episodes (
                slug, episode_code, subject_slug, title, audio_filename,
                turn_count, word_count, duration_seconds, covered_chapters,
                transcript_json, search_vector, synced_at
            )
            VALUES (
                $1,$2,$3,$4,$5,$6,$7,$8,$9,$10,
                setweight(to_tsvector('german', coalesce($4, '')), 'A') ||
                setweight(to_tsvector('german', coalesce($11, '')), 'C'),
                now()
            )
            ON CONFLICT (slug) DO UPDATE SET
                episode_code = EXCLUDED.episode_code,
                subject_slug = EXCLUDED.subject_slug,
                title = EXCLUDED.title,
                audio_filename = EXCLUDED.audio_filename,
                turn_count = EXCLUDED.turn_count,
                word_count = EXCLUDED.word_count,
                duration_seconds = COALESCE(EXCLUDED.duration_seconds, podcast_episodes.duration_seconds),
                covered_chapters = EXCLUDED.covered_chapters,
                transcript_json = EXCLUDED.transcript_json,
                search_vector = EXCLUDED.search_vector,
                synced_at = now()
            "#,
        )
        .bind(&ep.slug)
        .bind(&ep.episode_code)
        .bind(&ep.subject_slug)
        .bind(&ep.title)
        .bind(&ep.audio_filename)
        .bind(ep.turn_count)
        .bind(ep.word_count)
        .bind(ep.duration_seconds)
        .bind(&ep.covered_chapters)
        .bind(&ep.transcript_json)
        .bind(&transcript_text)
        .execute(&mut *tx)
        .await?;
    }

    // 8. Vault flashcards (preserves user_flashcards SM-2 state via stable_key!)
    for card in &payload.flashcards {
        sqlx::query(
            r#"
            INSERT INTO vault_flashcards (document_slug, stable_key, subject_slug, front_markdown, back_markdown, sort_order)
            VALUES ($1, $2, $3, $4, $5, $6)
            ON CONFLICT (document_slug, stable_key) DO UPDATE SET
                subject_slug = EXCLUDED.subject_slug,
                front_markdown = EXCLUDED.front_markdown,
                back_markdown = EXCLUDED.back_markdown,
                sort_order = EXCLUDED.sort_order
            "#,
        )
        .bind(&card.document_slug)
        .bind(&card.stable_key)
        .bind(&card.subject_slug)
        .bind(&card.front_markdown)
        .bind(&card.back_markdown)
        .bind(card.sort_order)
        .execute(&mut *tx)
        .await?;
    }

    // 9. Schedule weeks
    for w in &payload.schedule_weeks {
        sqlx::query(
            r#"
            INSERT INTO schedule_weeks (phase_number, phase_name, week_range_label, sort_order, payload_json)
            VALUES ($1, $2, $3, $4, $5)
            ON CONFLICT (sort_order) DO UPDATE SET
                phase_number = EXCLUDED.phase_number,
                phase_name = EXCLUDED.phase_name,
                week_range_label = EXCLUDED.week_range_label,
                payload_json = EXCLUDED.payload_json
            "#,
        )
        .bind(w.phase_number)
        .bind(&w.phase_name)
        .bind(&w.week_range_label)
        .bind(w.sort_order)
        .bind(&w.payload_json)
        .execute(&mut *tx)
        .await?;
    }

    // 10. Milestone templates
    for m in &payload.milestone_templates {
        sqlx::query(
            r#"
            INSERT INTO milestone_templates (milestone_key, title, target_label, due_date, sort_order)
            VALUES ($1, $2, $3, $4, $5)
            ON CONFLICT (milestone_key) DO UPDATE SET
                title = EXCLUDED.title,
                target_label = EXCLUDED.target_label,
                due_date = EXCLUDED.due_date,
                sort_order = EXCLUDED.sort_order
            "#,
        )
        .bind(&m.milestone_key)
        .bind(&m.title)
        .bind(&m.target_label)
        .bind(m.due_date)
        .bind(m.sort_order)
        .execute(&mut *tx)
        .await?;
    }

    tx.commit().await?;
    Ok((upserted, unchanged, 0))
}

fn transcript_plain_text(val: &Value) -> String {
    let Some(arr) = val.as_array() else {
        return String::new();
    };
    let mut out = String::new();
    for item in arr {
        if let Some(text) = item.get("text").and_then(Value::as_str) {
            out.push_str(text);
            out.push('\n');
        }
    }
    out
}

pub async fn store_media_upload(
    pool: &PgPool,
    media_root: &Path,
    kind: &str,
    filename: &str,
    expected_sha256: &str,
    bytes: &[u8],
) -> AppResult<String> {
    let mime = validate_media_filename(kind, filename)?;
    let max_bytes = match kind {
        "audio" => 64 * 1024 * 1024,
        "diagrams" => 16 * 1024 * 1024,
        _ => return Err(AppError::BadRequest("invalid media kind".into())),
    };
    if bytes.len() > max_bytes {
        return Err(AppError::PayloadTooLarge(format!(
            "media file exceeds {max_bytes} bytes limit"
        )));
    }

    let norm_expected = expected_sha256
        .trim()
        .trim_matches('"')
        .to_ascii_lowercase();
    if norm_expected.len() != 64 || !norm_expected.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(AppError::Validation(
            "X-Media-Sha256 header (64-char hex) is required".into(),
        ));
    }

    let actual_sha = hex::encode(Sha256::digest(bytes));
    let eq: bool = actual_sha.as_bytes().ct_eq(norm_expected.as_bytes()).into();
    if !eq {
        return Err(AppError::Validation(
            "X-Media-Sha256 does not match uploaded body".into(),
        ));
    }

    let target_dir = media_root.join(kind);
    tokio::fs::create_dir_all(&target_dir)
        .await
        .map_err(|e| AppError::Internal(e.into()))?;

    let canonical_root =
        std::fs::canonicalize(media_root).map_err(|e| AppError::Internal(e.into()))?;
    let canonical_dir =
        std::fs::canonicalize(&target_dir).map_err(|e| AppError::Internal(e.into()))?;
    if !canonical_dir.starts_with(&canonical_root) {
        return Err(AppError::Forbidden("media path escapes root".into()));
    }

    let tmp_name = format!(".{filename}.{}.tmp", uuid::Uuid::new_v4());
    let tmp_path = canonical_dir.join(tmp_name);
    let final_path = canonical_dir.join(filename);

    tokio::fs::write(&tmp_path, bytes)
        .await
        .map_err(|e| AppError::Internal(e.into()))?;
    tokio::fs::rename(&tmp_path, &final_path)
        .await
        .map_err(|e| {
            let _ = std::fs::remove_file(&tmp_path);
            AppError::Internal(e.into())
        })?;

    let media_type = if kind == "audio" { "audio" } else { "image" };
    let storage_rel = format!("{kind}/{filename}");
    let category = if kind == "audio" {
        "podcast_mp3"
    } else if filename.starts_with("Foto_") {
        "foto"
    } else {
        "grafik"
    };

    let (width_px, height_px) = if kind == "diagrams" {
        imagesize::blob_size(bytes)
            .map(|d| (Some(d.width as i32), Some(d.height as i32)))
            .unwrap_or((None, None))
    } else {
        (None, None)
    };

    let duration_secs = if kind == "audio" {
        mp3_duration::from_path(&final_path)
            .ok()
            .map(|d| d.as_secs_f64().round() as i32)
    } else {
        None
    };

    sqlx::query(
        r#"
        INSERT INTO media_assets (
            filename, media_type, category, mime_type, byte_size, sha256_hex,
            storage_rel_path, duration_seconds, width_px, height_px, synced_at
        )
        VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,now())
        ON CONFLICT (filename) DO UPDATE SET
            media_type = EXCLUDED.media_type,
            mime_type = EXCLUDED.mime_type,
            byte_size = EXCLUDED.byte_size,
            sha256_hex = EXCLUDED.sha256_hex,
            storage_rel_path = EXCLUDED.storage_rel_path,
            duration_seconds = COALESCE(EXCLUDED.duration_seconds, media_assets.duration_seconds),
            width_px = COALESCE(EXCLUDED.width_px, media_assets.width_px),
            height_px = COALESCE(EXCLUDED.height_px, media_assets.height_px),
            synced_at = now()
        "#,
    )
    .bind(filename)
    .bind(media_type)
    .bind(category)
    .bind(mime)
    .bind(bytes.len() as i64)
    .bind(&actual_sha)
    .bind(&storage_rel)
    .bind(duration_secs)
    .bind(width_px)
    .bind(height_px)
    .execute(pool)
    .await?;

    Ok(actual_sha)
}

/// Serialize mutations of one media object (`storage_rel_path`) across the upload route
/// and the admin migration route using a transaction-scoped PostgreSQL advisory lock.
///
/// Both callers must acquire this lock inside the same transaction that performs the
/// object write/DB update, using the canonical `{kind}/{filename}` storage key. This
/// prevents migration from overwriting a concurrent newer upload (and vice versa).
pub async fn lock_media_object(conn: &mut PgConnection, storage_rel_path: &str) -> AppResult<()> {
    let lock_key = format!("passerelle:media:{storage_rel_path}");
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1, 0))")
        .bind(lock_key)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// Upload media through the configured `MediaStore` (SeaweedFS S3 or local filesystem)
/// after strict filename validation, per-kind size bounds, and constant-time SHA-256 verification.
///
/// The caller must hold [`lock_media_object`] for `"{kind}/{filename}"` in the same
/// transaction as `conn`.
pub async fn store_media_via_store(
    conn: &mut PgConnection,
    store: &dyn crate::media::MediaStore,
    kind: &str,
    filename: &str,
    expected_sha256: &str,
    bytes: &[u8],
) -> AppResult<String> {
    let mime = validate_media_filename(kind, filename)?;
    let max_bytes = match kind {
        "audio" => 64 * 1024 * 1024,
        "diagrams" => 16 * 1024 * 1024,
        _ => return Err(AppError::BadRequest("invalid media kind".into())),
    };
    if bytes.len() > max_bytes {
        return Err(AppError::PayloadTooLarge(format!(
            "media file exceeds {max_bytes} bytes limit"
        )));
    }

    let norm_expected = expected_sha256
        .trim()
        .trim_matches('"')
        .to_ascii_lowercase();
    if norm_expected.len() != 64 || !norm_expected.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(AppError::Validation(
            "X-Media-Sha256 header (64-char hex) is required".into(),
        ));
    }

    let actual_sha = hex::encode(Sha256::digest(bytes));
    let eq: bool = actual_sha.as_bytes().ct_eq(norm_expected.as_bytes()).into();
    if !eq {
        return Err(AppError::Validation(
            "X-Media-Sha256 does not match uploaded body".into(),
        ));
    }

    let storage_rel = format!("{kind}/{filename}");
    store.put_object(&storage_rel, mime, bytes).await?;

    let media_type = if kind == "audio" { "audio" } else { "image" };
    let category = if kind == "audio" {
        "podcast_mp3"
    } else if filename.starts_with("Foto_") {
        "foto"
    } else {
        "grafik"
    };

    let (width_px, height_px) = if kind == "diagrams" {
        imagesize::blob_size(bytes)
            .map(|d| (Some(d.width as i32), Some(d.height as i32)))
            .unwrap_or((None, None))
    } else {
        (None, None)
    };

    let duration_secs = if kind == "audio" {
        let mut cursor = std::io::Cursor::new(bytes);
        mp3_duration::from_read(&mut cursor)
            .ok()
            .map(|d| d.as_secs_f64().round() as i32)
    } else {
        None
    };

    sqlx::query(
        r#"
        INSERT INTO media_assets (
            filename, media_type, category, mime_type, byte_size, sha256_hex,
            storage_rel_path, duration_seconds, width_px, height_px, synced_at
        )
        VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,now())
        ON CONFLICT (filename) DO UPDATE SET
            media_type = EXCLUDED.media_type,
            mime_type = EXCLUDED.mime_type,
            byte_size = EXCLUDED.byte_size,
            sha256_hex = EXCLUDED.sha256_hex,
            storage_rel_path = EXCLUDED.storage_rel_path,
            duration_seconds = COALESCE(EXCLUDED.duration_seconds, media_assets.duration_seconds),
            width_px = COALESCE(EXCLUDED.width_px, media_assets.width_px),
            height_px = COALESCE(EXCLUDED.height_px, media_assets.height_px),
            synced_at = now()
        "#,
    )
    .bind(filename)
    .bind(media_type)
    .bind(category)
    .bind(mime)
    .bind(bytes.len() as i64)
    .bind(&actual_sha)
    .bind(&storage_rel)
    .bind(duration_secs)
    .bind(width_px)
    .bind(height_px)
    .execute(&mut *conn)
    .await?;

    Ok(actual_sha)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn force_resync_bypasses_unchanged_hash_skip() {
        assert!(should_skip_document(false, Some("same-hash"), "same-hash"));
        assert!(!should_skip_document(true, Some("same-hash"), "same-hash"));
        assert!(!should_skip_document(false, Some("old-hash"), "new-hash"));
        assert!(!should_skip_document(false, None, "new-hash"));
    }

    #[test]
    fn sync_payload_deserializes_force_resync_with_false_default() {
        let base = serde_json::json!({
            "sync_batch_id": "00000000-0000-0000-0000-000000000001",
            "subjects": [],
            "documents": [],
            "objectives": [],
            "probetests": [],
            "podcasts": [],
            "flashcards": [],
            "schedule_weeks": []
        });
        let without_force: SyncContentPayload =
            serde_json::from_value(base.clone()).expect("payload without force_resync");
        assert!(!without_force.force_resync);

        let mut with_force = base;
        with_force["force_resync"] = serde_json::json!(true);
        let forced: SyncContentPayload =
            serde_json::from_value(with_force).expect("payload with force_resync");
        assert!(forced.force_resync);
    }
}
