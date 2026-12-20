use crate::content::{
    DiscoveredMediaFile, DocumentPayload, FlashcardPayload, MediaMetadataPayload,
    MilestoneTemplatePayload, ObjectivePayload, ParsedVault, PodcastPayload, ProbetestPayload,
    ScheduleWeekPayload, SubjectSpec, SyncContentPayload, VaultStats,
};
use anyhow::{anyhow, Context, Result};
use chrono::NaiveDate;
use regex::Regex;
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::Path;
use std::sync::OnceLock;
use uuid::Uuid;
use walkdir::WalkDir;

#[derive(Debug, Deserialize)]
struct TranscriptTurn {
    speaker: String,
    text: String,
}

pub fn canonical_subjects() -> Vec<SubjectSpec> {
    vec![
        SubjectSpec {
            slug: "mathematik".into(),
            folder_name: "01_Mathematik".into(),
            name: "Mathematik".into(),
            pruefungsbereich: "mathematik".into(),
            sort_order: 1,
            accent_token: "--subject-math".into(),
            bm_gap_summary: "Mittel–Hoch".into(),
            tals_weight_pct: 12,
            target_grade_range: Some("5.0–5.5".into()),
        },
        SubjectSpec {
            slug: "physik".into(),
            folder_name: "02_Physik".into(),
            name: "Physik".into(),
            pruefungsbereich: "naturwissenschaften".into(),
            sort_order: 2,
            accent_token: "--subject-phys".into(),
            bm_gap_summary: "Niedrig–Mittel".into(),
            tals_weight_pct: 6,
            target_grade_range: Some("5.0–5.5".into()),
        },
        SubjectSpec {
            slug: "chemie".into(),
            folder_name: "03_Chemie".into(),
            name: "Chemie".into(),
            pruefungsbereich: "naturwissenschaften".into(),
            sort_order: 3,
            accent_token: "--subject-chem".into(),
            bm_gap_summary: "Mittel".into(),
            tals_weight_pct: 8,
            target_grade_range: Some("4.5–5.0".into()),
        },
        SubjectSpec {
            slug: "biologie".into(),
            folder_name: "04_Biologie".into(),
            name: "Biologie".into(),
            pruefungsbereich: "naturwissenschaften".into(),
            sort_order: 4,
            accent_token: "--subject-bio".into(),
            bm_gap_summary: "Sehr hoch".into(),
            tals_weight_pct: 20,
            target_grade_range: Some("4.0–4.5".into()),
        },
        SubjectSpec {
            slug: "geschichte".into(),
            folder_name: "05_Geschichte".into(),
            name: "Geschichte".into(),
            pruefungsbereich: "geistes_sozial".into(),
            sort_order: 5,
            accent_token: "--subject-hist".into(),
            bm_gap_summary: "Hoch".into(),
            tals_weight_pct: 14,
            target_grade_range: Some("4.5–5.0".into()),
        },
        SubjectSpec {
            slug: "geografie".into(),
            folder_name: "06_Geografie".into(),
            name: "Geografie".into(),
            pruefungsbereich: "geistes_sozial".into(),
            sort_order: 6,
            accent_token: "--subject-geo".into(),
            bm_gap_summary: "Sehr hoch".into(),
            tals_weight_pct: 15,
            target_grade_range: Some("4.0–4.5".into()),
        },
        SubjectSpec {
            slug: "deutsch".into(),
            folder_name: "07_Deutsch".into(),
            name: "Deutsch".into(),
            pruefungsbereich: "deutsch".into(),
            sort_order: 7,
            accent_token: "--subject-de".into(),
            bm_gap_summary: "Mittel".into(),
            tals_weight_pct: 13,
            target_grade_range: Some("4.5–5.0".into()),
        },
        SubjectSpec {
            slug: "englisch".into(),
            folder_name: "08_Englisch".into(),
            name: "Englisch".into(),
            pruefungsbereich: "englisch".into(),
            sort_order: 8,
            accent_token: "--subject-en".into(),
            bm_gap_summary: "Mittel".into(),
            tals_weight_pct: 12,
            target_grade_range: Some("4.5–5.5".into()),
        },
    ]
}

pub fn subject_slug_from_folder(folder: &str) -> Option<&'static str> {
    match folder {
        "01_Mathematik" => Some("mathematik"),
        "02_Physik" => Some("physik"),
        "03_Chemie" => Some("chemie"),
        "04_Biologie" => Some("biologie"),
        "05_Geschichte" => Some("geschichte"),
        "06_Geografie" => Some("geografie"),
        "07_Deutsch" => Some("deutsch"),
        "08_Englisch" => Some("englisch"),
        _ => None,
    }
}

pub fn subject_slug_from_name(raw: &str) -> Option<&'static str> {
    let lower = raw.trim().to_ascii_lowercase();
    match lower.as_str() {
        "mathematik" | "mathe" | "math" => Some("mathematik"),
        "physik" | "phys" => Some("physik"),
        "chemie" | "chem" => Some("chemie"),
        "biologie" | "bio" => Some("biologie"),
        "geschichte" | "gs" | "hist" => Some("geschichte"),
        "geografie" | "geographie" | "gg" | "geo" => Some("geografie"),
        "deutsch" | "de" => Some("deutsch"),
        "englisch" | "english" | "en" => Some("englisch"),
        _ => None,
    }
}

pub fn infer_subject_from_filename(filename: &str) -> Option<String> {
    let lower = filename.to_ascii_lowercase();
    for (needle, slug) in [
        ("_math_", "mathematik"),
        ("_mathe_", "mathematik"),
        ("_mathematik_", "mathematik"),
        ("_phys_", "physik"),
        ("_physik_", "physik"),
        ("_chem_", "chemie"),
        ("_chemie_", "chemie"),
        ("_bio_", "biologie"),
        ("_biologie_", "biologie"),
        ("_gs_", "geschichte"),
        ("_hist_", "geschichte"),
        ("_geschichte_", "geschichte"),
        ("_gg_", "geografie"),
        ("_geo_", "geografie"),
        ("_geografie_", "geografie"),
        ("_de_", "deutsch"),
        ("_deutsch_", "deutsch"),
        ("_en_", "englisch"),
        ("_englisch_", "englisch"),
    ] {
        if lower.contains(needle) {
            return Some(slug.into());
        }
    }
    None
}

