use crate::content::SyncContentPayload;
use anyhow::{anyhow, Context, Result};
use reqwest::Certificate;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::Path;
use std::time::Duration;

pub const OPENSEARCH_INDEX: &str = "passerelle_content";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchHit {
    pub kind: String,
    pub slug: String,
    pub title: String,
    pub subject_slug: Option<String>,
    pub snippet: String,
    pub rank: f64,
}

#[derive(Debug, Clone)]
pub struct OpenSearchConfig {
    pub url: String,
    pub username: Option<String>,
    pub password: Option<String>,
    pub ca_cert_path: Option<String>,
}

#[derive(Clone)]
pub struct OpenSearchClient {
    http: reqwest::Client,
    base_url: String,
    username: Option<String>,
    password: Option<String>,
    index: String,
}

impl OpenSearchClient {
    /// Construct an OpenSearch client with strict TLS verification.
    /// When `ca_cert_path` is provided, loads that PEM CA cert as a trusted root.
    /// NEVER disables TLS certificate verification.
    pub fn new(cfg: OpenSearchConfig) -> Result<Self> {
        let mut builder = reqwest::Client::builder().timeout(Duration::from_secs(10));

        if let Some(ref ca_path) = cfg.ca_cert_path {
            if !ca_path.trim().is_empty() {
                let pem = std::fs::read(Path::new(ca_path))
                    .with_context(|| format!("failed reading OPENSEARCH_CA_CERT at {ca_path}"))?;
                let cert = Certificate::from_pem(&pem)
                    .with_context(|| format!("invalid PEM in OPENSEARCH_CA_CERT at {ca_path}"))?;
                builder = builder.add_root_certificate(cert);
            }
        }

        let http = builder
            .build()
            .context("failed building OpenSearch HTTP client")?;
        Ok(Self {
            http,
            base_url: cfg.url.trim_end_matches('/').to_string(),
            username: cfg.username.filter(|u| !u.trim().is_empty()),
            password: cfg.password.filter(|p| !p.is_empty()),
            index: OPENSEARCH_INDEX.to_string(),
        })
    }

    fn apply_auth(&self, req: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        match (&self.username, &self.password) {
            (Some(u), Some(p)) => req.basic_auth(u, Some(p)),
            (Some(u), None) => req.basic_auth(u, Option::<&str>::None),
            _ => req,
        }
    }

    /// Ensure `passerelle_content` index exists with German + asciifolding + lowercase analyzer.
    pub async fn ensure_index(&self) -> Result<()> {
        let url = format!("{}/{}", self.base_url, self.index);
        let head = self.apply_auth(self.http.head(&url)).send().await?;
        if head.status().is_success() {
            return Ok(());
        }

        let mapping = json!({
            "settings": {
                "number_of_shards": 1,
                "number_of_replicas": 0,
                "analysis": {
                    "analyzer": {
                        "passerelle_de": {
                            "type": "custom",
                            "tokenizer": "standard",
                            "filter": ["lowercase", "german_normalization", "asciifolding", "german_stemmer"]
                        }
                    },
                    "filter": {
                        "german_stemmer": {
                            "type": "stemmer",
                            "language": "light_german"
                        }
                    }
                }
            },
            "mappings": {
                "properties": {
                    "kind": { "type": "keyword" },
                    "slug": { "type": "keyword" },
                    "subject_slug": { "type": "keyword" },
                    "title": { "type": "text", "analyzer": "passerelle_de" },
                    "tags": { "type": "text", "analyzer": "passerelle_de" },
                    "body": { "type": "text", "analyzer": "passerelle_de" }
                }
            }
        });

        let resp = self
            .apply_auth(self.http.put(&url))
            .json(&mapping)
            .send()
            .await
            .context("failed creating OpenSearch index")?;

        if !resp.status().is_success() && resp.status() != reqwest::StatusCode::BAD_REQUEST {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            return Err(anyhow!(
                "OpenSearch index creation failed ({status}): {body}"
            ));
        }
        Ok(())
    }

