use crate::error::{AppError, AppResult};
use chrono::NaiveDate;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

pub const MAX_SKETCH_BYTES: usize = 2 * 1024 * 1024; // 2 MiB max strokes payload
pub const MAX_SKETCH_STROKES: usize = 5000;
pub const MAX_SKETCHES_PER_USER: i64 = 50;

/// Per-user per-event daily grant cap preventing XP/streak farming.
pub fn daily_cap_for_event(event_type: &str) -> i64 {
    match event_type {
        "lernziel" => 20,
        "exercise" => 40,
        "flashcard" => 100,
        "lab" => 6,
        "podcast" => 6,
        "chapter_mastered" => 10,
        "probetest" => 5,
        "sketch" => 15,
        "daily_plan_complete" => 1,
        "focus_block" => 12,
        _ => 0,
    }
}

pub fn validate_sketch_scope_and_key(scope: &str, item_key: &str) -> AppResult<()> {
    if !matches!(scope, "chapter" | "probetest" | "scratch") {
        return Err(AppError::Validation(
            "scope must be 'chapter', 'probetest', or 'scratch'".into(),
        ));
    }
    static KEY_RE: OnceLock<Regex> = OnceLock::new();
    let re = KEY_RE.get_or_init(|| Regex::new(r"^[A-Za-z0-9][A-Za-z0-9._-]{0,120}$").unwrap());
    if item_key.contains("..") || item_key.contains('\0') || !re.is_match(item_key) {
        return Err(AppError::Validation("invalid sketch item_key".into()));
    }
    Ok(())
}

pub fn validate_paper_style(style: &str) -> AppResult<()> {
    if !matches!(style, "blank" | "dot" | "grid" | "lined") {
        return Err(AppError::Validation(
            "paper_style must be 'blank', 'dot', 'grid', or 'lined'".into(),
        ));
    }
    Ok(())
}