/// Split YAML frontmatter (`---\n...\n---`) from body markdown.
pub fn split_frontmatter(raw: &str) -> (Option<&str>, &str) {
    let normalized = raw.strip_prefix('\u{feff}').unwrap_or(raw);
    if !normalized.starts_with("---\n") && !normalized.starts_with("---\r\n") {
        return (None, normalized);
    }
    let after_open = if let Some(rest) = normalized.strip_prefix("---\r\n") {
        rest
    } else {
        &normalized[4..]
    };
    if let Some(idx) = after_open.find("\n---") {
        let fm = &after_open[..idx];
        let rest = &after_open[idx + 4..];
        let body = rest
            .strip_prefix("\r\n")
            .or_else(|| rest.strip_prefix('\n'))
            .unwrap_or(rest);
        (Some(fm), body)
    } else {
        (None, normalized)
    }
}

/// Strip unquoted inline YAML `# comment` from a scalar line (for template quirks).
fn sanitize_yaml_for_parse(fm: &str) -> String {
    let mut out = Vec::new();
    for line in fm.lines() {
        let mut in_single = false;
        let mut in_double = false;
        let mut escaped = false;
        let mut cut = line.len();
        for (i, ch) in line.char_indices() {
            if escaped {
                escaped = false;
                continue;
            }
            if ch == '\\' && in_double {
                escaped = true;
                continue;
            }
            if ch == '\'' && !in_double {
                in_single = !in_single;
            } else if ch == '"' && !in_single {
                in_double = !in_double;
            } else if ch == '#' && !in_single && !in_double && i > 0 {
                let prev = line[..i].chars().last().unwrap_or(' ');
                if prev.is_whitespace() {
                    cut = i;
                    break;
                }
            }
        }
        out.push(line[..cut].trim_end().to_string());
    }
    out.join("\n")
}

pub fn parse_frontmatter_json(raw_fm: Option<&str>) -> Value {
    let Some(fm) = raw_fm else {
        return json!({});
    };
    let cleaned = sanitize_yaml_for_parse(fm);
    serde_yaml::from_str::<serde_yaml::Value>(&cleaned)
        .ok()
        .and_then(|v| serde_json::to_value(v).ok())
        .unwrap_or_else(|| json!({}))
}

fn json_string_array(val: Option<&Value>) -> Vec<String> {
    let Some(v) = val else { return Vec::new() };
    match v {
        Value::Array(arr) => arr
            .iter()
            .filter_map(Value::as_str)
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect(),
        Value::String(s) => s
            .split(',')
            .map(|p| p.trim().to_string())
            .filter(|p| !p.is_empty())
            .collect(),
        _ => Vec::new(),
    }
}

/// Extract wikilink targets from markdown, unescaping `\|` inside tables.
/// Ignores embeds `![[...]]`.
pub fn extract_wikilinks(markdown: &str) -> Vec<String> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"(!)?\[\[([^\]]+)\]\]").expect("valid wikilink regex"));
    let mut out = Vec::new();
    for cap in re.captures_iter(markdown) {
        if cap.get(1).is_some() {
            continue; // skip embeds
        }
        let inner = cap[2].replace("\\|", "|");
        let target_part = inner.split('|').next().unwrap_or("").trim();
        let without_anchor = target_part.split('#').next().unwrap_or("").trim();
        if !without_anchor.is_empty() {
            out.push(without_anchor.to_string());
        }
    }
    out
}

/// Extract embedded media filenames `![[file.ext]]`.
pub fn extract_embeds(markdown: &str) -> Vec<String> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"!\[\[([^\]]+)\]\]").expect("valid embed regex"));
    let mut out = Vec::new();
    for cap in re.captures_iter(markdown) {
        let inner = cap[1].replace("\\|", "|");
        let file_part = inner.split('|').next().unwrap_or("").trim();
        if !file_part.is_empty() {
            let basename = file_part.rsplit('/').next().unwrap_or(file_part);
            out.push(basename.to_string());
        }
    }
    out
}

pub fn slugify_heading(text: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = false;
    for ch in text.chars() {
        let mapped = match ch {
            'ä' | 'Ä' => "ae",
            'ö' | 'Ö' => "oe",
            'ü' | 'Ü' => "ue",
            'ß' => "ss",
            _ => "",
        };
        if !mapped.is_empty() {
            out.push_str(mapped);
            prev_dash = false;
            continue;
        }
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
    }
    out.trim_matches('-').to_string()
}

pub fn extract_toc(markdown: &str) -> Value {
    static HEADING_RE: OnceLock<Regex> = OnceLock::new();
    let re = HEADING_RE.get_or_init(|| Regex::new(r"^(#{1,4})\s+(.+)$").expect("heading regex"));
    let mut in_fence = false;
    let mut items = Vec::new();
    for line in markdown.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            continue;
        }
        if let Some(cap) = re.captures(trimmed) {
            let level = cap[1].len();
            let text = cap[2].trim();
            if (2..=3).contains(&level) && !text.is_empty() {
                items.push(json!({
                    "level": level,
                    "id": slugify_heading(text),
                    "text": text,
                }));
            }
        }
    }
    Value::Array(items)
}

pub fn strip_markdown_for_fts(markdown: &str) -> String {
    static WIKILINK_RE: OnceLock<Regex> = OnceLock::new();
    static EMBED_RE: OnceLock<Regex> = OnceLock::new();
    static URL_RE: OnceLock<Regex> = OnceLock::new();
    let wl = WIKILINK_RE.get_or_init(|| Regex::new(r"\[\[([^\]]+)\]\]").unwrap());
    let em = EMBED_RE.get_or_init(|| Regex::new(r"!\[\[[^\]]+\]\]").unwrap());
    let url = URL_RE.get_or_init(|| Regex::new(r"https?://\S+").unwrap());

    let no_embeds = em.replace_all(markdown, " ");
    let no_wl = wl.replace_all(&no_embeds, |caps: &regex::Captures| {
        let inner = caps[1].replace("\\|", "|");
        inner.split('|').next_back().unwrap_or("").replace('_', " ")
    });
    let no_url = url.replace_all(&no_wl, " ");

    let mut out = String::with_capacity(no_url.len());
    let mut in_mermaid = false;
    for line in no_url.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("```mermaid") {
            in_mermaid = true;
            continue;
        }
        if trimmed.starts_with("```") {
            if in_mermaid {
                in_mermaid = false;
            }
            continue;
        }
        if in_mermaid {
            continue;
        }
        let cleaned = trimmed
            .trim_start_matches(['#', '>', '-', '*', ' '])
            .replace("**", "")
            .replace("__", "")
            .replace(['`', '|'], " ");
        if !cleaned.is_empty() {
            out.push_str(&cleaned);
            out.push('\n');
        }
    }
    out
}