    /// Bulk-index shared curriculum content ONLY (never user notes or Fehlerprotokoll!).
    /// Covers chapters/docs (`include_in_search`), probetests, podcasts, all transcript turns,
    /// diagrams, structured exercises, and flashcards.
    pub async fn bulk_index_curriculum(&self, payload: &SyncContentPayload) -> Result<usize> {
        self.ensure_index().await?;

        let mut lines = Vec::new();
        let mut count = 0usize;

        let mut push_doc = |id: String, doc: Value| {
            let meta = json!({ "index": { "_index": self.index, "_id": id } });
            lines.push(meta.to_string());
            lines.push(doc.to_string());
            count += 1;
        };

        // 1. Documents (chapters, probetests, podcasts, dashboard/moc where include_in_search=true)
        for d in &payload.documents {
            if !d.include_in_search {
                continue;
            }
            push_doc(
                format!("doc:{}", d.slug),
                json!({
                    "kind": d.doc_type,
                    "slug": d.slug,
                    "subject_slug": d.subject_slug,
                    "title": d.title,
                    "tags": d.tags.join(" "),
                    "body": clean_search_text(&d.plain_text),
                }),
            );

            // 2. Structured exercises inside this document
            if let Some(exercises) = d.structured_json.get("exercises").and_then(Value::as_array) {
                for (i, ex) in exercises.iter().enumerate() {
                    let ex_id = ex
                        .get("id")
                        .and_then(Value::as_str)
                        .map(String::from)
                        .unwrap_or_else(|| format!("{}-ex-{}", d.slug, i + 1));
                    let title = ex
                        .get("title")
                        .and_then(Value::as_str)
                        .unwrap_or("Übungsaufgabe");
                    let prompt = ex.get("prompt_md").and_then(Value::as_str).unwrap_or("");
                    let sol = ex.get("solution_md").and_then(Value::as_str).unwrap_or("");
                    push_doc(
                        format!("exercise:{ex_id}"),
                        json!({
                            "kind": "exercise",
                            "slug": d.slug,
                            "subject_slug": d.subject_slug,
                            "title": format!("{} — {}", d.title, title),
                            "tags": "uebung aufgabe",
                            "body": clean_search_text(&format!("{prompt}\n{sol}")),
                        }),
                    );
                }
            }
        }

        // 3. Podcast transcript turns (1,850 turns grouped cleanly per episode + turn id)
        for ep in &payload.podcasts {
            if let Some(turns) = ep.transcript_json.as_array() {
                for (idx, turn) in turns.iter().enumerate() {
                    let speaker = turn.get("speaker").and_then(Value::as_str).unwrap_or("");
                    let text = turn.get("text").and_then(Value::as_str).unwrap_or("");
                    if text.trim().is_empty() {
                        continue;
                    }
                    push_doc(
                        format!("transcript:{}:{idx}", ep.slug),
                        json!({
                            "kind": "transcript",
                            "slug": ep.slug,
                            "subject_slug": ep.subject_slug,
                            "title": format!("{} — {} ({speaker})", ep.episode_code, ep.title),
                            "tags": format!("podcast transcript {speaker}"),
                            "body": text,
                        }),
                    );
                }
            }
        }

        // 4. Diagrams (images)
        for m in &payload.media_metadata {
            if m.media_type != "image" {
                continue;
            }
            push_doc(
                format!("diagram:{}", m.filename),
                json!({
                    "kind": "diagram",
                    "slug": m.filename,
                    "subject_slug": m.subject_slug,
                    "title": m.title.clone().unwrap_or_else(|| m.filename.clone()),
                    "tags": m.category.clone().unwrap_or_else(|| "grafik".into()),
                    "body": format!("{} {}", m.filename, m.linked_doc_slugs.join(" ")),
                }),
            );
        }

        // 5. Vault flashcards
        for fc in &payload.flashcards {
            push_doc(
                format!("flashcard:{}:{}", fc.document_slug, fc.stable_key),
                json!({
                    "kind": "flashcard",
                    "slug": fc.document_slug,
                    "subject_slug": fc.subject_slug,
                    "title": fc.front_markdown,
                    "tags": "flashcard karteikarte active recall",
                    "body": fc.back_markdown,
                }),
            );
        }

        if lines.is_empty() {
            return Ok(0);
        }

        // Send NDJSON in chunks of ~500 documents (1000 lines) to stay well within bulk limits
        let chunk_lines = 1000;
        let bulk_url = format!("{}/{}/_bulk", self.base_url, self.index);
        for chunk in lines.chunks(chunk_lines) {
            let mut ndjson = chunk.join("\n");
            ndjson.push('\n');

            let resp = self
                .apply_auth(self.http.post(&bulk_url))
                .header(reqwest::header::CONTENT_TYPE, "application/x-ndjson")
                .timeout(Duration::from_secs(30))
                .body(ndjson)
                .send()
                .await
                .context("OpenSearch bulk request failed")?;

            if !resp.status().is_success() {
                let status = resp.status();
                let body = resp.text().await.unwrap_or_default();
                return Err(anyhow!("OpenSearch bulk failed ({status}): {body}"));
            }

            let body: Value = resp.json().await.unwrap_or_else(|_| json!({}));
            if body.get("errors").and_then(Value::as_bool) == Some(true) {
                tracing::warn!("OpenSearch bulk indexing reported partial item errors");
            }
        }

        Ok(count)
    }

