use passerelle_backend::content::parser::parse_vault;
use std::path::Path;

/// Legacy vault-only fixture: parses the raw Obsidian vault WITHOUT the 6
/// supplement chapters in `content/supplements`. Its fixture counts are
/// 63 chapters / 366 objectives / 449 flashcards; production content includes
/// the supplements and is asserted as 69 / 412 / 567 by
/// `parses_vault_plus_supplements_for_production_content`.
#[test]
fn parses_real_passerelle_vault_only_fixture() {
    let vault = Path::new("/home/fankhauserli/Work/Obsidian/Pasarelle");
    if !vault.is_dir() {
        eprintln!("skipping vault-only parity test (vault not mounted in CI)");
        return;
    }

    let parsed = parse_vault(vault).expect("vault parse must succeed");
    let s = &parsed.stats;

    assert_eq!(s.markdown_files, 123, "expected 123 markdown files");
    assert_eq!(s.chapters, 63, "expected 63 vault-only study chapters");
    assert_eq!(
        s.bundles_excluded, 8,
        "expected 8 NotebookLM bundles excluded"
    );
    assert_eq!(s.probetests, 5, "expected 5 probetests");
    assert_eq!(s.podcasts, 25, "expected 25 podcast episodes");
    assert_eq!(s.transcript_turns, 1850, "expected 1850 transcript turns");
    assert!(
        s.total_audio_seconds > 10_000,
        "expected real MP3 duration > 10,000s, got {}",
        s.total_audio_seconds
    );
    assert_eq!(s.diagrams, 58, "expected 58 diagrams/photos");
    assert_eq!(
        s.objectives, 366,
        "expected 366 vault-only Lernziele checkboxes"
    );
    assert_eq!(s.flashcards, 449, "expected 449 vault-only flashcards");
    assert_eq!(s.milestones, 8, "expected 8 milestones from 00_HOME");
    assert_eq!(
        s.wikilinks_unresolved, 0,
        "expected 0 unresolved wikilinks after \\| unescaping"
    );
    assert!(
        s.schedule_weeks >= 10,
        "expected schedule weeks parsed from 03_Zeitplan"
    );
    assert!(
        s.structured_sections >= 200,
        "expected structured concept sections, got {}",
        s.structured_sections
    );
    assert!(
        s.structured_exercises >= 100,
        "expected structured exercises, got {}",
        s.structured_exercises
    );
    assert!(
        s.chapters_with_labs >= 12,
        "expected chapters mapped to 12 interactive labs, got {}",
        s.chapters_with_labs
    );

    // Spot-check chapter structured payload (Bio 01 Zelle has cell-3d, podcast, figure, GIBB context, exercises)
    let bio1 = parsed
        .payload
        .documents
        .iter()
        .find(|d| d.slug == "01_Zellbiologie_und_Biomembranen")
        .expect("bio ch1 missing");
    assert_eq!(bio1.structured_json["lab_ids"][0], "cell-3d");
    assert!(bio1.structured_json["gibb_context"].as_str().is_some());
    assert!(!bio1.structured_json["linked_podcasts"]
        .as_array()
        .unwrap()
        .is_empty());
    assert!(!bio1.structured_json["featured_figures"]
        .as_array()
        .unwrap()
        .is_empty());
    assert!(!bio1.structured_json["exercises"]
        .as_array()
        .unwrap()
        .is_empty());
    assert!(!bio1.structured_json["lernziele"]
        .as_array()
        .unwrap()
        .is_empty());
    assert!(!bio1.structured_json["chapter_flashcards"]
        .as_array()
        .unwrap()
        .is_empty());
    assert_eq!(bio1.structured_json["discipline"], "natural");
    assert_eq!(
        bio1.structured_json["display_title"],
        "Zellbiologie und Biomembranen"
    );

    // Ensure ZERO empty sections across ALL 63 chapters and every discipline is populated
    let mut seen_disciplines = std::collections::BTreeSet::new();
    let mut total_blocks = 0usize;
    let mut block_types = std::collections::BTreeSet::new();
    for doc in parsed
        .payload
        .documents
        .iter()
        .filter(|d| d.doc_type == "chapter")
    {
        let disp = doc.structured_json["discipline"].as_str().unwrap_or("");
        assert!(!disp.is_empty(), "missing discipline on {}", doc.slug);
        seen_disciplines.insert(disp.to_string());
        let sections = doc.structured_json["sections"].as_array().unwrap();
        for sec in sections {
            let blocks = sec["blocks"].as_array().unwrap();
            assert!(
                !blocks.is_empty(),
                "empty section '{}' found in {}",
                sec["heading"],
                doc.slug
            );
            total_blocks += blocks.len();
            for b in blocks {
                if let Some(t) = b["type"].as_str() {
                    block_types.insert(t.to_string());
                }
            }
        }
    }
    assert_eq!(seen_disciplines.len(), 4, "expected all 4 disciplines");
    assert!(
        total_blocks > 1000,
        "expected rich blocks, got {total_blocks}"
    );
    assert!(
        block_types.contains("formula_plaque"),
        "missing formula_plaque"
    );
    assert!(
        block_types.contains("comparison_table"),
        "missing comparison_table"
    );
    assert!(block_types.contains("exam_trap"), "missing exam_trap");
    assert!(
        block_types.contains("worked_example"),
        "missing worked_example"
    );
    assert!(block_types.contains("mermaid"), "missing mermaid");

    // Ensure NotebookLM bundles are excluded from default search
    let bundles_searchable = parsed
        .payload
        .documents
        .iter()
        .filter(|d| d.doc_type == "bundle" && d.include_in_search)
        .count();
    assert_eq!(bundles_searchable, 0);
}

