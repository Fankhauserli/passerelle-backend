use anyhow::{anyhow, Context, Result};
use clap::Parser;
use passerelle_backend::content::parser::parse_vault_with_supplements;
use passerelle_backend::content::sync::SyncStatusManifest;
use std::path::PathBuf;
use std::time::Duration;

#[derive(Debug, Parser)]
#[command(
    name = "passerelle-sync",
    about = "Parse the Passerelle 2027 Obsidian vault and idempotently sync content + media to passerelle-backend."
)]
struct Args {
    /// Path to the read-only Obsidian vault root
    #[arg(long)]
    vault: PathBuf,

    /// Optional directory containing SMK-2023 supplement chapters (auto-detects content/supplements)
    #[arg(long)]
    supplements: Option<PathBuf>,

    /// Parse and validate vault without sending HTTP requests
    #[arg(long, default_value_t = false)]
    dry_run: bool,

    /// Re-upsert all documents even when their content hash is unchanged
    /// (use after parser changes so stored structured_json is regenerated)
    #[arg(long, default_value_t = false)]
    force: bool,

    /// Base URL of passerelle-backend (e.g. https://passerelle.voyagera.ch)
    #[arg(long, env = "PASSERELLE_API_URL")]
    api_url: Option<String>,

    /// Admin sync token (constant-time verified on server)
    #[arg(long, env = "SYNC_ADMIN_TOKEN")]
    token: Option<String>,
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();

    println!("Parsing vault: {}", args.vault.display());
    let auto_supplements = PathBuf::from("content/supplements");
    let effective_supplements = args.supplements.as_deref().or_else(|| {
        auto_supplements
            .is_dir()
            .then_some(auto_supplements.as_path())
    });
    if let Some(sdir) = effective_supplements {
        println!("Including supplements: {}", sdir.display());
    }
    let mut parsed = parse_vault_with_supplements(&args.vault, effective_supplements)?;
    parsed.payload.force_resync = args.force;
    let s = &parsed.stats;

    let total_mins = s.total_audio_seconds / 60;
    let total_hrs = (s.total_audio_seconds as f64) / 3600.0;

    println!("Vault Audit Summary:");
    println!("  Markdown files:        {}", s.markdown_files);
    println!("  Chapters:              {}", s.chapters);
    println!("  MOCs:                  {}", s.mocs);
    println!("  NotebookLM excluded:   {}", s.bundles_excluded);
    println!("  Probetests:            {}", s.probetests);
    println!("  Podcasts:              {}", s.podcasts);
    println!("  Transcript turns:      {}", s.transcript_turns);
    println!(
        "  Real audio duration:   {}s (~{} min / {:.2} h)",
        s.total_audio_seconds, total_mins, total_hrs
    );
    println!("  Diagrams & photos:     {}", s.diagrams);
    println!("  Lernziele checkboxes:  {}", s.objectives);
    println!("  Flashcards:            {}", s.flashcards);
    println!("  Milestones (00_HOME):  {}", s.milestones);
    println!("  Schedule weeks:        {}", s.schedule_weeks);
    println!("  Wikilinks resolved:    {}", s.wikilinks_resolved);
    println!("  Wikilinks unresolved:  {}", s.wikilinks_unresolved);
    println!("  Media embeds:          {}", s.embeds_count);
    println!("  Structured sections:   {}", s.structured_sections);
    println!("  Structured exercises:  {}", s.structured_exercises);
    println!("  Chapters w/ 3D/2D lab: {}", s.chapters_with_labs);

    if args.dry_run {
        if s.wikilinks_unresolved > 0 {
            eprintln!(
                "ERROR: {} unresolved wikilinks found",
                s.wikilinks_unresolved
            );
            std::process::exit(1);
        }
        println!("Dry run complete — 0 errors.");
        return Ok(());
    }

    let api_url = args
        .api_url
        .as_deref()
        .map(|u| u.trim_end_matches('/').to_string())
        .ok_or_else(|| anyhow!("--api-url is required when not using --dry-run"))?;
    let token = args
        .token
        .as_deref()
        .filter(|t| !t.trim().is_empty())
        .ok_or_else(|| {
            anyhow!("--token (or SYNC_ADMIN_TOKEN) is required when not using --dry-run")
        })?;

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(120))
        .build()?;

    // 1. Fetch existing sync manifest to skip unchanged media files
    let status_resp = client
        .get(format!("{api_url}/api/admin/sync/status"))
        .header("X-Sync-Token", token)
        .send()
        .await
        .context("failed fetching sync status")?;
    if !status_resp.status().is_success() {
        return Err(anyhow!(
            "sync status returned HTTP {}",
            status_resp.status()
        ));
    }
    let manifest: SyncStatusManifest = status_resp.json().await?;

    // 2. Upload changed or missing media files first (audio + diagrams)
    let mut uploaded_media = 0usize;
    let mut skipped_media = 0usize;
    for media in &parsed.media_files {
        if manifest
            .media_hashes
            .get(&media.meta.filename)
            .map(String::as_str)
            == Some(media.meta.sha256_hex.as_str())
        {
            skipped_media += 1;
            continue;
        }
        let bytes = tokio::fs::read(&media.disk_path).await?;
        let url = format!(
            "{api_url}/api/admin/sync/media/{}/{}",
            media.kind, media.meta.filename
        );
        let resp = client
            .put(&url)
            .header("X-Sync-Token", token)
            .header("X-Media-Sha256", &media.meta.sha256_hex)
            .header("If-None-Match", format!("\"{}\"", media.meta.sha256_hex))
            .header(reqwest::header::CONTENT_TYPE, &media.meta.mime_type)
            .body(bytes)
            .send()
            .await
            .with_context(|| format!("failed uploading {}", media.meta.filename))?;

        if resp.status() == reqwest::StatusCode::NOT_MODIFIED {
            skipped_media += 1;
        } else if resp.status().is_success() {
            uploaded_media += 1;
        } else {
            return Err(anyhow!(
                "uploading {} failed with HTTP {}",
                media.meta.filename,
                resp.status()
            ));
        }
    }
    println!("Media sync complete: {uploaded_media} uploaded, {skipped_media} unchanged.");

    // 3. Push content batch JSON
    let resp = client
        .post(format!("{api_url}/api/admin/sync/content"))
        .header("X-Sync-Token", token)
        .json(&parsed.payload)
        .send()
        .await
        .context("failed posting content sync batch")?;

    if !resp.status().is_success() {
        let code = resp.status();
        let body = resp.text().await.unwrap_or_default();
        return Err(anyhow!("content sync failed with HTTP {code}: {body}"));
    }

    let result: serde_json::Value = resp.json().await?;
    println!("Content sync complete: {result}");
    Ok(())
}