fn sha256_hex(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

fn stable_key_for(parts: &[&str]) -> String {
    let mut hasher = Sha256::new();
    for (i, p) in parts.iter().enumerate() {
        if i > 0 {
            hasher.update(b"::");
        }
        hasher.update(p.trim().to_lowercase().as_bytes());
    }
    hex::encode(&hasher.finalize()[..8])
}

/// Extract chapter checkboxes (`- [ ] ...`) deterministically.
pub fn extract_objectives(document_slug: &str, body: &str) -> Vec<ObjectivePayload> {
    static HEADING_RE: OnceLock<Regex> = OnceLock::new();
    static CB_RE: OnceLock<Regex> = OnceLock::new();
    let h_re = HEADING_RE.get_or_init(|| Regex::new(r"^#{1,3}\s+(.+)$").unwrap());
    let cb_re = CB_RE.get_or_init(|| Regex::new(r"^\s*-\s*\[[ xX]\]\s+(.+)$").unwrap());

    let mut current_heading = "Lernziele".to_string();
    let mut seen_keys: HashMap<String, usize> = HashMap::new();
    let mut out = Vec::new();
    let mut in_fence = false;

    for line in body.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            continue;
        }
        if let Some(cap) = h_re.captures(trimmed) {
            current_heading = cap[1].trim().to_string();
            continue;
        }
        if let Some(cap) = cb_re.captures(line) {
            let text = cap[1].trim().to_string();
            let base = stable_key_for(&[document_slug, &current_heading, &text]);
            let count = seen_keys.entry(base.clone()).or_insert(0);
            let stable_key = if *count == 0 {
                base
            } else {
                format!("{base}-{count}")
            };
            *count += 1;

            out.push(ObjectivePayload {
                document_slug: document_slug.to_string(),
                stable_key,
                section_heading: current_heading.clone(),
                text,
                sort_order: (out.len() + 1) as i16,
            });
        }
    }
    out
}

/// Extract `#flashcards` Active Recall cards (`**Question** :: Answer`).
pub fn extract_flashcards(
    document_slug: &str,
    subject_slug: Option<&str>,
    body: &str,
) -> Vec<FlashcardPayload> {
    static HEADING_RE: OnceLock<Regex> = OnceLock::new();
    let h_re = HEADING_RE.get_or_init(|| Regex::new(r"^#{1,3}\s+(.+)$").unwrap());

    let mut in_fc = false;
    let mut in_fence = false;
    let mut seen_keys: HashMap<String, usize> = HashMap::new();
    let mut out = Vec::new();

    for line in body.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("```") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            continue;
        }
        if let Some(cap) = h_re.captures(trimmed) {
            let lower = cap[1].to_lowercase();
            in_fc = lower.contains("flashcard")
                || lower.contains("active recall")
                || lower.contains("karteikarten");
            continue;
        }
        if trimmed == "#flashcards" || trimmed.starts_with("#flashcards ") {
            in_fc = true;
            continue;
        }
        if in_fc {
            if let Some((front, back)) = trimmed.split_once(" :: ") {
                let f = front.trim().to_string();
                let b = back.trim().to_string();
                if !f.is_empty() && !b.is_empty() {
                    let base = stable_key_for(&[document_slug, &f]);
                    let count = seen_keys.entry(base.clone()).or_insert(0);
                    let stable_key = if *count == 0 {
                        base
                    } else {
                        format!("{base}-{count}")
                    };
                    *count += 1;

                    out.push(FlashcardPayload {
                        document_slug: document_slug.to_string(),
                        stable_key,
                        subject_slug: subject_slug.map(String::from),
                        front_markdown: f,
                        back_markdown: b,
                        sort_order: (out.len() + 1) as i16,
                    });
                }
            }
        }
    }
    out
}

pub fn extract_milestones_from_home(body: &str) -> Vec<MilestoneTemplatePayload> {
    static CB_RE: OnceLock<Regex> = OnceLock::new();
    static BOLD_RE: OnceLock<Regex> = OnceLock::new();
    let cb_re = CB_RE.get_or_init(|| Regex::new(r"^\s*-\s*\[[ xX]\]\s+(.+)$").unwrap());
    let bold_re = BOLD_RE.get_or_init(|| Regex::new(r"^\*\*([^*]+?):?\*\*\s*:?\s*(.+)$").unwrap());

    let mut out = Vec::new();
    for (idx, line) in body.lines().enumerate() {
        let Some(cap) = cb_re.captures(line) else {
            continue;
        };
        let raw = cap[1].trim();
        let (target_label, title) = if let Some(bc) = bold_re.captures(raw) {
            (
                Some(bc[1].trim().trim_end_matches(':').to_string()),
                bc[2].trim().to_string(),
            )
        } else {
            (None, raw.to_string())
        };
        let due_date = target_label.as_deref().and_then(guess_milestone_date);
        let milestone_key = format!("m_{}_{}", idx + 1, stable_key_for(&[&title]));
        out.push(MilestoneTemplatePayload {
            milestone_key,
            title,
            target_label,
            due_date,
            sort_order: (out.len() + 1) as i16,
        });
    }
    out
}

fn guess_milestone_date(label: &str) -> Option<NaiveDate> {
    let l = label.to_lowercase();
    if l.contains("dez 2026") {
        NaiveDate::from_ymd_opt(2026, 12, 31)
    } else if l.contains("märz 2027") || l.contains("maerz 2027") {
        NaiveDate::from_ymd_opt(2027, 3, 31)
    } else if l.contains("01. juni 2027") || l.contains("juni 2027") {
        if l.contains("01. juni") {
            NaiveDate::from_ymd_opt(2027, 6, 1)
        } else {
            NaiveDate::from_ymd_opt(2027, 6, 30)
        }
    } else if l.contains("juli 2027") {
        NaiveDate::from_ymd_opt(2027, 7, 31)
    } else if l.contains("13. august 2027") || l.contains("august 2027") {
        NaiveDate::from_ymd_opt(2027, 8, 9)
    } else if l.contains("sept 2027") || l.contains("september 2027") {
        NaiveDate::from_ymd_opt(2027, 8, 28)
    } else {
        None
    }
}