    /// Build the typo-tolerant fuzzy German OpenSearch query body.
    pub fn build_search_query(
        raw_q: &str,
        kind: Option<&str>,
        subject: Option<&str>,
        limit: i64,
        offset: i64,
    ) -> Value {
        let mut filters = Vec::new();
        if let Some(k) = kind.filter(|s| !s.is_empty()) {
            filters.push(json!({ "term": { "kind": k } }));
        }
        if let Some(s) = subject.filter(|s| !s.is_empty()) {
            filters.push(json!({ "term": { "subject_slug": s } }));
        }

        json!({
            "from": offset.max(0),
            "size": limit.clamp(1, 100),
            "query": {
                "bool": {
                    "must": [{
                        "multi_match": {
                            "query": raw_q,
                            "fields": ["title^4", "tags^2", "body"],
                            "fuzziness": "AUTO",
                            "prefix_length": 1,
                            "operator": "or"
                        }
                    }],
                    "filter": filters
                }
            },
            "highlight": {
                "encoder": "html",
                "pre_tags": ["<mark>"],
                "post_tags": ["</mark>"],
                "fields": {
                    "body": { "fragment_size": 160, "number_of_fragments": 1 },
                    "title": { "number_of_fragments": 0 }
                }
            }
        })
    }

    pub async fn search(
        &self,
        raw_q: &str,
        kind: Option<&str>,
        subject: Option<&str>,
        limit: i64,
        offset: i64,
    ) -> Result<(usize, Vec<SearchHit>)> {
        let url = format!("{}/{}/_search", self.base_url, self.index);
        let body = Self::build_search_query(raw_q, kind, subject, limit, offset);

        let resp = self
            .apply_auth(self.http.post(&url))
            .json(&body)
            .timeout(Duration::from_secs(5))
            .send()
            .await
            .context("OpenSearch query request failed")?;

        if !resp.status().is_success() {
            return Err(anyhow!(
                "OpenSearch search failed with HTTP {}",
                resp.status()
            ));
        }

        let json: Value = resp.json().await.context("invalid OpenSearch JSON")?;
        let total = json
            .pointer("/hits/total/value")
            .and_then(Value::as_u64)
            .unwrap_or(0) as usize;

        let mut hits = Vec::new();
        if let Some(arr) = json.pointer("/hits/hits").and_then(Value::as_array) {
            for h in arr {
                let src = match h.get("_source") {
                    Some(s) => s,
                    None => continue,
                };
                let raw_snippet = h
                    .pointer("/highlight/body/0")
                    .or_else(|| h.pointer("/highlight/title/0"))
                    .and_then(Value::as_str)
                    .unwrap_or("");
                hits.push(SearchHit {
                    kind: src
                        .get("kind")
                        .and_then(Value::as_str)
                        .unwrap_or("chapter")
                        .to_string(),
                    slug: src
                        .get("slug")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string(),
                    title: src
                        .get("title")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string(),
                    subject_slug: src
                        .get("subject_slug")
                        .and_then(Value::as_str)
                        .map(String::from),
                    snippet: sanitize_highlight_snippet(&clean_snippet_text(raw_snippet)),
                    rank: h.get("_score").and_then(Value::as_f64).unwrap_or(0.0),
                });
            }
        }

        Ok((total, hits))
    }
}

