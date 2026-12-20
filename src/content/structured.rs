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
    pub episode_code: String,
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

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ConceptItem {
    pub number: usize,
    pub term: String,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TimelineEvent {
    pub year: String,
    pub title: String,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum StructuredBlock {
    Prose {
        markdown: String,
    },
    ConceptGrid {
        #[serde(skip_serializing_if = "Option::is_none")]
        title: Option<String>,
        items: Vec<ConceptItem>,
    },
    ComparisonTable {
        headers: Vec<String>,
        rows: Vec<Vec<String>>,
    },
    Timeline {
        events: Vec<TimelineEvent>,
    },
    FormulaPlaque {
        #[serde(skip_serializing_if = "Option::is_none")]
        label: Option<String>,
        latex: String,
    },
    ExamTrap {
        title: String,
        body_md: String,
    },
    Quote {
        text: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        attribution: Option<String>,
    },
    FigurePlate {
        filename: String,
        caption: String,
    },
    WorkedExample {
        title: String,
        steps: Vec<String>,
        body_md: String,
    },
    Mermaid {
        code: String,
    },
    Callout {
        kind: String,
        title: String,
        body_md: String,
        collapsible: bool,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StructuredSection {
    pub id: String,
    pub heading: String,
    pub level: usize,
    pub body_md: String,
    pub blocks: Vec<StructuredBlock>,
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
    pub display_title: String,
    pub chapter_number: Option<i16>,
    pub discipline: String,
    pub gibb_context: Option<String>,
    pub linked_podcasts: Vec<StructuredLinkedPodcast>,
    pub featured_figures: Vec<StructuredFigure>,
    pub sections: Vec<StructuredSection>,
    pub exercises: Vec<StructuredExercise>,
    pub lernziele: Vec<StructuredObjective>,
    pub chapter_flashcards: Vec<StructuredFlashcard>,
    pub lab_ids: Vec<String>,
}

/// Map subject slug to one of the 4 editorial disciplines.
pub fn discipline_for_subject(subject_slug: Option<&str>) -> &'static str {
    match subject_slug {
        Some("mathematik") | Some("physik") => "exact",
        Some("biologie") | Some("chemie") => "natural",
        Some("geschichte") | Some("geografie") => "humanities",
        Some("deutsch") | Some("englisch") => "languages",
        _ => "exact",
    }
}

/// Strip leading chapter numbers (`03 `, `03_`), MOC prefixes (`00_MOC_`), and podcast prefixes.
pub fn clean_document_title(slug: &str, raw_title: &str, doc_type: &str) -> String {
    if doc_type == "moc" || slug.starts_with("00_MOC_") {
        let lower = format!("{} {}", slug, raw_title).to_lowercase();
        if lower.contains("podcast") {
            return "Podcast-Bibliothek".into();
        }
        if lower.contains("probetest") {
            return "Probetest-Übersicht".into();
        }
        if lower.contains("grafik") || lower.contains("skizz") {
            return "Grafiken-Atlas".into();
        }
        for (needle, label) in [
            ("mathematik", "Fachübersicht Mathematik"),
            ("physik", "Fachübersicht Physik"),
            ("chemie", "Fachübersicht Chemie"),
            ("biologie", "Fachübersicht Biologie"),
            ("geschichte", "Fachübersicht Geschichte"),
            ("geografie", "Fachübersicht Geografie"),
            ("geographie", "Fachübersicht Geografie"),
            ("deutsch", "Fachübersicht Deutsch"),
            ("englisch", "Fachübersicht Englisch"),
        ] {
            if lower.contains(needle) {
                return label.into();
            }
        }
        return "Fachübersicht".into();
    }

    if doc_type == "podcast" || slug.starts_with("EP") {
        return clean_podcast_title(raw_title);
    }

    static LEADING_NUM_RE: OnceLock<Regex> = OnceLock::new();
    let re = LEADING_NUM_RE.get_or_init(|| Regex::new(r"^\d{1,2}[\s_–-]+").unwrap());
    let stripped = re.replace(raw_title.trim(), "");
    stripped.trim().replace('_', " ")
}

pub fn clean_podcast_title(raw_title: &str) -> String {
    static POD_PREFIX_RE: OnceLock<Regex> = OnceLock::new();
    let re = POD_PREFIX_RE.get_or_init(|| Regex::new(r"^(?:Podcast\s+)?EP\d{2}[\s:–_-]*").unwrap());
    let stripped = re.replace(raw_title.trim(), "");
    let cleaned = stripped.trim().replace('_', " ");
    if cleaned.is_empty() {
        raw_title.trim().replace('_', " ")
    } else {
        cleaned
    }
}

pub fn extract_episode_code(slug: &str) -> String {
    static EP_RE: OnceLock<Regex> = OnceLock::new();
    let re = EP_RE.get_or_init(|| Regex::new(r"^(EP\d{2})").unwrap());
    re.captures(slug)
        .map(|c| c[1].to_string())
        .unwrap_or_default()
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

/// Mirror of the frontend `findTableMathClose`: locate the closing delimiter of
/// inline (`$...$`) or display (`$$...$$`) math so pipes inside LaTeX
/// (`$\ln|x|$`, `$P(A|B)$`) do not split a table cell.
fn find_table_math_close(chars: &[char], start: usize, display: bool) -> Option<usize> {
    let mut i = start;
    while i < chars.len() {
        if chars[i] == '\\' {
            i += 2;
            continue;
        }
        if display {
            if chars[i] == '$' && chars.get(i + 1) == Some(&'$') {
                return Some(i);
            }
        } else if chars[i] == '$' {
            if chars.get(i + 1) == Some(&'$') {
                return None;
            }
            if i > start && matches!(chars.get(i - 1), Some(' ') | Some('\t')) {
                return None;
            }
            return Some(i);
        }
        i += 1;
    }
    None
}

fn split_table_row(row: &str) -> Vec<String> {
    let trimmed = row.trim().trim_start_matches('|').trim_end_matches('|');
    let chars: Vec<char> = trimmed.chars().collect();
    let mut cells = Vec::new();
    let mut cur = String::new();
    let mut i = 0;
    while i < chars.len() {
        let ch = chars[i];
        if ch == '\\' && chars.get(i + 1) == Some(&'|') {
            // ONLY unescape `\|` -> `|`; preserve ALL other LaTeX backslashes
            // (`\text{CO}_2`, `\frac`, `\mu`, ...).
            cur.push('|');
            i += 2;
            continue;
        }
        if ch == '$' {
            if chars.get(i + 1) == Some(&'$') {
                if let Some(close) = find_table_math_close(&chars, i + 2, true) {
                    cur.extend(&chars[i..=close + 1]);
                    i = close + 2;
                    continue;
                }
                cur.push('$');
                cur.push('$');
                i += 2;
                continue;
            }
            if i + 1 < chars.len() && !chars[i + 1].is_whitespace() {
                if let Some(close) = find_table_math_close(&chars, i + 1, false) {
                    cur.extend(&chars[i..=close]);
                    i = close + 1;
                    continue;
                }
            }
            cur.push('$');
            i += 1;
            continue;
        }
        if ch == '|' {
            cells.push(cur.trim().to_string());
            cur.clear();
        } else {
            cur.push(ch);
        }
        i += 1;
    }
    cells.push(cur.trim().to_string());
    cells
}

fn is_table_separator(cells: &[String]) -> bool {
    !cells.is_empty()
        && cells.iter().all(|c| {
            let t = c.trim();
            !t.is_empty()
                && t.chars()
                    .all(|ch| ch == '-' || ch == ':' || ch.is_whitespace())
        })
}

fn parse_timeline_item(line: &str) -> Option<TimelineEvent> {
    static TL_RE: OnceLock<Regex> = OnceLock::new();
    let re = TL_RE.get_or_init(|| {
        Regex::new(r"^[-*]\s+\*\*([^*]*\b\d{4}(?:\s*[–-]\s*\d{2,4})?[^*]*)\*\*\s*[:–-]?\s*(.+)$")
            .unwrap()
    });
    let cap = re.captures(line.trim())?;
    let head = cap[1].trim().trim_end_matches(':').to_string();
    let desc = cap[2].trim().to_string();

    static YEAR_RE: OnceLock<Regex> = OnceLock::new();
    let yr_re = YEAR_RE.get_or_init(|| Regex::new(r"(\d{4}(?:\s*[–-]\s*\d{2,4})?)").unwrap());
    let year = yr_re
        .captures(&head)
        .map(|c| c[1].replace(" - ", "–"))
        .unwrap_or_else(|| head.clone());
    let title = head
        .replace(&year, "")
        .replace(['(', ')'], "")
        .trim()
        .trim_matches([':', '–', '-', ' '])
        .to_string();

    Some(TimelineEvent {
        year,
        title: if title.is_empty() { head } else { title },
        description: desc,
    })
}

fn parse_concept_item(line: &str) -> Option<(String, String)> {
    static TERM_RE: OnceLock<Regex> = OnceLock::new();
    let re = TERM_RE
        .get_or_init(|| Regex::new(r"^[-*]\s+\*\*([^*]{2,90}?):?\*\*\s*:?\s+(.+)$").unwrap());
    let cap = re.captures(line.trim())?;
    let term = cap[1].trim().trim_end_matches(':').to_string();
    let desc = cap[2].trim().to_string();
    if term.is_empty() || desc.is_empty() {
        return None;
    }
    Some((term, desc))
}

fn parse_quote_block(lines: &[&str], start: usize) -> Option<(StructuredBlock, usize)> {
    let first = lines[start].trim_start();
    if !first.starts_with('>') {
        return None;
    }
    let after_gt = first.strip_prefix('>')?.trim_start();
    if callout_header_re().is_match(after_gt) {
        return None;
    }
    let mut quoted = Vec::new();
    let mut i = start;
    while i < lines.len() {
        let l = lines[i].trim_start();
        if let Some(rest) = l.strip_prefix('>') {
            let clean = rest.strip_prefix(' ').unwrap_or(rest).trim();
            if !clean.is_empty() {
                quoted.push(clean);
            }
            i += 1;
        } else {
            break;
        }
    }
    if quoted.is_empty() {
        return None;
    }
    let joined = quoted.join(" ");
    // Split optional attribution (`— Kant`, `-- Goethe`)
    let (text, attribution) = if let Some((t, a)) = joined.rsplit_once(" — ") {
        (t.trim().to_string(), Some(a.trim().to_string()))
    } else if let Some((t, a)) = joined.rsplit_once(" – ") {
        if a.split_whitespace().count() <= 6 {
            (t.trim().to_string(), Some(a.trim().to_string()))
        } else {
            (joined, None)
        }
    } else {
        (joined, None)
    };
    Some((StructuredBlock::Quote { text, attribution }, i))
}

fn parse_worked_example_steps(body_md: &str) -> Vec<String> {
    static STEP_RE: OnceLock<Regex> = OnceLock::new();
    let re = STEP_RE.get_or_init(|| Regex::new(r"^(?:\d+[.)]|[-*])\s+(.+)$").unwrap());
    let mut steps = Vec::new();
    for line in body_md.lines() {
        if let Some(cap) = re.captures(line.trim()) {
            let s = cap[1].trim();
            if !s.is_empty() {
                steps.push(s.to_string());
            }
        }
    }
    if steps.len() >= 2 {
        steps
    } else {
        Vec::new()
    }
}

/// Convert a markdown segment into rich typed visual blocks.
pub fn parse_markdown_to_blocks(md: &str) -> Vec<StructuredBlock> {
    let lines: Vec<&str> = md.lines().collect();
    let mut blocks = Vec::new();
    let mut prose_buf: Vec<&str> = Vec::new();
    let mut i = 0usize;

    let flush_prose = |buf: &mut Vec<&str>, out: &mut Vec<StructuredBlock>| {
        let joined = buf.join("\n").trim().to_string();
        buf.clear();
        if !joined.is_empty() {
            out.push(StructuredBlock::Prose { markdown: joined });
        }
    };

    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim();

        // 1. Mermaid fenced block
        if trimmed.starts_with("```mermaid") {
            flush_prose(&mut prose_buf, &mut blocks);
            let mut code_lines = Vec::new();
            i += 1;
            while i < lines.len() && !lines[i].trim().starts_with("```") {
                code_lines.push(lines[i]);
                i += 1;
            }
            if i < lines.len() {
                i += 1;
            }
            let code = code_lines.join("\n").trim().to_string();
            if !code.is_empty() {
                blocks.push(StructuredBlock::Mermaid { code });
            }
            continue;
        }

        // 2. Display LaTeX formula plaque (`$$...$$`)
        if trimmed.starts_with("$$") {
            flush_prose(&mut prose_buf, &mut blocks);
            let rest = trimmed.trim_start_matches("$$");
            if let Some(end_pos) = rest.find("$$") {
                let latex = rest[..end_pos].trim().to_string();
                if !latex.is_empty() {
                    blocks.push(StructuredBlock::FormulaPlaque { label: None, latex });
                }
                i += 1;
                continue;
            }
            let mut tex_lines = Vec::new();
            if !rest.trim().is_empty() {
                tex_lines.push(rest.trim());
            }
            i += 1;
            while i < lines.len() {
                let lt = lines[i].trim();
                if let Some(before) = lt.strip_suffix("$$") {
                    if !before.trim().is_empty() {
                        tex_lines.push(before.trim());
                    }
                    i += 1;
                    break;
                }
                tex_lines.push(lines[i]);
                i += 1;
            }
            let latex = tex_lines.join("\n").trim().to_string();
            if !latex.is_empty() {
                blocks.push(StructuredBlock::FormulaPlaque { label: None, latex });
            }
            continue;
        }

        // 3. Standalone embedded figure plate (`![[Grafik_...png]]`)
        if trimmed.starts_with("![[") && trimmed.ends_with("]]") {
            let embeds = extract_embeds(trimmed);
            if let Some(filename) = embeds.into_iter().next() {
                let lower = filename.to_ascii_lowercase();
                if lower.ends_with(".png")
                    || lower.ends_with(".jpg")
                    || lower.ends_with(".jpeg")
                    || lower.ends_with(".webp")
                {
                    flush_prose(&mut prose_buf, &mut blocks);
                    let caption = filename
                        .rsplit_once('.')
                        .map(|(s, _)| s)
                        .unwrap_or(&filename)
                        .replace("Grafik_", "")
                        .replace("Foto_", "")
                        .replace('_', " ");
                    blocks.push(StructuredBlock::FigurePlate { filename, caption });
                    i += 1;
                    continue;
                }
            }
        }

        // 4. Markdown comparison table
        if trimmed.starts_with('|')
            && trimmed.ends_with('|')
            && i + 1 < lines.len()
            && is_table_separator(&split_table_row(lines[i + 1]))
        {
            flush_prose(&mut prose_buf, &mut blocks);
            let headers = split_table_row(trimmed);
            i += 2; // skip header + separator
            let mut rows = Vec::new();
            while i < lines.len() && lines[i].trim().starts_with('|') {
                rows.push(split_table_row(lines[i]));
                i += 1;
            }
            blocks.push(StructuredBlock::ComparisonTable { headers, rows });
            continue;
        }

        // 5. Literary / primary-source pull quote (non-callout blockquote)
        if let Some((quote_block, next_idx)) = parse_quote_block(&lines, i) {
            flush_prose(&mut prose_buf, &mut blocks);
            blocks.push(quote_block);
            i = next_idx;
            continue;
        }

        // 6. Chronological timeline band (2+ consecutive dated bullet items)
        if parse_timeline_item(line).is_some() {
            let mut events = Vec::new();
            let mut j = i;
            while j < lines.len() {
                if let Some(ev) = parse_timeline_item(lines[j]) {
                    events.push(ev);
                    j += 1;
                } else {
                    break;
                }
            }
            if events.len() >= 2 {
                flush_prose(&mut prose_buf, &mut blocks);
                blocks.push(StructuredBlock::Timeline { events });
                i = j;
                continue;
            }
        }

        // 7. Key concept grid (3+ consecutive `**Term:** desc` bullets)
        if parse_concept_item(line).is_some() {
            let mut items = Vec::new();
            let mut j = i;
            while j < lines.len() {
                if let Some((term, desc)) = parse_concept_item(lines[j]) {
                    items.push(ConceptItem {
                        number: items.len() + 1,
                        term,
                        description: desc,
                    });
                    j += 1;
                } else {
                    break;
                }
            }
            if items.len() >= 3 {
                flush_prose(&mut prose_buf, &mut blocks);
                blocks.push(StructuredBlock::ConceptGrid { title: None, items });
                i = j;
                continue;
            }
        }

        prose_buf.push(line);
        i += 1;
    }

    flush_prose(&mut prose_buf, &mut blocks);
    blocks
}

fn callout_to_block(c: &StructuredCallout) -> StructuredBlock {
    match c.kind.as_str() {
        "warning" | "danger" => StructuredBlock::ExamTrap {
            title: if c.title.is_empty() {
                "Prüfungsfalle".into()
            } else {
                c.title.clone()
            },
            body_md: c.body_md.clone(),
        },
        "example" => StructuredBlock::WorkedExample {
            title: if c.title.is_empty() {
                "Musterbeispiel".into()
            } else {
                c.title.clone()
            },
            steps: parse_worked_example_steps(&c.body_md),
            body_md: c.body_md.clone(),
        },
        _ => StructuredBlock::Callout {
            kind: c.kind.clone(),
            title: c.title.clone(),
            body_md: c.body_md.clone(),
            collapsible: c.collapsible,
        },
    }
}

/// Build the rich structured interactive Learning Studio payload for a document.
#[allow(clippy::too_many_arguments)]
pub fn build_structured_content(
    slug: &str,
    subject_slug: Option<&str>,
    chapter_number: Option<i16>,
    body_markdown: &str,
    objectives: &[ObjectivePayload],
    flashcards: &[FlashcardPayload],
    podcast_titles: &HashMap<String, String>,
) -> StructuredContent {
    build_structured_content_with_title(
        slug,
        &slug.replace('_', " "),
        subject_slug,
        chapter_number,
        body_markdown,
        objectives,
        flashcards,
        podcast_titles,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn build_structured_content_with_title(
    slug: &str,
    raw_title: &str,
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
                let mut blocks = parse_markdown_to_blocks(&body_md);
                for c in &callouts {
                    blocks.push(callout_to_block(c));
                }
                // Drop empty sections (e.g. orphan "Einführung" headings!)
                if !blocks.is_empty() {
                    out.push(StructuredSection {
                        id: slugify_heading(&heading),
                        heading,
                        level,
                        body_md,
                        blocks,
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
            if let Some(cap) = heading_re.captures(trimmed) {
                let level = cap[1].len();
                let heading_text = cap[2].trim().to_string();
                if level == 1 {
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

            if trimmed == "---" || trimmed == "***" {
                i += 1;
                continue;
            }

            if let Some((callout, next_idx)) = parse_callout_block(&lines, i) {
                let joined_body = callout.body_lines.join("\n");
                let title_lower = callout.title.to_lowercase();

                if title_lower.contains("podcast") || joined_body.contains(".mp3]]") {
                    for embed in extract_embeds(&joined_body) {
                        if embed.ends_with(".mp3") {
                            let ep_slug = embed.trim_end_matches(".mp3").to_string();
                            if seen_podcasts.insert(ep_slug.clone()) {
                                let raw_t = podcast_titles
                                    .get(&ep_slug)
                                    .map(String::as_str)
                                    .unwrap_or(&ep_slug);
                                linked_podcasts.push(StructuredLinkedPodcast {
                                    episode_code: extract_episode_code(&ep_slug),
                                    title: clean_podcast_title(raw_t),
                                    episode_slug: ep_slug,
                                });
                            }
                        }
                    }
                    for link in extract_wikilinks(&joined_body) {
                        if link.starts_with("EP") && seen_podcasts.insert(link.clone()) {
                            let raw_t = podcast_titles
                                .get(&link)
                                .map(String::as_str)
                                .unwrap_or(&link);
                            linked_podcasts.push(StructuredLinkedPodcast {
                                episode_code: extract_episode_code(&link),
                                title: clean_podcast_title(raw_t),
                                episode_slug: link,
                            });
                        }
                    }
                    i = next_idx;
                    continue;
                }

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

                if title_lower.contains("gibb") && title_lower.contains("tals") {
                    gibb_context = Some(joined_body.trim().to_string());
                    i = next_idx;
                    continue;
                }

                if callout.kind == "question" {
                    let (prompt_md, mut solution_md) = split_nested_solution(&callout.body_lines);
                    let mut consume_to = next_idx;

                    if solution_md.is_empty() {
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
    let display_title = clean_document_title(slug, raw_title, "chapter");
    let discipline = discipline_for_subject(subject_slug).to_string();

    StructuredContent {
        display_title,
        chapter_number,
        discipline,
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
    fn maps_all_12_labs_and_4_disciplines() {
        assert_eq!(discipline_for_subject(Some("mathematik")), "exact");
        assert_eq!(discipline_for_subject(Some("physik")), "exact");
        assert_eq!(discipline_for_subject(Some("biologie")), "natural");
        assert_eq!(discipline_for_subject(Some("chemie")), "natural");
        assert_eq!(discipline_for_subject(Some("geschichte")), "humanities");
        assert_eq!(discipline_for_subject(Some("geografie")), "humanities");
        assert_eq!(discipline_for_subject(Some("deutsch")), "languages");
        assert_eq!(discipline_for_subject(Some("englisch")), "languages");

        assert_eq!(
            map_labs_for_document("05_Vektorgeometrie_im_Raum", Some("mathematik"), Some(5)),
            vec!["vec3d"]
        );
        assert_eq!(
            map_labs_for_document("01_Zellbiologie", Some("biologie"), Some(1)),
            vec!["cell-3d"]
        );
        assert_eq!(
            map_labs_for_document("08_China_2027", Some("geografie"), Some(8)),
            vec!["globe-3d"]
        );
    }

    #[test]
    fn cleans_titles_podcasts_and_mocs() {
        assert_eq!(
            clean_document_title(
                "03_Differentialrechnung",
                "03 Differentialrechnung und Kurvendiskussion",
                "chapter"
            ),
            "Differentialrechnung und Kurvendiskussion"
        );
        assert_eq!(
            clean_document_title("00_MOC_Mathematik", "00 MOC Mathematik", "moc"),
            "Fachübersicht Mathematik"
        );
        assert_eq!(
            clean_document_title(
                "00_MOC_Geschichte",
                "Map of Content (MOC) Geschichte – Passerelle 2027",
                "moc"
            ),
            "Fachübersicht Geschichte"
        );
        let row = split_table_row(
            r#"| Gas | $\text{CO}_2$, $\text{O}_2$ | [[01_Zelle\|Zelle]] | $\frac{a}{b}$ |"#,
        );
        assert_eq!(row[1], r#"$\text{CO}_2$, $\text{O}_2$"#);
        assert_eq!(row[2], "[[01_Zelle|Zelle]]");
        assert_eq!(row[3], r#"$\frac{a}{b}$"#);
        // Regression: pipes inside inline/display math must stay in the same cell.
        let math_row = split_table_row(r#"| Stammfunktion | $\ln|x|$ | $P(A|B)$ | $5 | $10 |"#);
        assert_eq!(math_row.len(), 5);
        assert_eq!(math_row[1], r#"$\ln|x|$"#);
        assert_eq!(math_row[2], r#"$P(A|B)$"#);
        assert_eq!(math_row[3], "$5");
        assert_eq!(math_row[4], "$10");
        assert_eq!(
            clean_podcast_title("Podcast EP08: Analysis, Differential & Integral"),
            "Analysis, Differential & Integral"
        );
        assert_eq!(extract_episode_code("EP08_Mathematik_Analysis"), "EP08");
    }

    #[test]
    fn extracts_rich_visual_blocks_and_drops_empty_sections() {
        let md = r#"
## Einführung

## 1. Zentrale Begriffe & Formel

- **Osmose:** Diffusion von Wasser durch eine semipermeable Membran.
- **Plasmolyse:** Schrumpfen des Protoplasten in hypertonischer Lösung.
- **Turgor:** Innendruck der Pflanzenzelle gegen die Zellwand.

$$
\vec{F}_L = q(\vec{v} \times \vec{B})
$$

| Merkmal | Tierzelle | Pflanzenzelle |
|---|---|---|
| Zellwand | Nein | Ja |
| Chloroplasten | Nein | Ja |

> «Sapere aude! Habe Mut, dich deines eigenen Verstandes zu bedienen.» — Immanuel Kant

- **1798–1803:** Helvetische Republik unter französischem Einfluss.
- **1848:** Gründung des modernen Schweizer Bundesstaates.

```mermaid
flowchart LR
  A --> B
```

> [!warning] Prüfungsfalle
> Vorzeichen bei $\Delta x$ prüfen!

> [!example] Musterrechnung
> 1. Ableitung bilden.
> 2. Nullstellen bestimmen.
"#;
        let structured = build_structured_content_with_title(
            "01_Zellbiologie_und_Biomembranen",
            "01 Zellbiologie und Biomembranen",
            Some("biologie"),
            Some(1),
            md,
            &[],
            &[],
            &HashMap::new(),
        );

        assert_eq!(structured.display_title, "Zellbiologie und Biomembranen");
        assert_eq!(structured.discipline, "natural");
        // Empty "Einführung" section MUST be dropped!
        assert_eq!(structured.sections.len(), 1);
        let blocks = &structured.sections[0].blocks;
        assert!(blocks
            .iter()
            .any(|b| matches!(b, StructuredBlock::ConceptGrid { items, .. } if items.len() == 3)));
        assert!(blocks
            .iter()
            .any(|b| matches!(b, StructuredBlock::FormulaPlaque { .. })));
        assert!(blocks.iter().any(
            |b| matches!(b, StructuredBlock::ComparisonTable { rows, .. } if rows.len() == 2)
        ));
        assert!(blocks.iter().any(|b| matches!(b, StructuredBlock::Quote { attribution: Some(a), .. } if a == "Immanuel Kant")));
        assert!(blocks
            .iter()
            .any(|b| matches!(b, StructuredBlock::Timeline { events } if events.len() == 2)));
        assert!(blocks
            .iter()
            .any(|b| matches!(b, StructuredBlock::Mermaid { .. })));
        assert!(blocks
            .iter()
            .any(|b| matches!(b, StructuredBlock::ExamTrap { .. })));
        assert!(blocks.iter().any(
            |b| matches!(b, StructuredBlock::WorkedExample { steps, .. } if steps.len() == 2)
        ));
    }
}