pub fn extract_schedule_weeks(body: &str) -> Vec<ScheduleWeekPayload> {
    static PHASE_RE: OnceLock<Regex> = OnceLock::new();
    let phase_re =
        PHASE_RE.get_or_init(|| Regex::new(r"^###\s+Phase\s+(\d+)\s*:\s*(.+)$").unwrap());

    let mut phase_num: i16 = 0;
    let mut phase_name = String::new();
    let mut in_table = false;
    let mut headers: Vec<String> = Vec::new();
    let mut out = Vec::new();

    for line in body.lines() {
        let trimmed = line.trim();
        if let Some(cap) = phase_re.captures(trimmed) {
            phase_num = cap[1].parse::<i16>().unwrap_or(0);
            phase_name = cap[2].trim().to_string();
            in_table = false;
            headers.clear();
            continue;
        }
        if phase_num == 0 {
            continue;
        }
        if trimmed.starts_with('|') && trimmed.ends_with('|') {
            // Split table row respecting escaped `\|`
            let cells = split_md_table_row(trimmed);
            if cells.iter().all(|c| {
                c.chars()
                    .all(|ch| ch == '-' || ch == ':' || ch.is_whitespace())
            }) {
                in_table = true;
                continue;
            }
            if !in_table {
                headers = cells;
                continue;
            }
            let week_label = cells
                .first()
                .map(|c| c.replace("**", "").replace('*', "").trim().to_string())
                .unwrap_or_default();
            if week_label.is_empty() {
                continue;
            }
            let linked_slugs: Vec<String> = cells
                .iter()
                .flat_map(|c| extract_wikilinks(c))
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect();

            let mut columns = serde_json::Map::new();
            for (i, cell) in cells.iter().enumerate() {
                let key = headers
                    .get(i)
                    .cloned()
                    .unwrap_or_else(|| format!("col_{i}"));
                columns.insert(key, Value::String(cell.clone()));
            }
            out.push(ScheduleWeekPayload {
                phase_number: phase_num,
                phase_name: phase_name.clone(),
                week_range_label: week_label,
                sort_order: (out.len() + 1) as i16,
                payload_json: json!({
                    "columns": columns,
                    "cells": cells,
                    "linked_docs": linked_slugs,
                }),
            });
        } else if in_table && trimmed.is_empty() {
            in_table = false;
            headers.clear();
        }
    }
    out
}

fn split_md_table_row(row: &str) -> Vec<String> {
    let inner = row.trim().trim_start_matches('|').trim_end_matches('|');
    let mut cells = Vec::new();
    let mut cur = String::new();
    let mut escaped = false;
    for ch in inner.chars() {
        if escaped {
            cur.push('\\');
            cur.push(ch);
            escaped = false;
            continue;
        }
        if ch == '\\' {
            escaped = true;
            continue;
        }
        if ch == '|' {
            cells.push(cur.trim().to_string());
            cur.clear();
        } else {
            cur.push(ch);
        }
    }
    if escaped {
        cur.push('\\');
    }
    cells.push(cur.trim().to_string());
    cells
}

pub fn probetest_metadata_for(slug: &str) -> Option<ProbetestPayload> {
    match slug {
        "01_Probetest_Mathematik_Schriftlich_und_Muendlich" => Some(ProbetestPayload {
            document_slug: slug.into(),
            pruefungsbereich: "mathematik".into(),
            written_minutes: 180,
            written_max_points: Some(60.0),
            has_oral: true,
            oral_prep_minutes: Some(15),
            oral_exam_minutes: Some(15),
            sections_json: json!([
                { "code": "A", "label": "Algebra & Gleichungen", "subject_slug": "mathematik", "max_points": 15, "minutes": 40 },
                { "code": "B", "label": "Funktionen & Wachstum", "subject_slug": "mathematik", "max_points": 12, "minutes": 35 },
                { "code": "C", "label": "Analysis (Diff./Int.)", "subject_slug": "mathematik", "max_points": 13, "minutes": 40 },
                { "code": "D", "label": "Vektorgeometrie", "subject_slug": "mathematik", "max_points": 12, "minutes": 35 },
                { "code": "E", "label": "Stochastik", "subject_slug": "mathematik", "max_points": 8, "minutes": 30 }
            ]),
            allowed_aids_json: json!([
                "Fundamentum Mathematik und Physik",
                "Nicht-grafikfähiger Taschenrechner (TI-30X o.ä.)"
            ]),
            sort_order: 1,
        }),
        "02_Probetest_Naturwissenschaften_Bio_Chemie_Physik" => Some(ProbetestPayload {
            document_slug: slug.into(),
            pruefungsbereich: "naturwissenschaften".into(),
            written_minutes: 240,
            written_max_points: Some(90.0),
            has_oral: false,
            oral_prep_minutes: None,
            oral_exam_minutes: None,
            sections_json: json!([
                { "code": "BIO", "label": "Biologie (B1–B5)", "subject_slug": "biologie", "max_points": 30, "minutes": 80 },
                { "code": "CHEM", "label": "Chemie (C1–C6)", "subject_slug": "chemie", "max_points": 30, "minutes": 80 },
                { "code": "PHYS", "label": "Physik (P1–P5)", "subject_slug": "physik", "max_points": 30, "minutes": 80 }
            ]),
            allowed_aids_json: json!([
                "Fundamentum Mathematik und Physik",
                "Periodensystem",
                "Nicht-grafikfähiger Taschenrechner"
            ]),
            sort_order: 2,
        }),
        "03_Probetest_Geistes_und_Sozialwissenschaften_GS_GG" => Some(ProbetestPayload {
            document_slug: slug.into(),
            pruefungsbereich: "geistes_sozial".into(),
            written_minutes: 240,
            written_max_points: Some(80.0),
            has_oral: false,
            oral_prep_minutes: None,
            oral_exam_minutes: None,
            sections_json: json!([
                { "code": "GS", "label": "Geschichte (3 Aufgaben)", "subject_slug": "geschichte", "max_points": 40, "minutes": 120 },
                { "code": "GG", "label": "Geografie inkl. China 2027 (3 Aufgaben)", "subject_slug": "geografie", "max_points": 40, "minutes": 120 }
            ]),
            allowed_aids_json: json!(["Schweizer Weltatlas (ohne Notizen)"]),
            sort_order: 3,
        }),
        "04_Probetest_Deutsch_Schriftlich_und_Muendlich" => Some(ProbetestPayload {
            document_slug: slug.into(),
            pruefungsbereich: "deutsch".into(),
            written_minutes: 240,
            written_max_points: None,
            has_oral: true,
            oral_prep_minutes: Some(15),
            oral_exam_minutes: Some(15),
            sections_json: json!([
                { "code": "A", "label": "Thema A: Dialektische Erörterung", "subject_slug": "deutsch", "max_points": null, "minutes": 240 },
                { "code": "B", "label": "Thema B: Literarische Textanalyse", "subject_slug": "deutsch", "max_points": null, "minutes": 240 },
                { "code": "C", "label": "Thema C: Freier Essay", "subject_slug": "deutsch", "max_points": null, "minutes": 240 }
            ]),
            allowed_aids_json: json!(["Rechtschreibewörterbuch (Duden)"]),
            sort_order: 4,
        }),
        "05_Probetest_Englisch_Schriftlich_und_Muendlich" => Some(ProbetestPayload {
            document_slug: slug.into(),
            pruefungsbereich: "englisch".into(),
            written_minutes: 180,
            written_max_points: Some(80.0),
            has_oral: true,
            oral_prep_minutes: Some(15),
            oral_exam_minutes: Some(15),
            sections_json: json!([
                { "code": "READ", "label": "Reading Comprehension & Text Analysis", "subject_slug": "englisch", "max_points": 25, "minutes": 60 },
                { "code": "USE", "label": "Use of English (C1 Grammar)", "subject_slug": "englisch", "max_points": 25, "minutes": 45 },
                { "code": "WRITE", "label": "Academic Writing", "subject_slug": "englisch", "max_points": 30, "minutes": 75 }
            ]),
            allowed_aids_json: json!(["Monolingual dictionary (e.g. Oxford Advanced Learner's)"]),
            sort_order: 5,
        }),
        _ => None,
    }
}

