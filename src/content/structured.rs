use crate::content::parser::{extract_embeds, extract_wikilinks, slugify_heading};
use crate::content::{FlashcardPayload, ObjectivePayload};
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeSet, HashMap};
use std::sync::OnceLock;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StructuredLinkedPodcast {
    pub episode_slug: String,
    pub title: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StructuredFigure {
    pub filename: String,
    pub caption: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StructuredCallout {
    pub kind: String,
    pub title: String,
    pub body_md: String,
    pub collapsible: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StructuredSection {
    pub id: String,
    pub heading: String,
    pub level: usize,
    pub body_md: String,
    pub callouts: Vec<StructuredCallout>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StructuredExercise {
    pub id: String,
    pub title: String,
    pub prompt_md: String,
    pub solution_md: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StructuredObjective {
    pub id: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StructuredFlashcard {
    pub id: String,
    pub question: String,
    pub answer: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StructuredContent {
    pub gibb_context: Option<String>,
    pub linked_podcasts: Vec<StructuredLinkedPodcast>,
    pub featured_figures: Vec<StructuredFigure>,
    pub sections: Vec<StructuredSection>,
    pub exercises: Vec<StructuredExercise>,
    pub lernziele: Vec<StructuredObjective>,
    pub chapter_flashcards: Vec<StructuredFlashcard>,
    pub lab_ids: Vec<String>,
}

/// Map chapter subject + chapter number (and slug keywords) to the 12 interactive 3D/2D labs.
pub fn map_labs_for_document(
    slug: &str,
    subject_slug: Option<&str>,
    chapter_number: Option<i16>,
) -> Vec<String> {
    let mut labs = Vec::new();
    let lower_slug = slug.to_ascii_lowercase();

    match subject_slug {
        Some("mathematik") => match chapter_number {
            Some(2) | Some(3) | Some(4) => labs.push("calculus-plot".to_string()),
            Some(5) => labs.push("vec3d".to_string()),
            Some(7) => labs.push("stochastik-dist".to_string()),
            _ => {}
        },
        Some("physik") => match chapter_number {
            Some(4) | Some(5) => labs.push("lorentz-3d".to_string()),
            Some(6) | Some(7) => labs.push("wave-optics".to_string()),
            _ => {}
        },
        Some("chemie") => match chapter_number {
            Some(2) => labs.push("vsepr-3d".to_string()),
            Some(5) => labs.push("titration-lab".to_string()),
            _ => {}
        },
        Some("biologie") => match chapter_number {
            Some(1) => labs.push("cell-3d".to_string()),
            Some(3) | Some(4) => labs.push("dna-3d".to_string()),
            Some(6) | Some(9) => labs.push("bio-sim".to_string()),
            _ => {}
        },
        Some("geografie") => match chapter_number {
            Some(1) | Some(2) | Some(8) => labs.push("globe-3d".to_string()),
            _ => {
                if lower_slug.contains("china") || lower_slug.contains("usa") {
                    labs.push("globe-3d".to_string());
                }
            }
        },
        Some("geschichte") => {
            labs.push("epoch-timeline".to_string());
        }
        Some("deutsch")
            if lower_slug.contains("epoche")
                || lower_slug.contains("literaturgeschichte")
                || lower_slug.contains("literatur")
                || matches!(chapter_number, Some(1) | Some(2) | Some(3)) =>
        {
            labs.push("epoch-timeline".to_string());
        }
        _ => {}
    }

    labs
}

#[derive(Debug, Clone)]
struct RawBlockCallout {
    kind: String,
    title: String,
    collapsible: bool,
    body_lines: Vec<String>,
}

fn callout_header_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"^\[!([a-zA-Z]+)\]([+-])?\s*(.*)$").expect("valid callout header regex")
    })
}

fn is_obsidian_nav_line(line: &str) -> bool {
    let trimmed = line.trim();
    if !trimmed.contains("[[") {
        return false;
    }
    let has_nav_marker = trimmed.contains("⬅️")
        || trimmed.contains("➡️")
        || trimmed.contains("🏠")
        || trimmed.contains("00_HOME_Passerelle_2027")
        || trimmed.contains("00_MOC_");
    let pipe_count = trimmed.matches(" | ").count();
    has_nav_marker && (pipe_count >= 1 || trimmed.starts_with("⬅️") || trimmed.starts_with("[[00_"))
}

fn strip_obsidian_clutter(body: &str) -> String {
    let mut out = Vec::new();
    let mut in_clutter_fence = false;
    let mut in_any_fence = false;

    for line in body.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("```") {
            let lang = trimmed.trim_start_matches('`').trim().to_ascii_lowercase();
            if !in_any_fence {
                if lang == "dataview" || lang == "dataviewjs" {
                    in_clutter_fence = true;
                    in_any_fence = true;
                    continue;
                }
                in_any_fence = true;
            } else {
                in_any_fence = false;
                if in_clutter_fence {
                    in_clutter_fence = false;
                    continue;
                }
            }
        }
        if in_clutter_fence {
            continue;
        }
        if !in_any_fence && is_obsidian_nav_line(line) {
            continue;
        }
        if !in_any_fence && (trimmed == "#flashcards" || trimmed.starts_with("#flashcards ")) {
            continue;
        }
        out.push(line);
    }

    out.join("\n")
}

/// Parse a top-level blockquote callout starting at `lines[start]`.
/// Returns `(callout, next_index)`.
fn parse_callout_block(lines: &[&str], start: usize) -> Option<(RawBlockCallout, usize)> {
    let first = lines[start].trim_start();
    let after_gt = first.strip_prefix('>')?.trim_start();
    let cap = callout_header_re().captures(after_gt)?;

    let kind = cap[1].to_ascii_lowercase();
    let collapsible = cap.get(2).is_some();
    let title = cap[3].trim().to_string();

    let mut body_lines = Vec::new();
    let mut i = start + 1;
    while i < lines.len() {
        let l = lines[i].trim_start();
        if let Some(rest) = l.strip_prefix('>') {
            let stripped = rest.strip_prefix(' ').unwrap_or(rest);
            body_lines.push(stripped.to_string());
            i += 1;
        } else {
            break;
        }
    }

    Some((
        RawBlockCallout {
            kind,
            title,
            collapsible,
            body_lines,
        },
        i,
    ))
}

/// Split a `[!question]` callout body into `(prompt_md, nested_solution_md)` if it embeds
/// a nested `> [!success]- ...` callout inside it.
fn split_nested_solution(body_lines: &[String]) -> (String, String) {
    let mut prompt = Vec::new();
    let mut solution = Vec::new();
    let mut in_sol = false;

    for line in body_lines {
        let trimmed = line.trim_start();
        if !in_sol {
            if let Some(after_gt) = trimmed.strip_prefix('>') {
                let inner = after_gt.trim_start();
                if let Some(cap) = callout_header_re().captures(inner) {
                    if cap[1].eq_ignore_ascii_case("success") {
                        in_sol = true;
                        continue;
                    }
                }
            } else if let Some(cap) = callout_header_re().captures(trimmed) {
                if cap[1].eq_ignore_ascii_case("success") {
                    in_sol = true;
                    continue;
                }
            }
            prompt.push(line.as_str());
        } else if let Some(after_gt) = trimmed.strip_prefix('>') {
            solution.push(after_gt.strip_prefix(' ').unwrap_or(after_gt));
        } else {
            solution.push(line.as_str());
        }
    }

    (
        prompt.join("\n").trim().to_string(),
        solution.join("\n").trim().to_string(),
    )
}

fn is_skip_section_for_concept_flow(heading: &str) -> bool {
    let lower = heading.to_lowercase();
    lower.contains("lernziel")
        || lower.contains("active recall")
        || lower.contains("flashcard")
        || lower.contains("karteikarten")
        || lower.contains("vernetzung")
        || lower.contains("übungsaufgabe")
        || lower.contains("uebungsaufgabe")
}

/// Build the structured interactive Learning Studio payload for a document.
pub fn build_structured_content(
    slug: &str,
    subject_slug: Option<&str>,
    chapter_number: Option<i16>,
    body_markdown: &str,
    objectives: &[ObjectivePayload],
    flashcards: &[FlashcardPayload],
    podcast_titles: &HashMap<String, String>,
) -> StructuredContent {
    static HEADING_RE: OnceLock<Regex> = OnceLock::new();
    let heading_re =
        HEADING_RE.get_or_init(|| Regex::new(r"^(#{1,3})\s+(.+)$").expect("valid heading regex"));

    let cleaned = strip_obsidian_clutter(body_markdown);
    let lines: Vec<&str> = cleaned.lines().collect();

    let mut gibb_context: Option<String> = None;
    let mut linked_podcasts: Vec<StructuredLinkedPodcast> = Vec::new();
    let mut seen_podcasts: BTreeSet<String> = BTreeSet::new();
    let mut featured_figures: Vec<StructuredFigure> = Vec::new();
    let mut seen_figures: BTreeSet<String> = BTreeSet::new();
    let mut sections: Vec<StructuredSection> = Vec::new();
    let mut exercises: Vec<StructuredExercise> = Vec::new();

    let mut current_heading: Option<(usize, String)> = None;
    let mut current_body: Vec<String> = Vec::new();
    let mut current_callouts: Vec<StructuredCallout> = Vec::new();
    let mut in_fence = false;

    let flush_section = |heading_opt: &mut Option<(usize, String)>,
                         body_buf: &mut Vec<String>,
                         callout_buf: &mut Vec<StructuredCallout>,
                         out: &mut Vec<StructuredSection>| {
        if let Some((level, heading)) = heading_opt.take() {
            if !is_skip_section_for_concept_flow(&heading) {
                let body_md = body_buf.join("\n").trim().to_string();
                let callouts = std::mem::take(callout_buf);
                if !body_md.is_empty() || !callouts.is_empty() {
                    out.push(StructuredSection {
                        id: slugify_heading(&heading),
                        heading,
                        level,
                        body_md,
                        callouts,
                    });
                }
            }
        }
        body_buf.clear();
        callout_buf.clear();
    };

    let mut i = 0usize;
    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim();

        if trimmed.starts_with("```") {
            in_fence = !in_fence;
            current_body.push(line.to_string());
            i += 1;
            continue;
        }

        if !in_fence {
            // Check headings
            if let Some(cap) = heading_re.captures(trimmed) {
                let level = cap[1].len();
                let heading_text = cap[2].trim().to_string();
                if level == 1 {
                    // Skip document H1 title (rendered in studio header)
                    i += 1;
                    continue;
                }
                flush_section(
                    &mut current_heading,
                    &mut current_body,
                    &mut current_callouts,
                    &mut sections,
                );
                current_heading = Some((level, heading_text));
                i += 1;
                continue;
            }

            // Check horizontal rule divider
            if trimmed == "---" || trimmed == "***" {
                i += 1;
                continue;
            }

            // Check callout block
            if let Some((callout, next_idx)) = parse_callout_block(&lines, i) {
                let joined_body = callout.body_lines.join("\n");
                let title_lower = callout.title.to_lowercase();

                // 1. Podcast callout extraction
                if title_lower.contains("podcast") || joined_body.contains(".mp3]]") {
                    for embed in extract_embeds(&joined_body) {
                        if embed.ends_with(".mp3") {
                            let ep_slug = embed.trim_end_matches(".mp3").to_string();
                            if seen_podcasts.insert(ep_slug.clone()) {
                                let title = podcast_titles
                                    .get(&ep_slug)
                                    .cloned()
                                    .unwrap_or_else(|| ep_slug.replace('_', " "));
                                linked_podcasts.push(StructuredLinkedPodcast {
                                    episode_slug: ep_slug,
                                    title,
                                });
                            }
                        }
                    }
                    for link in extract_wikilinks(&joined_body) {
                        if link.starts_with("EP") && seen_podcasts.insert(link.clone()) {
                            let title = podcast_titles
                                .get(&link)
                                .cloned()
                                .unwrap_or_else(|| link.replace('_', " "));
                            linked_podcasts.push(StructuredLinkedPodcast {
                                episode_slug: link,
                                title,
                            });
                        }
                    }
                    i = next_idx;
                    continue;
                }

                // 2. Featured visual figure extraction
                if (title_lower.contains("visuelle übersicht")
                    || title_lower.contains("infografik")
                    || callout.kind == "abstract")
                    && (joined_body.contains(".png]]")
                        || joined_body.contains(".jpg]]")
                        || joined_body.contains(".jpeg]]")
                        || joined_body.contains(".webp]]"))
                {
                    let caption = callout
                        .title
                        .replace("🖼️", "")
                        .replace("Visuelle Übersicht:", "")
                        .trim()
                        .to_string();
                    for embed in extract_embeds(&joined_body) {
                        let lower = embed.to_ascii_lowercase();
                        if (lower.ends_with(".png")
                            || lower.ends_with(".jpg")
                            || lower.ends_with(".jpeg")
                            || lower.ends_with(".webp"))
                            && seen_figures.insert(embed.clone())
                        {
                            featured_figures.push(StructuredFigure {
                                filename: embed,
                                caption: caption.clone(),
                            });
                        }
                    }
                    i = next_idx;
                    continue;
                }

                // 3. GIBB TALS Context extraction
                if title_lower.contains("gibb") && title_lower.contains("tals") {
                    gibb_context = Some(joined_body.trim().to_string());
                    i = next_idx;
                    continue;
                }

                // 4. Practice Exercise pairing: `[!question]` with nested OR adjacent `[!success]-`
                if callout.kind == "question" {
                    let (prompt_md, mut solution_md) = split_nested_solution(&callout.body_lines);
                    let mut consume_to = next_idx;

                    if solution_md.is_empty() {
                        // Look ahead past blank lines for an adjacent `[!success]` callout
                        let mut probe = next_idx;
                        while probe < lines.len() && lines[probe].trim().is_empty() {
                            probe += 1;
                        }
                        if probe < lines.len() {
                            if let Some((next_callout, after_sol)) =
                                parse_callout_block(&lines, probe)
                            {
                                if next_callout.kind == "success" {
                                    solution_md =
                                        next_callout.body_lines.join("\n").trim().to_string();
                                    consume_to = after_sol;
                                }
                            }
                        }
                    }

                    let ex_num = exercises.len() + 1;
                    let ex_title = if callout.title.is_empty() {
                        format!("Aufgabe {ex_num}")
                    } else {
                        callout.title
                    };
                    exercises.push(StructuredExercise {
                        id: format!("{slug}-ex-{ex_num}"),
                        title: ex_title,
                        prompt_md,
                        solution_md,
                    });
                    i = consume_to;
                    continue;
                }

                // 5. Regular callout attached to the current concept section
                current_callouts.push(StructuredCallout {
                    kind: callout.kind,
                    title: callout.title,
                    body_md: joined_body.trim().to_string(),
                    collapsible: callout.collapsible,
                });
                i = next_idx;
                continue;
            }
        }

        current_body.push(line.to_string());
        i += 1;
    }

    flush_section(
        &mut current_heading,
        &mut current_body,
        &mut current_callouts,
        &mut sections,
    );

    // Also capture standalone image embeds outside callouts if not yet featured
    for embed in extract_embeds(&cleaned) {
        let lower = embed.to_ascii_lowercase();
        if (lower.ends_with(".png")
            || lower.ends_with(".jpg")
            || lower.ends_with(".jpeg")
            || lower.ends_with(".webp"))
            && seen_figures.insert(embed.clone())
        {
            let caption = embed
                .rsplit_once('.')
                .map(|(s, _)| s)
                .unwrap_or(&embed)
                .replace("Grafik_", "")
                .replace("Foto_", "")
                .replace('_', " ");
            featured_figures.push(StructuredFigure {
                filename: embed,
                caption,
            });
        }
    }

    let lernziele = objectives
        .iter()
        .map(|o| StructuredObjective {
            id: o.stable_key.clone(),
            text: o.text.clone(),
        })
        .collect();

    let chapter_flashcards = flashcards
        .iter()
        .map(|f| StructuredFlashcard {
            id: f.stable_key.clone(),
            question: f.front_markdown.clone(),
            answer: f.back_markdown.clone(),
        })
        .collect();

    let lab_ids = map_labs_for_document(slug, subject_slug, chapter_number);

    StructuredContent {
        gibb_context,
        linked_podcasts,
        featured_figures,
        sections,
        exercises,
        lernziele,
        chapter_flashcards,
        lab_ids,
    }
}

pub fn structured_to_json(s: &StructuredContent) -> Value {
    serde_json::to_value(s).unwrap_or_else(|_| serde_json::json!({}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_all_12_labs_to_expected_chapters() {
        assert_eq!(
            map_labs_for_document("05_Vektorgeometrie_im_Raum", Some("mathematik"), Some(5)),
            vec!["vec3d"]
        );
        assert_eq!(
            map_labs_for_document("03_Differentialrechnung", Some("mathematik"), Some(3)),
            vec!["calculus-plot"]
        );
        assert_eq!(
            map_labs_for_document("07_Stochastik", Some("mathematik"), Some(7)),
            vec!["stochastik-dist"]
        );
        assert_eq!(
            map_labs_for_document("05_Magnetismus", Some("physik"), Some(5)),
            vec!["lorentz-3d"]
        );
        assert_eq!(
            map_labs_for_document("07_Optik", Some("physik"), Some(7)),
            vec!["wave-optics"]
        );
        assert_eq!(
            map_labs_for_document("02_Bindungen", Some("chemie"), Some(2)),
            vec!["vsepr-3d"]
        );
        assert_eq!(
            map_labs_for_document("05_Saeure_Base", Some("chemie"), Some(5)),
            vec!["titration-lab"]
        );
        assert_eq!(
            map_labs_for_document("01_Zellbiologie", Some("biologie"), Some(1)),
            vec!["cell-3d"]
        );
        assert_eq!(
            map_labs_for_document("03_Molekulargenetik", Some("biologie"), Some(3)),
            vec!["dna-3d"]
        );
        assert_eq!(
            map_labs_for_document("06_Nervensystem", Some("biologie"), Some(6)),
            vec!["bio-sim"]
        );
        assert_eq!(
            map_labs_for_document("08_China_2027", Some("geografie"), Some(8)),
            vec!["globe-3d"]
        );
        assert_eq!(
            map_labs_for_document("01_Aufklaerung", Some("geschichte"), Some(1)),
            vec!["epoch-timeline"]
        );
    }

    #[test]
    fn extracts_structured_payload_and_strips_obsidian_clutter() {
        let md = r#"
⬅️ [[04_Integralrechnung|04 Integral]] | 🏠 [[00_HOME_Passerelle_2027|Dashboard]]

# 05 Vektorgeometrie

> [!tip] 🎧 Passenden Audio-Podcast anhören: [[EP09_Mathematik_Vektorgeometrie_und_Stochastik|EP09]]
> ![[EP09_Mathematik_Vektorgeometrie_und_Stochastik.mp3]]

> [!abstract] 🖼️ Visuelle Übersicht: Ebene & HNF
> ![[Grafik_Mathe_Vektorgeometrie_3D.png]]

> [!tip] GIBB Technische BM (TALS) Kontext
> 2D-Vektoren bekannt, 3D-Raum ist neu.

```dataviewjs
dv.table(["a"], []);
```

## 1. Kreuzprodukt
Text über $\vec{a} \times \vec{b}$.

## Übungsaufgaben

> [!question] Aufgabe 1 (Fläche)
> Berechne $|\vec{a} \times \vec{b}|$.

> [!success]- Lösung anzeigen
> Die Fläche beträgt 5.
"#;
        let structured = build_structured_content(
            "05_Vektorgeometrie_im_Raum",
            Some("mathematik"),
            Some(5),
            md,
            &[],
            &[],
            &HashMap::new(),
        );
        assert_eq!(
            structured.gibb_context.as_deref(),
            Some("2D-Vektoren bekannt, 3D-Raum ist neu.")
        );
        assert_eq!(structured.linked_podcasts.len(), 1);
        assert_eq!(
            structured.linked_podcasts[0].episode_slug,
            "EP09_Mathematik_Vektorgeometrie_und_Stochastik"
        );
        assert_eq!(structured.featured_figures.len(), 1);
        assert_eq!(
            structured.featured_figures[0].filename,
            "Grafik_Mathe_Vektorgeometrie_3D.png"
        );
        assert_eq!(structured.sections.len(), 1);
        assert!(!structured.sections[0].body_md.contains("dataviewjs"));
        assert_eq!(structured.exercises.len(), 1);
        assert_eq!(
            structured.exercises[0].prompt_md,
            "Berechne $|\\vec{a} \\times \\vec{b}|$."
        );
        assert_eq!(structured.exercises[0].solution_md, "Die Fläche beträgt 5.");
        assert_eq!(structured.lab_ids, vec!["vec3d"]);
    }
}