/// Strip Obsidian callout markers (`[!tip]`, `[!warning]`, etc.), embeds, and LaTeX delimiters
/// so search snippets read cleanly for learners.
pub fn clean_search_text(input: &str) -> String {
    static CALLOUT_RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    static EMBED_RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    static WIKI_RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let callout_re = CALLOUT_RE
        .get_or_init(|| regex::Regex::new(r"\[![a-zA-Z]+\][+-]?\s*").expect("callout re"));
    let embed_re =
        EMBED_RE.get_or_init(|| regex::Regex::new(r"!\[\[[^\]]+\]\]").expect("embed re"));
    let wiki_re = WIKI_RE.get_or_init(|| regex::Regex::new(r"\[\[([^\]]+)\]\]").expect("wiki re"));

    let s1 = embed_re.replace_all(input, " ");
    let s2 = callout_re.replace_all(&s1, " ");
    let s3 = wiki_re.replace_all(&s2, |caps: &regex::Captures| {
        let inner = caps[1].replace("\\|", "|");
        inner.split('|').next_back().unwrap_or("").to_string()
    });
    s3.replace("$$", " ")
        .replace('$', "")
        .replace(['*', '`'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Strip LaTeX commands and braces for user-facing `/suche` snippets while keeping `<mark>`
/// highlight tags intact. Raw math tokens remain indexed via `clean_search_text` for search matching.
pub fn clean_snippet_text(input: &str) -> String {
    static WRAPPER_RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    static SQRT_RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    static FRAC_RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    static CMD_RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    static SPACE_CMD_RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();

    let wrapper_re = WRAPPER_RE.get_or_init(|| {
        regex::Regex::new(
            r"\\(?:text|mathrm|mathbf|mathit|mathbb|operatorname|mathcal|overline|underline|hat|vec|bar)\{([^{}]*)\}",
        )
        .expect("wrapper re")
    });
    let sqrt_re =
        SQRT_RE.get_or_init(|| regex::Regex::new(r"\\sqrt\{([^{}]*)\}").expect("sqrt re"));
    let frac_re = FRAC_RE.get_or_init(|| {
        regex::Regex::new(r"\\[dt]?frac\{([^{}]*)\}\{([^{}]*)\}").expect("frac re")
    });
    let cmd_re = CMD_RE.get_or_init(|| regex::Regex::new(r"\\([a-zA-Z]+)").expect("cmd re"));
    let space_cmd_re =
        SPACE_CMD_RE.get_or_init(|| regex::Regex::new(r"\\[,;:! ]").expect("space cmd re"));

    let mut s = clean_search_text(input);
    // Run nested brace unwrapping up to 3 passes (handles e.g. `\frac{\text{CO}_2}{2}`).
    for _ in 0..3 {
        let next = wrapper_re.replace_all(&s, "$1").into_owned();
        let next = sqrt_re.replace_all(&next, "√($1)").into_owned();
        let next = frac_re.replace_all(&next, "$1/$2").into_owned();
        if next == s {
            break;
        }
        s = next;
    }

    let s = space_cmd_re.replace_all(&s, " ");
    let s = cmd_re.replace_all(&s, |caps: &regex::Captures| -> String {
        match &caps[1] {
            "times" => "×".to_string(),
            "cdot" => "·".to_string(),
            "approx" => "≈".to_string(),
            "neq" | "ne" => "≠".to_string(),
            "leq" | "le" => "≤".to_string(),
            "geq" | "ge" => "≥".to_string(),
            "pm" => "±".to_string(),
            "rightarrow" | "to" => "→".to_string(),
            "Rightarrow" => "⇒".to_string(),
            "leftrightarrow" => "↔".to_string(),
            "infty" => "∞".to_string(),
            "Delta" => "Δ".to_string(),
            "alpha" => "α".to_string(),
            "beta" => "β".to_string(),
            "gamma" => "γ".to_string(),
            "delta" => "δ".to_string(),
            "lambda" => "λ".to_string(),
            "mu" => "μ".to_string(),
            "pi" => "π".to_string(),
            "sigma" => "σ".to_string(),
            "omega" => "ω".to_string(),
            "sum" => "∑".to_string(),
            "int" => "∫".to_string(),
            "partial" => "∂".to_string(),
            "in" => "∈".to_string(),
            "notin" => "∉".to_string(),
            "subset" => "⊂".to_string(),
            // Mathematical function names are prose — keep them readable in snippets
            // (`\ln(x^2+1)` → `ln(x^2+1)`, `\frac{\sin(2x)}{x}` → `sin(2x)/x`).
            "ln" | "lg" | "log" | "sin" | "cos" | "tan" | "cot" | "sec" | "csc" | "arcsin"
            | "arccos" | "arctan" | "sinh" | "cosh" | "tanh" | "coth" | "exp" | "lim" | "max"
            | "min" | "sup" | "inf" | "det" | "dim" | "deg" | "gcd" | "lcm" | "mod" | "bmod"
            | "ker" | "arg" => caps[1].to_string(),
            // Pure TeX layout/spacing commands: drop them completely so delimiters stay attached.
            "big" | "Big" | "bigg" | "Bigg" | "left" | "right" | "displaystyle" | "textstyle"
            | "scriptstyle" | "limits" | "nolimits" | "quad" | "qquad" => String::new(),
            _ => " ".to_string(),
        }
    });

    s.replace(['{', '}', '\\'], "")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Strictly escape all HTML except literal `<mark>` and `</mark>` tags.
/// Prevents any XSS even if a source document or highlight fragment contains raw HTML.
pub fn sanitize_highlight_snippet(input: &str) -> String {
    let mut escaped = String::with_capacity(input.len());
    let mut rest = input;
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix("<mark>") {
            escaped.push_str("<mark>");
            rest = after;
        } else if let Some(after) = rest.strip_prefix("</mark>") {
            escaped.push_str("</mark>");
            rest = after;
        } else {
            let ch = rest.chars().next().expect("non-empty");
            match ch {
                '<' => escaped.push_str("&lt;"),
                '>' => escaped.push_str("&gt;"),
                '"' => escaped.push_str("&quot;"),
                '\'' => escaped.push_str("&#x27;"),
                '&' => {
                    // Preserve already HTML-encoded entities produced by OpenSearch `encoder: "html"`
                    if rest.starts_with("&lt;")
                        || rest.starts_with("&gt;")
                        || rest.starts_with("&amp;")
                        || rest.starts_with("&quot;")
                        || rest.starts_with("&#x27;")
                        || rest.starts_with("&#39;")
                    {
                        escaped.push('&');
                    } else {
                        escaped.push_str("&amp;");
                    }
                }
                _ => escaped.push(ch),
            }
            rest = &rest[ch.len_utf8()..];
        }
    }
    escaped
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::extract::State;
    use axum::http::StatusCode;
    use axum::routing::{head, post, put};
    use axum::{Json, Router};
    use std::sync::{Arc, Mutex};
    use tokio::net::TcpListener;

    #[test]
    fn sanitize_highlight_preserves_only_mark_tags() {
        let dirty = r#"<script>alert(1)</script>Die <mark>Mitochondrien</mark> sind <img src=x onerror=alert(2)> Kraftwerke."#;
        let clean = sanitize_highlight_snippet(dirty);
        assert!(clean.contains("<mark>Mitochondrien</mark>"));
        assert!(!clean.contains("<script>"));
        assert!(!clean.contains("<img"));
        assert!(clean.contains("&lt;script&gt;"));
    }

    #[test]
    fn clean_search_text_strips_callouts_embeds_and_latex() {
        let raw =
            "> [!tip] ![[Grafik_Bio.png]] [[01_Zelle|Zelle]] $$\\vec{a} \\times \\vec{b}$$ $CO_2$";
        let cleaned = clean_search_text(raw);
        assert!(!cleaned.contains("[!tip]"));
        assert!(!cleaned.contains("![["));
        assert!(!cleaned.contains("$$"));
        assert!(!cleaned.contains('$'));
        assert!(cleaned.contains("Zelle"));
    }

    #[test]
    fn clean_snippet_text_strips_latex_commands_and_preserves_mark() {
        let raw = r#"Die <mark>Photosynthese</mark> nutzt $$\frac{\text{CO}_2}{2} + \sqrt{x} \rightarrow \mathbb{R}$$ mit \alpha \times \beta"#;
        let snippet = clean_snippet_text(raw);
        assert!(snippet.contains("<mark>Photosynthese</mark>"));
        assert!(snippet.contains("CO_2/2"));
        assert!(snippet.contains("√(x)"));
        assert!(snippet.contains("→"));
        assert!(snippet.contains("R"));
        assert!(snippet.contains("α × β"));
        assert!(!snippet.contains("\\text"));
        assert!(!snippet.contains("\\frac"));
        assert!(!snippet.contains("\\mathbb"));
        assert!(!snippet.contains("\\sqrt"));
        assert!(!snippet.contains('{'));
        assert!(!snippet.contains('}'));
        assert!(!snippet.contains('\\'));
    }

    #[test]
    fn clean_snippet_text_keeps_math_functions_and_drops_markdown_markers() {
        let raw = r#"Die <mark>Kettenregel</mark>: $\ln(x^2+1)$ und $\frac{\sin(2x)}{x}$ \big(1 Pkt.\big) *(1 Pkt.)* `code`"#;
        let snippet = clean_snippet_text(raw);
        assert!(snippet.contains("<mark>Kettenregel</mark>"));
        assert!(snippet.contains("ln(x^2+1)"), "got: {snippet}");
        assert!(snippet.contains("sin(2x)/x"), "got: {snippet}");
        assert!(snippet.contains("(1 Pkt.)"), "got: {snippet}");
        assert!(!snippet.contains('*'), "got: {snippet}");
        assert!(!snippet.contains('`'), "got: {snippet}");
        assert!(!snippet.contains('\\'), "got: {snippet}");
        assert!(!snippet.contains('{'), "got: {snippet}");
        assert!(!snippet.contains('}'), "got: {snippet}");
    }

    #[test]
    fn fuzzy_query_uses_auto_fuzziness_and_filters() {
        let q = OpenSearchClient::build_search_query(
            "Mitohondrien",
            Some("chapter"),
            Some("biologie"),
            20,
            0,
        );
        assert_eq!(
            q["query"]["bool"]["must"][0]["multi_match"]["fuzziness"],
            "AUTO"
        );
        assert_eq!(q["query"]["bool"]["filter"][0]["term"]["kind"], "chapter");
        assert_eq!(
            q["query"]["bool"]["filter"][1]["term"]["subject_slug"],
            "biologie"
        );
        assert_eq!(q["highlight"]["encoder"], "html");
    }

    #[tokio::test]
    async fn bulk_index_and_search_against_mock_opensearch() {
        let captured_bulk: Arc<Mutex<String>> = Arc::new(Mutex::new(String::new()));
        let bulk_store = captured_bulk.clone();

        let app = Router::new()
            .route(
                "/passerelle_content",
                head(|| async { StatusCode::NOT_FOUND }).merge(put(|| async {
                    (StatusCode::OK, Json(json!({"acknowledged": true})))
                })),
            )
            .route(
                "/passerelle_content/_bulk",
                post(
                    move |State(store): State<Arc<Mutex<String>>>, body: String| async move {
                        *store.lock().unwrap() = body;
                        (
                            StatusCode::OK,
                            Json(json!({ "errors": false, "items": [] })),
                        )
                    },
                ),
            )
            .route(
                "/passerelle_content/_search",
                post(|| async {
                    Json(json!({
                        "hits": {
                            "total": { "value": 1 },
                            "hits": [{
                                "_score": 4.2,
                                "_source": {
                                    "kind": "chapter",
                                    "slug": "01_Zellbiologie_und_Biomembranen",
                                    "subject_slug": "biologie",
                                    "title": "01 Zellbiologie"
                                },
                                "highlight": {
                                    "body": ["<b>unsafe</b> <mark>Mitochondrien</mark> liefern ATP"]
                                }
                            }]
                        }
                    }))
                }),
            )
            .with_state(bulk_store);

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });

        let client = OpenSearchClient::new(OpenSearchConfig {
            url: format!("http://{addr}"),
            username: Some("admin".into()),
            password: Some("pass".into()),
            ca_cert_path: None,
        })
        .unwrap();

        let payload = SyncContentPayload {
            sync_batch_id: uuid::Uuid::new_v4(),
            prune_missing: false,
            subjects: vec![],
            documents: vec![crate::content::DocumentPayload {
                slug: "01_Zellbiologie_und_Biomembranen".into(),
                vault_path: "04_Biologie/01_Zellbiologie_und_Biomembranen.md".into(),
                doc_type: "chapter".into(),
                subject_slug: Some("biologie".into()),
                chapter_number: Some(1),
                title: "01 Zellbiologie".into(),
                bm_gap: Some("sehr hoch".into()),
                estimated_hours: Some(12.0),
                tags: vec!["zelle".into()],
                aliases: vec![],
                frontmatter_json: json!({}),
                body_markdown: "...".into(),
                plain_text: "Mitochondrien liefern ATP".into(),
                toc_json: json!([]),
                outgoing_links: vec![],
                embedded_media: vec![],
                include_in_search: true,
                content_hash: "abc".into(),
                structured_json: json!({
                    "exercises": [{
                        "id": "ex1",
                        "title": "Aufgabe 1",
                        "prompt_md": "Was ist ATP?",
                        "solution_md": "Energiewährung"
                    }]
                }),
            }],
            objectives: vec![],
            probetests: vec![],
            podcasts: vec![crate::content::PodcastPayload {
                slug: "EP01_Test".into(),
                episode_code: "EP01".into(),
                subject_slug: Some("biologie".into()),
                title: "Zelle".into(),
                audio_filename: "EP01_Test.mp3".into(),
                turn_count: 1,
                word_count: 3,
                duration_seconds: Some(120),
                covered_chapters: vec![],
                transcript_json: json!([{ "speaker": "LINA", "text": "Hallo ATP Welt" }]),
            }],
            flashcards: vec![crate::content::FlashcardPayload {
                document_slug: "01_Zellbiologie_und_Biomembranen".into(),
                stable_key: "fc1".into(),
                subject_slug: Some("biologie".into()),
                front_markdown: "Was ist ATP?".into(),
                back_markdown: "Energiewährung".into(),
                sort_order: 1,
            }],
            schedule_weeks: vec![],
            milestone_templates: vec![],
            media_metadata: vec![crate::content::MediaMetadataPayload {
                filename: "Grafik_Bio_Zelle.png".into(),
                media_type: "image".into(),
                category: Some("grafik".into()),
                mime_type: "image/png".into(),
                byte_size: 1234,
                sha256_hex: "0".repeat(64),
                storage_rel_path: "diagrams/Grafik_Bio_Zelle.png".into(),
                subject_slug: Some("biologie".into()),
                title: Some("Bio Zelle".into()),
                duration_seconds: None,
                width_px: Some(800),
                height_px: Some(600),
                linked_doc_slugs: vec![],
            }],
        };

        let indexed = client.bulk_index_curriculum(&payload).await.unwrap();
        // 1 doc + 1 exercise + 1 transcript turn + 1 diagram + 1 flashcard = 5
        assert_eq!(indexed, 5);
        let ndjson = captured_bulk.lock().unwrap().clone();
        assert!(ndjson.contains("Mitochondrien liefern ATP"));
        assert!(ndjson.contains("Hallo ATP Welt"));
        assert!(ndjson.contains("Grafik_Bio_Zelle.png"));

        let (total, hits) = client
            .search("Mitohondrien", Some("chapter"), Some("biologie"), 10, 0)
            .await
            .unwrap();
        assert_eq!(total, 1);
        assert_eq!(hits[0].slug, "01_Zellbiologie_und_Biomembranen");
        assert!(hits[0].snippet.contains("<mark>Mitochondrien</mark>"));
        assert!(!hits[0].snippet.contains("<b>"));
    }
}