fn classify_doc(rel_path: &str, stem: &str) -> (&'static str, Option<&'static str>, bool) {
    let mut parts = rel_path.split('/');
    let top = parts.next().unwrap_or("");
    let second = parts.next().unwrap_or("");

    if rel_path == "Welcome.md" {
        return ("welcome", None, true);
    }
    if top == "00_Dashboard" {
        return ("dashboard", None, true);
    }
    if top == "99_Templates" {
        return ("template", None, false);
    }
    if top == "98_Skizzen" {
        return ("moc", None, true);
    }
    if top == "09_Probetests" {
        if stem.starts_with("00_MOC_") {
            return ("moc", None, true);
        }
        return ("probetest", None, true);
    }
    if top == "10_Podcasts" {
        if second == "NotebookLM_Pakete" {
            return ("bundle", infer_subject_from_bundle(stem), false);
        }
        if stem.starts_with("00_MOC_") {
            return ("moc", None, true);
        }
        return ("podcast", infer_subject_from_podcast(stem), true);
    }
    if let Some(subj) = subject_slug_from_folder(top) {
        if stem.starts_with("00_MOC_") {
            return ("moc", Some(subj), true);
        }
        return ("chapter", Some(subj), true);
    }
    ("dashboard", None, true)
}

fn infer_subject_from_bundle(stem: &str) -> Option<&'static str> {
    let lower = stem.to_ascii_lowercase();
    for (needle, slug) in [
        ("mathematik", "mathematik"),
        ("physik", "physik"),
        ("chemie", "chemie"),
        ("biologie", "biologie"),
        ("geschichte", "geschichte"),
        ("geografie", "geografie"),
        ("deutsch", "deutsch"),
        ("englisch", "englisch"),
    ] {
        if lower.contains(needle) {
            return Some(slug);
        }
    }
    None
}

fn infer_subject_from_podcast(stem: &str) -> Option<&'static str> {
    let lower = stem.to_ascii_lowercase();
    for (needle, slug) in [
        ("_biologie_", "biologie"),
        ("_geografie_", "geografie"),
        ("_geschichte_", "geschichte"),
        ("_mathematik_", "mathematik"),
        ("_physik_", "physik"),
        ("_chemie_", "chemie"),
        ("_deutsch_", "deutsch"),
        ("_englisch_", "englisch"),
    ] {
        if lower.contains(needle) {
            return Some(slug);
        }
    }
    None
}

fn episode_code_from_stem(stem: &str) -> Option<String> {
    static EP_RE: OnceLock<Regex> = OnceLock::new();
    let re = EP_RE.get_or_init(|| Regex::new(r"^(EP\d{2})_").unwrap());
    re.captures(stem).map(|c| c[1].to_string())
}

fn covered_chapters_from_podcast_md(body: &str) -> Vec<String> {
    let mut in_section = false;
    let mut links = Vec::new();
    for line in body.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("## ") {
            in_section = trimmed.to_lowercase().contains("abgedeckte kapitel");
            continue;
        }
        if in_section {
            links.extend(extract_wikilinks(trimmed));
        }
    }
    links
}

fn parse_mp3_duration_secs(path: &Path) -> Option<i32> {
    mp3_duration::from_path(path)
        .ok()
        .map(|d| d.as_secs_f64().round() as i32)
}

fn parse_diagram_title(filename: &str) -> String {
    let stem = filename
        .rsplit_once('.')
        .map(|(s, _)| s)
        .unwrap_or(filename);
    stem.replace("Grafik_", "")
        .replace("Foto_", "")
        .replace('_', " ")
}

/// Parse the complete Passerelle Obsidian vault (read-only!).
pub fn parse_vault(vault_root: &Path) -> Result<ParsedVault> {
    parse_vault_with_supplements(vault_root, None)
}