#[test]
fn parses_vault_plus_supplements_for_production_content() {
    let vault = Path::new("/home/fankhauserli/Work/Obsidian/Pasarelle");
    let supplements = Path::new("content/supplements");
    if !vault.is_dir() || !supplements.is_dir() {
        eprintln!("skipping vault+supplements parity test");
        return;
    }

    let parsed =
        passerelle_backend::content::parser::parse_vault_with_supplements(vault, Some(supplements))
            .expect("vault + supplements parse must succeed");
    let s = &parsed.stats;

    assert_eq!(s.chapters, 69, "expected 63 vault + 6 supplement chapters");
    assert_eq!(
        s.objectives, 412,
        "expected production total of 412 Lernziele checkboxes"
    );
    assert_eq!(
        s.flashcards, 567,
        "expected production total of 567 flashcards"
    );
    assert_eq!(s.wikilinks_unresolved, 0, "expected 0 unresolved wikilinks");

    let supp_docs: Vec<_> = parsed
        .payload
        .documents
        .iter()
        .filter(|d| d.vault_path.starts_with("supplements/"))
        .collect();
    assert_eq!(supp_docs.len(), 6, "expected 6 supplement docs");

    for doc in supp_docs {
        let ex_len = doc.structured_json["exercises"]
            .as_array()
            .map_or(0, Vec::len);
        let fc_len = doc.structured_json["chapter_flashcards"]
            .as_array()
            .map_or(0, Vec::len);
        let sec_len = doc.structured_json["sections"]
            .as_array()
            .map_or(0, Vec::len);
        assert!(ex_len >= 12, "{} has only {ex_len} exercises", doc.slug);
        assert!(fc_len >= 15, "{} has only {fc_len} flashcards", doc.slug);
        assert!(sec_len >= 3, "{} has only {sec_len} sections", doc.slug);
        for sec in doc.structured_json["sections"].as_array().unwrap() {
            assert!(
                !sec["blocks"].as_array().unwrap().is_empty(),
                "empty section in supplement {}",
                doc.slug
            );
        }
    }
}