/// Strictly server-authoritative XP table — NEVER trusts client-supplied XP amounts!
pub fn xp_for_event(event_type: &str) -> Option<(i32, i32)> {
    // Returns (xp_reward, default_minutes)
    match event_type {
        "lernziel" => Some((15, 2)),
        "exercise" => Some((25, 5)),
        "flashcard" => Some((5, 1)),
        "lab" => Some((30, 8)),
        "podcast" => Some((40, 14)),
        "chapter_mastered" => Some((100, 10)),
        "probetest" => Some((150, 60)),
        "sketch" => Some((10, 3)),
        "daily_plan_complete" => Some((60, 0)),
        "focus_block" => Some((35, 25)),
        _ => None,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LevelInfo {
    pub level: i32,
    pub level_title: &'static str,
    pub current_level_xp: i32,
    pub next_level_xp: i32,
}

const LEVELS: &[(i32, &str)] = &[
    (0, "Lehrling"),
    (200, "Gymnasiast"),
    (600, "Kandidat"),
    (1400, "Maturand"),
    (2800, "Passerelle-Profi"),
    (5000, "ETH-Bereit"),
];

pub fn compute_level(total_xp: i32) -> LevelInfo {
    let xp = total_xp.max(0);
    let mut level = 1;
    let mut title = LEVELS[0].1;
    let mut curr_floor = 0;
    let mut next_ceil = LEVELS[1].0;

    for (i, (threshold, name)) in LEVELS.iter().enumerate() {
        if xp >= *threshold {
            level = (i + 1) as i32;
            title = *name;
            curr_floor = *threshold;
            next_ceil = LEVELS
                .get(i + 1)
                .map(|(t, _)| *t)
                .unwrap_or(curr_floor + 2000);
        }
    }

    LevelInfo {
        level,
        level_title: title,
        current_level_xp: curr_floor,
        next_level_xp: next_ceil,
    }
}

/// Update daily streak given previous `(current_streak, longest_streak, last_active_date)` and `today`.
pub fn update_streak(
    current_streak: i32,
    longest_streak: i32,
    last_active: Option<NaiveDate>,
    today: NaiveDate,
) -> (i32, i32, NaiveDate) {
    let new_current = match last_active {
        Some(prev) if prev == today => current_streak.max(1),
        Some(prev) if today.signed_duration_since(prev).num_days() == 1 => current_streak + 1,
        _ => 1,
    };
    let new_longest = longest_streak.max(new_current);
    (new_current, new_longest, today)
}

#[derive(Debug, Clone, Default)]
pub struct AchievementMetrics {
    pub total_actions: i64,
    pub total_xp: i32,
    pub current_streak: i32,
    pub longest_streak: i32,
    pub chapters_mastered: i64,
    pub bio_geo_mastered: i64,
    pub objectives_checked: i64,
    pub flashcards_reviewed: i64,
    pub podcasts_completed: i64,
    pub fehler_resolved: i64,
    pub probetests_done: i64,
    pub sketches_saved: i64,
    pub labs_used: i64,
    pub focus_blocks_done: i64,
    pub daily_plans_done: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AchievementStatus {
    pub id: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    pub icon: &'static str,
    pub unlocked: bool,
    pub unlocked_at: Option<String>,
    pub progress: i64,
    pub target: i64,
}

/// Evaluate all 12 Swiss academic achievements.
pub fn evaluate_achievements(
    m: &AchievementMetrics,
    existing_unlocked: &HashMap<String, String>,
) -> Vec<AchievementStatus> {
    let defs: Vec<(
        &'static str,
        &'static str,
        &'static str,
        &'static str,
        i64,
        i64,
    )> = vec![
        (
            "erster_schritt",
            "Erster Schritt",
            "Erste Lernaktion abgeschlossen.",
            "footprints",
            m.total_actions.max(if m.total_xp > 0 { 1 } else { 0 }),
            1,
        ),
        (
            "sieben_tage_serie",
            "7-Tage-Serie",
            "7 Tage in Folge aktiv gelernt.",
            "flame",
            m.longest_streak.max(m.current_streak) as i64,
            7,
        ),
        (
            "tals_lueckenbrecher",
            "TALS-Lückenbrecher",
            "3 Kapitel in Biologie oder Geografie gemeistert.",
            "compass",
            m.bio_geo_mastered,
            3,
        ),
        (
            "drei_d_entdecker",
            "3D-Entdecker",
            "Ein interaktives 3D-/2D-Labor ausprobiert.",
            "box",
            m.labs_used,
            1,
        ),
        (
            "podcast_hoerer",
            "Podcast-Hörer",
            "3 Lernpodcast-Episoden abgeschlossen.",
            "headphones",
            m.podcasts_completed,
            3,
        ),
        (
            "fehler_jaeger",
            "Fehler-Jäger",
            "5 Einträge im Fehlerprotokoll gelöst.",
            "target",
            m.fehler_resolved,
            5,
        ),
        (
            "pruefungsreif",
            "Prüfungsreif",
            "Alle 5 Probetests mindestens einmal absolviert.",
            "award",
            m.probetests_done,
            5,
        ),
        (
            "pencil_skizzierer",
            "Stift-Skizzierer",
            "Erste Apple-Pencil-Skizze gespeichert.",
            "pen-tool",
            m.sketches_saved,
            1,
        ),
        (
            "karteikarten_meister",
            "Recall-Profi",
            "50 SM-2-Karteikarten wiederholt.",
            "layers",
            m.flashcards_reviewed,
            50,
        ),
        (
            "lernziel_sammler",
            "Lernziel-Sammler",
            "25 SMK-Lernziele abgehakt.",
            "check-square",
            m.objectives_checked,
            25,
        ),
        (
            "kapitel_champion",
            "Kapitel-Champion",
            "10 Kapitel vollständig gemeistert.",
            "book-open",
            m.chapters_mastered,
            10,
        ),
        (
            "tagesplan_komplett",
            "Disziplin-Ass",
            "Einen kompletten Tagesplan abgeschlossen.",
            "sun",
            m.daily_plans_done,
            1,
        ),
    ];

    defs.into_iter()
        .map(|(id, title, description, icon, raw_prog, target)| {
            let unlocked_at = existing_unlocked.get(id).cloned();
            let unlocked = unlocked_at.is_some() || raw_prog >= target;
            AchievementStatus {
                id,
                title,
                description,
                icon,
                unlocked,
                unlocked_at,
                progress: raw_prog.min(target),
                target,
            }
        })
        .collect()
}

pub fn newly_unlocked_ids(
    evaluated: &[AchievementStatus],
    already_saved: &HashSet<String>,
) -> Vec<&'static str> {
    evaluated
        .iter()
        .filter(|a| a.unlocked && !already_saved.contains(a.id))
        .map(|a| a.id)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sketch_validation_allows_safe_keys_and_blocks_traversal() {
        assert!(validate_sketch_scope_and_key("chapter", "01_Zellbiologie").is_ok());
        assert!(validate_sketch_scope_and_key("probetest", "01_Probetest_Mathe").is_ok());
        assert!(validate_sketch_scope_and_key("scratch", "default").is_ok());

        assert!(validate_sketch_scope_and_key("admin", "foo").is_err());
        assert!(validate_sketch_scope_and_key("chapter", "../secret").is_err());
        assert!(validate_sketch_scope_and_key("chapter", "a/b").is_err());
        assert!(validate_sketch_scope_and_key("chapter", "a\0b").is_err());
    }

    #[test]
    fn server_xp_table_rejects_unknown_events() {
        assert_eq!(xp_for_event("lernziel"), Some((15, 2)));
        assert_eq!(xp_for_event("chapter_mastered"), Some((100, 10)));
        assert_eq!(xp_for_event("probetest"), Some((150, 60)));
        assert_eq!(xp_for_event("arbitrary_million_xp"), None);
        assert_eq!(daily_cap_for_event("daily_plan_complete"), 1);
        assert_eq!(daily_cap_for_event("focus_block"), 12);
        assert_eq!(daily_cap_for_event("unknown"), 0);
    }

    #[test]
    fn level_progression_follows_swiss_academic_tiers() {
        assert_eq!(compute_level(0).level_title, "Lehrling");
        assert_eq!(compute_level(250).level_title, "Gymnasiast");
        assert_eq!(compute_level(700).level_title, "Kandidat");
        assert_eq!(compute_level(1500).level_title, "Maturand");
        assert_eq!(compute_level(3000).level_title, "Passerelle-Profi");
        assert_eq!(compute_level(5200).level_title, "ETH-Bereit");
    }

    #[test]
    fn streak_increments_same_day_preserves_and_resets_on_gap() {
        let d1 = NaiveDate::from_ymd_opt(2027, 1, 10).unwrap();
        let d2 = NaiveDate::from_ymd_opt(2027, 1, 11).unwrap();
        let d4 = NaiveDate::from_ymd_opt(2027, 1, 13).unwrap();

        assert_eq!(update_streak(0, 0, None, d1), (1, 1, d1));
        assert_eq!(update_streak(3, 5, Some(d1), d1), (3, 5, d1));
        assert_eq!(update_streak(3, 3, Some(d1), d2), (4, 4, d2));
        assert_eq!(update_streak(4, 7, Some(d1), d4), (1, 7, d4));
    }

    #[test]
    fn achievements_track_progress_and_unlock_correctly() {
        let metrics = AchievementMetrics {
            total_actions: 10,
            total_xp: 220,
            current_streak: 7,
            longest_streak: 7,
            bio_geo_mastered: 3,
            sketches_saved: 1,
            ..Default::default()
        };
        let eval = evaluate_achievements(&metrics, &HashMap::new());
        assert_eq!(eval.len(), 12);
        let unlocked: Vec<&str> = eval.iter().filter(|a| a.unlocked).map(|a| a.id).collect();
        assert!(unlocked.contains(&"erster_schritt"));
        assert!(unlocked.contains(&"sieben_tage_serie"));
        assert!(unlocked.contains(&"tals_lueckenbrecher"));
        assert!(unlocked.contains(&"pencil_skizzierer"));
        assert!(!unlocked.contains(&"pruefungsreif"));
    }
}
