pub mod parser;
pub mod structured;
pub mod sync;

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::PathBuf;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubjectSpec {
    pub slug: String,
    pub folder_name: String,
    pub name: String,
    pub pruefungsbereich: String,
    pub sort_order: i16,
    pub accent_token: String,
    pub bm_gap_summary: String,
    pub tals_weight_pct: i16,
    pub target_grade_range: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocumentPayload {
    pub slug: String,
    pub vault_path: String,
    pub doc_type: String,
    pub subject_slug: Option<String>,
    pub chapter_number: Option<i16>,
    pub title: String,
    pub bm_gap: Option<String>,
    pub estimated_hours: Option<f64>,
    pub tags: Vec<String>,
    pub aliases: Vec<String>,
    pub frontmatter_json: Value,
    pub body_markdown: String,
    pub plain_text: String,
    pub toc_json: Value,
    pub outgoing_links: Vec<String>,
    pub embedded_media: Vec<String>,
    pub include_in_search: bool,
    pub content_hash: String,
    #[serde(default)]
    pub structured_json: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ObjectivePayload {
    pub document_slug: String,
    pub stable_key: String,
    pub section_heading: String,
    pub text: String,
    pub sort_order: i16,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProbetestPayload {
    pub document_slug: String,
    pub pruefungsbereich: String,
    pub written_minutes: i16,
    pub written_max_points: Option<f64>,
    pub has_oral: bool,
    pub oral_prep_minutes: Option<i16>,
    pub oral_exam_minutes: Option<i16>,
    pub sections_json: Value,
    pub allowed_aids_json: Value,
    pub sort_order: i16,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PodcastPayload {
    pub slug: String,
    pub episode_code: String,
    pub subject_slug: Option<String>,
    pub title: String,
    pub audio_filename: String,
    pub turn_count: i32,
    pub word_count: i32,
    pub duration_seconds: Option<i32>,
    pub covered_chapters: Vec<String>,
    pub transcript_json: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FlashcardPayload {
    pub document_slug: String,
    pub stable_key: String,
    pub subject_slug: Option<String>,
    pub front_markdown: String,
    pub back_markdown: String,
    pub sort_order: i16,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScheduleWeekPayload {
    pub phase_number: i16,
    pub phase_name: String,
    pub week_range_label: String,
    pub sort_order: i16,
    pub payload_json: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MilestoneTemplatePayload {
    pub milestone_key: String,
    pub title: String,
    pub target_label: Option<String>,
    pub due_date: Option<NaiveDate>,
    pub sort_order: i16,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaMetadataPayload {
    pub filename: String,
    pub media_type: String,
    pub category: Option<String>,
    pub mime_type: String,
    pub byte_size: i64,
    pub sha256_hex: String,
    pub storage_rel_path: String,
    pub subject_slug: Option<String>,
    pub title: Option<String>,
    pub duration_seconds: Option<i32>,
    pub width_px: Option<i32>,
    pub height_px: Option<i32>,
    pub linked_doc_slugs: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct DiscoveredMediaFile {
    pub meta: MediaMetadataPayload,
    pub kind: String, // "audio" | "diagrams"
    pub disk_path: PathBuf,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncContentPayload {
    pub sync_batch_id: Uuid,
    #[serde(default)]
    pub prune_missing: bool,
    /// Re-upsert every document even if its `content_hash` matches (used after
    /// parser changes such as the math-aware table splitter).
    #[serde(default)]
    pub force_resync: bool,
    pub subjects: Vec<SubjectSpec>,
    pub documents: Vec<DocumentPayload>,
    pub objectives: Vec<ObjectivePayload>,
    pub probetests: Vec<ProbetestPayload>,
    pub podcasts: Vec<PodcastPayload>,
    pub flashcards: Vec<FlashcardPayload>,
    pub schedule_weeks: Vec<ScheduleWeekPayload>,
    #[serde(default)]
    pub milestone_templates: Vec<MilestoneTemplatePayload>,
    #[serde(default)]
    pub media_metadata: Vec<MediaMetadataPayload>,
}

#[derive(Debug, Clone)]
pub struct ParsedVault {
    pub payload: SyncContentPayload,
    pub media_files: Vec<DiscoveredMediaFile>,
    pub stats: VaultStats,
}

#[derive(Debug, Clone, Serialize)]
pub struct VaultStats {
    pub markdown_files: usize,
    pub chapters: usize,
    pub mocs: usize,
    pub bundles_excluded: usize,
    pub probetests: usize,
    pub podcasts: usize,
    pub transcript_turns: usize,
    pub total_audio_seconds: i64,
    pub diagrams: usize,
    pub objectives: usize,
    pub flashcards: usize,
    pub milestones: usize,
    pub schedule_weeks: usize,
    pub wikilinks_resolved: usize,
    pub wikilinks_unresolved: usize,
    pub embeds_count: usize,
    pub structured_sections: usize,
    pub structured_exercises: usize,
    pub chapters_with_labs: usize,
}