/// Parse the Passerelle Obsidian vault plus an optional supplements directory (e.g. `content/supplements`).
/// Supplements follow the exact same folder layout (`01_Mathematik/*.md`, etc.), reject duplicate slugs,
/// and participate in wikilink resolution, Lernziele, `#flashcards`, FTS, OpenSearch, and `blocks[]`.
pub fn parse_vault_with_supplements(
    vault_root: &Path,
    supplements_root: Option<&Path>,
) -> Result<ParsedVault> {
    if !vault_root.is_dir() {
        return Err(anyhow!(
            "vault path does not exist or is not a directory: {}",
            vault_root.display()
        ));
    }

    let subjects = canonical_subjects();
    let mut md_paths: Vec<(String, String, std::path::PathBuf)> = Vec::new(); // (display_vault_path, classify_rel_path, full_path)
    let mut media_disk_audio: BTreeMap<String, std::path::PathBuf> = BTreeMap::new();
    let mut media_disk_diagrams: BTreeMap<String, std::path::PathBuf> = BTreeMap::new();
    let mut transcript_paths: BTreeMap<String, std::path::PathBuf> = BTreeMap::new();

    for entry in WalkDir::new(vault_root)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| {
            let name = e.file_name().to_string_lossy();
            !(e.depth() > 0 && name.starts_with('.'))
        })
    {
        let entry = entry?;
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.path();
        let rel = path
            .strip_prefix(vault_root)?
            .to_string_lossy()
            .replace('\\', "/");

        if rel.ends_with(".md") {
            md_paths.push((rel.clone(), rel, path.to_path_buf()));
        } else if rel.starts_with("10_Podcasts/Audio/") && rel.ends_with(".mp3") {
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                media_disk_audio.insert(name.to_string(), path.to_path_buf());
            }
        } else if rel.starts_with("10_Podcasts/Skripte_JSON/") && rel.ends_with(".json") {
            if let Some(stem) = path.file_stem().and_then(|n| n.to_str()) {
                transcript_paths.insert(stem.to_string(), path.to_path_buf());
            }
        } else if rel.starts_with("98_Skizzen/") {
            let lower = rel.to_ascii_lowercase();
            if lower.ends_with(".png")
                || lower.ends_with(".jpg")
                || lower.ends_with(".jpeg")
                || lower.ends_with(".webp")
            {
                if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                    media_disk_diagrams.insert(name.to_string(), path.to_path_buf());
                }
            }
        }
    }

    if let Some(supp_root) = supplements_root {
        if supp_root.is_dir() {
            for entry in WalkDir::new(supp_root)
                .follow_links(false)
                .into_iter()
                .filter_entry(|e| {
                    let name = e.file_name().to_string_lossy();
                    !(e.depth() > 0 && name.starts_with('.'))
                })
            {
                let entry = entry?;
                if !entry.file_type().is_file() {
                    continue;
                }
                let path = entry.path();
                let rel = path
                    .strip_prefix(supp_root)?
                    .to_string_lossy()
                    .replace('\\', "/");
                if rel.ends_with(".md") {
                    md_paths.push((format!("supplements/{rel}"), rel, path.to_path_buf()));
                }
            }
        }
    }

    md_paths.sort_by(|a, b| a.0.cmp(&b.0));

    // Pass 1: parse all markdown documents and collect slugs & aliases
    let mut slug_set: HashSet<String> = HashSet::new();
    let mut alias_map: HashMap<String, String> = HashMap::new();
    let mut documents: Vec<DocumentPayload> = Vec::new();
    let mut objectives: Vec<ObjectivePayload> = Vec::new();
    let mut probetests: Vec<ProbetestPayload> = Vec::new();
    let mut flashcards: Vec<FlashcardPayload> = Vec::new();
    let mut schedule_weeks: Vec<ScheduleWeekPayload> = Vec::new();
    let mut milestone_templates: Vec<MilestoneTemplatePayload> = Vec::new();
    let mut raw_links_by_slug: HashMap<String, Vec<String>> = HashMap::new();
    let mut media_backrefs: HashMap<String, BTreeSet<String>> = HashMap::new();
    let mut podcast_md_meta: HashMap<String, (String, String, Option<String>, Vec<String>)> =
        HashMap::new();

    let mut chapters_count = 0usize;
    let mut mocs_count = 0usize;
    let mut bundles_excluded = 0usize;
    let mut embeds_total = 0usize;

    for (rel_path, classify_rel, full_path) in &md_paths {
        let stem = full_path
            .file_stem()
            .and_then(|s| s.to_str())
            .ok_or_else(|| anyhow!("invalid filename: {}", full_path.display()))?
            .to_string();

        if slug_set.contains(&stem) {
            return Err(anyhow!(
                "duplicate document slug '{}' detected at {}",
                stem,
                rel_path
            ));
        }

        let raw_bytes = fs::read(full_path)
            .with_context(|| format!("failed reading {}", full_path.display()))?;
        let content_hash = sha256_hex(&raw_bytes);
        let raw_text = String::from_utf8(raw_bytes)
            .with_context(|| format!("non-UTF8 markdown: {}", full_path.display()))?;

        let (fm_raw, body) = split_frontmatter(&raw_text);
        let fm_json = parse_frontmatter_json(fm_raw);

        let (doc_type, folder_subject, include_in_search) = classify_doc(classify_rel, &stem);
        let subject_slug = fm_json
            .get("subject")
            .and_then(Value::as_str)
            .and_then(subject_slug_from_name)
            .or(folder_subject)
            .map(String::from);

        let title = fm_json
            .get("title")
            .and_then(Value::as_str)
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| stem.replace('_', " "));

        let chapter_number = fm_json
            .get("chapter")
            .and_then(|v| {
                v.as_i64()
                    .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
            })
            .map(|n| n as i16);

        let bm_gap = fm_json
            .get("bm_gap")
            .and_then(Value::as_str)
            .map(|s| s.trim().to_lowercase())
            .filter(|s| matches!(s.as_str(), "niedrig" | "mittel" | "hoch" | "sehr hoch"));

        let estimated_hours = fm_json.get("estimated_hours").and_then(|v| {
            v.as_f64()
                .or_else(|| v.as_str().and_then(|s| s.parse::<f64>().ok()))
        });

        let tags = json_string_array(fm_json.get("tags"));
        let aliases = json_string_array(fm_json.get("aliases"));
        let raw_links = extract_wikilinks(body);
        let embedded_media = extract_embeds(body);
        embeds_total += embedded_media.len();

        for m in &embedded_media {
            media_backrefs
                .entry(m.clone())
                .or_default()
                .insert(stem.clone());
        }

        let toc_json = extract_toc(body);
        let plain_text = strip_markdown_for_fts(body);

        slug_set.insert(stem.clone());
        for a in &aliases {
            alias_map.insert(a.to_lowercase(), stem.clone());
        }
        raw_links_by_slug.insert(stem.clone(), raw_links);

        match doc_type {
            "chapter" => {
                chapters_count += 1;
                objectives.extend(extract_objectives(&stem, body));
                flashcards.extend(extract_flashcards(&stem, subject_slug.as_deref(), body));
            }
            "moc" => {
                mocs_count += 1;
            }
            "bundle" => {
                bundles_excluded += 1;
            }
            "probetest" => {
                if let Some(meta) = probetest_metadata_for(&stem) {
                    probetests.push(meta);
                }
            }
            "podcast" => {
                if let Some(ep_code) = episode_code_from_stem(&stem) {
                    let covered = covered_chapters_from_podcast_md(body);
                    podcast_md_meta.insert(
                        stem.clone(),
                        (ep_code, title.clone(), subject_slug.clone(), covered),
                    );
                }
            }
            "dashboard" => {
                if stem == "00_HOME_Passerelle_2027" {
                    milestone_templates = extract_milestones_from_home(body);
                } else if stem == "03_Zeitplan_Passerelle_2027" {
                    schedule_weeks = extract_schedule_weeks(body);
                }
            }
            _ => {}
        }

        documents.push(DocumentPayload {
            slug: stem,
            vault_path: rel_path.clone(),
            doc_type: doc_type.into(),
            subject_slug,
            chapter_number,
            title,
            bm_gap,
            estimated_hours,
            tags,
            aliases,
            frontmatter_json: fm_json,
            body_markdown: body.to_string(),
            plain_text,
            toc_json,
            outgoing_links: Vec::new(),
            embedded_media: embedded_media
                .into_iter()
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect(),
            include_in_search,
            content_hash,
            structured_json: json!({}),
        });
    }

    // Build lookup maps for structured interactive Learning Studio payloads
    let podcast_title_map: HashMap<String, String> = podcast_md_meta
        .iter()
        .map(|(slug, (_code, title, _subj, _cov))| (slug.clone(), title.clone()))
        .collect();
    let mut obj_by_doc: HashMap<String, Vec<ObjectivePayload>> = HashMap::new();
    for obj in &objectives {
        obj_by_doc
            .entry(obj.document_slug.clone())
            .or_default()
            .push(obj.clone());
    }
    let mut fc_by_doc: HashMap<String, Vec<FlashcardPayload>> = HashMap::new();
    for fc in &flashcards {
        fc_by_doc
            .entry(fc.document_slug.clone())
            .or_default()
            .push(fc.clone());
    }

    let mut structured_sections_total = 0usize;
    let mut structured_exercises_total = 0usize;
    let mut chapters_with_labs = 0usize;

    // Pass 2: resolve wikilinks against exact slugs + aliases, and build structured JSON
    let mut wikilinks_resolved = 0usize;
    let mut wikilinks_unresolved = 0usize;
    for doc in &mut documents {
        if let Some(raw_links) = raw_links_by_slug.get(&doc.slug) {
            let mut resolved = BTreeSet::new();
            for target in raw_links {
                let target_base = target.rsplit('/').next().unwrap_or(target);
                let target_no_md = target_base.strip_suffix(".md").unwrap_or(target_base);
                if slug_set.contains(target_no_md) {
                    resolved.insert(target_no_md.to_string());
                    wikilinks_resolved += 1;
                } else if let Some(alias_slug) = alias_map.get(&target_no_md.to_lowercase()) {
                    resolved.insert(alias_slug.clone());
                    wikilinks_resolved += 1;
                } else if doc.doc_type != "template" {
                    wikilinks_unresolved += 1;
                }
            }
            doc.outgoing_links = resolved.into_iter().collect();
        }

        if doc.doc_type != "bundle" && doc.doc_type != "template" {
            let doc_objs = obj_by_doc.get(&doc.slug).map(Vec::as_slice).unwrap_or(&[]);
            let doc_fcs = fc_by_doc.get(&doc.slug).map(Vec::as_slice).unwrap_or(&[]);
            let structured = crate::content::structured::build_structured_content_with_title(
                &doc.slug,
                &doc.title,
                doc.subject_slug.as_deref(),
                doc.chapter_number,
                &doc.body_markdown,
                doc_objs,
                doc_fcs,
                &podcast_title_map,
            );
            if doc.doc_type == "chapter" {
                structured_sections_total += structured.sections.len();
                structured_exercises_total += structured.exercises.len();
                if !structured.lab_ids.is_empty() {
                    chapters_with_labs += 1;
                }
            }
            doc.structured_json = crate::content::structured::structured_to_json(&structured);
        }
    }

    // Pass 3: Media discovery + real MP3 duration + image dimensions
    let mut media_files: Vec<DiscoveredMediaFile> = Vec::new();
    let mut audio_durations: HashMap<String, Option<i32>> = HashMap::new();
    let mut total_audio_seconds = 0i64;

    for (filename, path) in &media_disk_audio {
        let bytes = fs::read(path).with_context(|| format!("failed reading {}", path.display()))?;
        let sha = sha256_hex(&bytes);
        let duration_secs = parse_mp3_duration_secs(path);
        if let Some(s) = duration_secs {
            total_audio_seconds += s as i64;
        }
        audio_durations.insert(filename.clone(), duration_secs);

        let linked_docs = media_backrefs
            .get(filename)
            .map(|s| s.iter().cloned().collect())
            .unwrap_or_default();

        let subject_slug = filename
            .strip_suffix(".mp3")
            .and_then(infer_subject_from_podcast)
            .map(String::from);

        let meta = MediaMetadataPayload {
            filename: filename.clone(),
            media_type: "audio".into(),
            category: Some("podcast_mp3".into()),
            mime_type: "audio/mpeg".into(),
            byte_size: bytes.len() as i64,
            sha256_hex: sha,
            storage_rel_path: format!("audio/{filename}"),
            subject_slug,
            title: Some(
                filename
                    .strip_suffix(".mp3")
                    .unwrap_or(filename)
                    .replace('_', " "),
            ),
            duration_seconds: duration_secs,
            width_px: None,
            height_px: None,
            linked_doc_slugs: linked_docs,
        };
        media_files.push(DiscoveredMediaFile {
            meta,
            kind: "audio".into(),
            disk_path: path.clone(),
        });
    }

    for (filename, path) in &media_disk_diagrams {
        let bytes = fs::read(path).with_context(|| format!("failed reading {}", path.display()))?;
        let sha = sha256_hex(&bytes);
        let lower = filename.to_ascii_lowercase();
        let mime = if lower.ends_with(".png") {
            "image/png"
        } else if lower.ends_with(".webp") {
            "image/webp"
        } else {
            "image/jpeg"
        };
        let category = if filename.starts_with("Foto_") {
            "foto"
        } else {
            "grafik"
        };
        let (width_px, height_px) = imagesize::blob_size(&bytes)
            .map(|d| (Some(d.width as i32), Some(d.height as i32)))
            .unwrap_or((None, None));
        let linked_docs = media_backrefs
            .get(filename)
            .map(|s| s.iter().cloned().collect())
            .unwrap_or_default();

        let meta = MediaMetadataPayload {
            filename: filename.clone(),
            media_type: "image".into(),
            category: Some(category.into()),
            mime_type: mime.into(),
            byte_size: bytes.len() as i64,
            sha256_hex: sha,
            storage_rel_path: format!("diagrams/{filename}"),
            subject_slug: infer_subject_from_filename(filename),
            title: Some(parse_diagram_title(filename)),
            duration_seconds: None,
            width_px,
            height_px,
            linked_doc_slugs: linked_docs,
        };
        media_files.push(DiscoveredMediaFile {
            meta,
            kind: "diagrams".into(),
            disk_path: path.clone(),
        });
    }

    // Pass 4: Build podcast episode payloads joined with JSON transcripts & real MP3 durations
    let mut podcasts: Vec<PodcastPayload> = Vec::new();
    let mut transcript_turns_total = 0usize;

    let mut ep_stems: Vec<String> = podcast_md_meta.keys().cloned().collect();
    ep_stems.sort();
    for stem in ep_stems {
        let (episode_code, title, subject_slug, raw_covered) =
            podcast_md_meta.remove(&stem).expect("exists");
        let audio_filename = format!("{stem}.mp3");
        let duration_seconds = audio_durations.get(&audio_filename).copied().flatten();

        let (turn_count, word_count, transcript_json) =
            if let Some(json_path) = transcript_paths.get(&stem) {
                let raw = fs::read_to_string(json_path)
                    .with_context(|| format!("failed reading {}", json_path.display()))?;
                let turns: Vec<TranscriptTurn> = serde_json::from_str(&raw)
                    .with_context(|| format!("invalid transcript JSON {}", json_path.display()))?;
                let words: usize = turns
                    .iter()
                    .map(|t| t.text.split_whitespace().count())
                    .sum();
                let count = turns.len();
                transcript_turns_total += count;
                let json_val = Value::Array(
                    turns
                        .into_iter()
                        .map(|t| json!({ "speaker": t.speaker, "text": t.text }))
                        .collect(),
                );
                (count as i32, words as i32, json_val)
            } else {
                (0, 0, Value::Array(vec![]))
            };

        let covered_chapters = raw_covered
            .into_iter()
            .filter(|s| slug_set.contains(s))
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();

        podcasts.push(PodcastPayload {
            slug: stem,
            episode_code,
            subject_slug,
            title,
            audio_filename,
            turn_count,
            word_count,
            duration_seconds,
            covered_chapters,
            transcript_json,
        });
    }

    let media_metadata: Vec<MediaMetadataPayload> =
        media_files.iter().map(|m| m.meta.clone()).collect();

    let stats = VaultStats {
        markdown_files: md_paths.len(),
        chapters: chapters_count,
        mocs: mocs_count,
        bundles_excluded,
        probetests: probetests.len(),
        podcasts: podcasts.len(),
        transcript_turns: transcript_turns_total,
        total_audio_seconds,
        diagrams: media_disk_diagrams.len(),
        objectives: objectives.len(),
        flashcards: flashcards.len(),
        milestones: milestone_templates.len(),
        schedule_weeks: schedule_weeks.len(),
        wikilinks_resolved,
        wikilinks_unresolved,
        embeds_count: embeds_total,
        structured_sections: structured_sections_total,
        structured_exercises: structured_exercises_total,
        chapters_with_labs,
    };

    Ok(ParsedVault {
        payload: SyncContentPayload {
            sync_batch_id: Uuid::new_v4(),
            prune_missing: false,
            force_resync: false,
            subjects,
            documents,
            objectives,
            probetests,
            podcasts,
            flashcards,
            schedule_weeks,
            milestone_templates,
            media_metadata,
        },
        media_files,
        stats,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wikilink_extractor_unescapes_table_pipes_and_skips_embeds() {
        let md = r#"
| Week | Topic |
|---|---|
| W1 | [[01_Zellbiologie_und_Biomembranen\|Bio 01 Zelle]] and [[00_HOME_Passerelle_2027#meilensteine\|Home]] |
![[Grafik_Bio_Zelle.png]]
[[02_Chemie]]
"#;
        let links = extract_wikilinks(md);
        assert_eq!(
            links,
            vec![
                "01_Zellbiologie_und_Biomembranen",
                "00_HOME_Passerelle_2027",
                "02_Chemie"
            ]
        );
        let embeds = extract_embeds(md);
        assert_eq!(embeds, vec!["Grafik_Bio_Zelle.png"]);
    }

    #[test]
    fn frontmatter_parser_strips_inline_yaml_comments() {
        let raw = "---\ntitle: \"Lektüre\"\nsubject: \"Deutsch\" # Deutsch | Englisch\ntags: [a, b]\n---\n# Body\n";
        let (fm, body) = split_frontmatter(raw);
        let json = parse_frontmatter_json(fm);
        assert_eq!(json["subject"], "Deutsch");
        assert_eq!(body.trim(), "# Body");
    }

    #[test]
    fn flashcard_extractor_parses_active_recall_pairs() {
        let md = r#"
## Active Recall
#flashcards
**Was ist ATP?** :: Adenosintriphosphat, universelle Energiewährung.
**Formel $E$?** :: $E = mc^2$
## Nächster Abschnitt
Ignore :: this line
"#;
        let cards = extract_flashcards("01_Zelle", Some("biologie"), md);
        assert_eq!(cards.len(), 2);
        assert_eq!(cards[0].front_markdown, "**Was ist ATP?**");
        assert_eq!(
            cards[0].back_markdown,
            "Adenosintriphosphat, universelle Energiewährung."
        );
    }
}
