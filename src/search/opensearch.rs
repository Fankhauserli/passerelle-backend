use crate::content::SyncContentPayload;
use anyhow::{anyhow, Context, Result};
use reqwest::Certificate;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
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
    /// For collapsed transcript results: number of matching turns in this episode.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group_count: Option<usize>,
}

/// Aggregated counts for search filter chips. `kinds` ignores the active kind filter
/// (but respects the subject filter) so the UI can always offer every matching type.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct SearchFacets {
    #[serde(default)]
    pub kinds: BTreeMap<String, usize>,
    #[serde(default)]
    pub subjects: BTreeMap<String, usize>,
}

impl SearchFacets {
    pub fn is_empty(&self) -> bool {
        self.kinds.is_empty() && self.subjects.is_empty()
    }
}

/// Result of `OpenSearchClient::search`.
///
/// `total` is the number of raw matching documents reported by OpenSearch after the
/// active filters (each transcript turn counts individually). `hits` is the collapsed
/// page: transcript turns sharing an episode slug are merged into one row.
#[derive(Debug, Clone, Default)]
pub struct SearchOutcome {
    pub total: usize,
    pub facets: SearchFacets,
    pub hits: Vec<SearchHit>,
}

#[derive(Clone)]
pub struct OpenSearchConfig {
    pub url: String,
    pub username: Option<String>,
    pub password: Option<String>,
    pub ca_cert_path: Option<String>,
}

impl std::fmt::Debug for OpenSearchConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OpenSearchConfig")
            .field("url", &self.url)
            .field("username", &self.username)
            .field("password", &"<redacted>")
            .field("ca_cert_path", &self.ca_cert_path)
            .finish()
    }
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
            // Never include raw OpenSearch response bodies in errors/logs.
            return Err(anyhow!("OpenSearch index creation failed ({status})"));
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
                // Never include raw OpenSearch response bodies in errors/logs.
                return Err(anyhow!("OpenSearch bulk failed ({status})"));
            }

            let body: Value = resp.json().await.unwrap_or_else(|_| json!({}));
            if body.get("errors").and_then(Value::as_bool) == Some(true) {
                tracing::warn!("OpenSearch bulk indexing reported partial item errors");
            }
        }

        Ok(count)
    }

    /// Build the typo-tolerant fuzzy German OpenSearch query body.
    ///
    /// Relevance strategy:
    /// - recall: `multi_match` on title^4/tags^2/body with `fuzziness: AUTO` and
    ///   `prefix_length: 2` (typos still match, but `Kettenregel` can no longer fuzzy-match
    ///   `Knotenregel` across the first two letters), requiring at least ~70% of query terms
    ///   (`minimum_should_match`) so multi-word queries prefer documents matching more terms;
    /// - precision boosts: exact title/body phrases (`match_phrase`), exact (non-fuzzy) term
    ///   matches in title/tags, and an all-terms `multi_match` for multi-word queries;
    /// - mild kind preference via `function_score` (chapters/probetests > podcasts > diagrams
    ///   > exercises/transcripts/flashcards) while keeping transcripts discoverable;
    /// - filters: `subject_slug` is a regular filter; `kind` is a `post_filter` so the
    ///   `kinds` aggregation always counts every matching kind for the subject;
    /// - highlight: up to 2 body fragments of 150 chars, HTML-encoded `<mark>` tags.
    pub fn build_search_query(
        raw_q: &str,
        kind: Option<&str>,
        subject: Option<&str>,
        limit: i64,
        offset: i64,
    ) -> Value {
        Self::build_search_query_with_min(
            raw_q,
            kind,
            subject,
            limit,
            offset,
            min_terms_to_match(raw_q),
        )
    }

    /// Build the query body with an explicit `minimum_should_match` clause (used to relax
    /// multi-word queries to OR semantics when the strict pass finds no documents).
    fn build_search_query_with_min(
        raw_q: &str,
        kind: Option<&str>,
        subject: Option<&str>,
        limit: i64,
        offset: i64,
        min_terms: usize,
    ) -> Value {
        let mut filters = Vec::new();
        if let Some(s) = subject.filter(|s| !s.is_empty()) {
            filters.push(json!({ "term": { "subject_slug": s } }));
        }
        let post_filter = kind
            .filter(|s| !s.is_empty())
            .map(|k| json!({ "term": { "kind": k } }));

        let term_count = query_term_count(raw_q);
        let mut should = vec![
            json!({ "match_phrase": { "title": { "query": raw_q, "boost": 8.0 } } }),
            json!({ "match_phrase": { "body": { "query": raw_q, "boost": 3.0 } } }),
            json!({
                "match": {
                    "title": { "query": raw_q, "fuzziness": 0, "operator": "and", "boost": 6.0 }
                }
            }),
            json!({
                "match": {
                    "tags": { "query": raw_q, "fuzziness": 0, "operator": "and", "boost": 3.0 }
                }
            }),
        ];
        if term_count > 1 {
            // Reward documents that contain every query term (not just the required majority).
            should.push(json!({
                "multi_match": {
                    "query": raw_q,
                    "fields": ["title^4", "tags^2", "body"],
                    "fuzziness": "AUTO",
                    "prefix_length": 2,
                    "operator": "and",
                    "boost": 5.0
                }
            }));
        }

        let bool_query = json!({
            "bool": {
                "must": [{
                    "multi_match": {
                        "query": raw_q,
                        "fields": ["title^4", "tags^2", "body"],
                        "fuzziness": "AUTO",
                        "prefix_length": 2,
                        "operator": "or",
                        "minimum_should_match": min_terms.max(1)
                    }
                }],
                "should": should,
                "filter": filters
            }
        });

        let mut body = json!({
            "from": offset.max(0),
            "size": limit.clamp(1, 100),
            "track_total_hits": true,
            "query": {
                "function_score": {
                    "query": bool_query,
                    "functions": [
                        // Catch-all base weight keeps `sum` + `multiply` at 1.0x for the
                        // unboosted kinds (exercise/transcript/flashcard/note) instead of 0.
                        { "weight": 1.0 },
                        {
                            "filter": { "terms": { "kind": ["chapter", "probetest"] } },
                            "weight": 0.3
                        },
                        {
                            "filter": { "term": { "kind": "podcast" } },
                            "weight": 0.2
                        },
                        {
                            "filter": { "term": { "kind": "diagram" } },
                            "weight": 0.05
                        }
                    ],
                    "score_mode": "sum",
                    "boost_mode": "multiply"
                }
            },
            "aggs": {
                "kinds": { "terms": { "field": "kind", "size": 12 } },
                "subjects": { "terms": { "field": "subject_slug", "size": 12 } }
            },
            "highlight": {
                "encoder": "html",
                "pre_tags": ["<mark>"],
                "post_tags": ["</mark>"],
                "fields": {
                    "body": { "fragment_size": 150, "number_of_fragments": 2 },
                    "title": { "number_of_fragments": 0 }
                }
            }
        });
        if let Some(pf) = post_filter {
            body["post_filter"] = pf;
        }
        body
    }

    async fn execute_search(&self, url: &str, body: &Value) -> Result<Value> {
        let resp = self
            .apply_auth(self.http.post(url))
            .json(body)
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
        resp.json().await.context("invalid OpenSearch JSON")
    }

    /// Execute a fuzzy search and return `SearchOutcome { total, facets, hits }`.
    ///
    /// Transcript documents are indexed per turn and share an episode slug/title; duplicate
    /// transcript hits for the same episode are collapsed into one result carrying
    /// `group_count = Some(N)` when N > 1. Raw hits are over-fetched (bounded to 500) so
    /// collapsing still fills the requested page; `offset`/`limit` apply after collapsing.
    /// `total` is OpenSearch's raw matching-document count after filters (transcript turns
    /// count individually), while `facets` comes from aggregations that ignore the kind
    /// `post_filter` but respect the subject filter. Multi-word queries whose strict
    /// `minimum_should_match` pass finds nothing are retried once with OR semantics.
    pub async fn search(
        &self,
        raw_q: &str,
        kind: Option<&str>,
        subject: Option<&str>,
        limit: i64,
        offset: i64,
    ) -> Result<SearchOutcome> {
        let url = format!("{}/{}/_search", self.base_url, self.index);
        let page_limit = limit.clamp(1, 100) as usize;
        let offset = offset.max(0) as usize;
        let term_count = query_term_count(raw_q);

        // The shared curriculum index is small (~3k docs); scanning at most 500 raw hits in
        // 100-hit pages is bounded, while giving collapsed transcript results room to fill a page.
        const RAW_PAGE_SIZE: i64 = 100;
        const MAX_RAW_HITS: usize = 500;

        let mut raw_hits: Vec<SearchHit> = Vec::new();
        let mut raw_offset: i64 = 0;
        let mut raw_total: usize = 0;
        let mut facets = SearchFacets::default();
        let mut relaxed = false;

        loop {
            let min_terms = if relaxed {
                1
            } else {
                min_terms_to_match(raw_q)
            };
            let body = Self::build_search_query_with_min(
                raw_q,
                kind,
                subject,
                RAW_PAGE_SIZE,
                raw_offset,
                min_terms,
            );
            let json = self.execute_search(&url, &body).await?;
            let page_total = parse_total(&json);
            if raw_offset == 0 {
                raw_total = page_total;
                facets = parse_search_facets(&json);
            }
            let page_hits = json
                .pointer("/hits/hits")
                .and_then(Value::as_array)
                .map(Vec::as_slice)
                .unwrap_or(&[]);

            // Strict multi-term pass found nothing: retry once with OR semantics (min 1 term).
            if raw_offset == 0
                && page_hits.is_empty()
                && page_total == 0
                && !relaxed
                && term_count > 1
            {
                relaxed = true;
                continue;
            }

            for h in page_hits {
                let src = match h.get("_source") {
                    Some(s) => s,
                    None => continue,
                };
                let kind = src.get("kind").and_then(Value::as_str).unwrap_or("chapter");
                let raw_title = src.get("title").and_then(Value::as_str).unwrap_or("");
                let title = clean_result_title_for_kind(kind, raw_title);
                let body_fragments = highlight_fragments(h, "body");
                let title_fragment = highlight_fragments(h, "title")
                    .into_iter()
                    .next()
                    .map(|fragment| clean_result_title_for_kind(kind, &fragment));
                let source_body = src.get("body").and_then(Value::as_str).unwrap_or("");
                let snippet =
                    build_highlight_snippet(&body_fragments, title_fragment, source_body, &title);
                raw_hits.push(SearchHit {
                    kind: kind.to_string(),
                    slug: src
                        .get("slug")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string(),
                    title,
                    subject_slug: src
                        .get("subject_slug")
                        .and_then(Value::as_str)
                        .map(String::from),
                    snippet,
                    rank: h.get("_score").and_then(Value::as_f64).unwrap_or(0.0),
                    group_count: None,
                });
            }

            let page_len = page_hits.len();
            raw_offset += page_len as i64;
            let page_exhausted = page_len < RAW_PAGE_SIZE as usize;
            if page_len == 0
                || page_exhausted
                || raw_hits.len() >= MAX_RAW_HITS
                || raw_hits.len() >= raw_total
                || raw_offset >= raw_total as i64
                || raw_offset >= MAX_RAW_HITS as i64
            {
                break;
            }
            if collapse_transcript_hits(raw_hits.clone()).len() >= offset + page_limit {
                break;
            }
        }

        let collapsed = collapse_transcript_hits(raw_hits);
        let page = collapsed
            .into_iter()
            .skip(offset)
            .take(page_limit)
            .collect::<Vec<_>>();
        Ok(SearchOutcome {
            total: raw_total,
            facets,
            hits: page,
        })
    }
}

/// Number of whitespace-separated query terms.
fn query_term_count(raw_q: &str) -> usize {
    raw_q.split_whitespace().filter(|t| !t.is_empty()).count()
}

/// Strict-pass `minimum_should_match`: all terms for single/two/three-term queries
/// (70% rounded up), then ~70% for longer queries. A single term always requires 1 match.
pub fn min_terms_to_match(raw_q: &str) -> usize {
    let n = query_term_count(raw_q);
    if n <= 1 {
        1
    } else {
        (n * 7).div_ceil(10)
    }
}

fn parse_total(json: &Value) -> usize {
    match json.pointer("/hits/total") {
        Some(Value::Object(o)) => o.get("value").and_then(Value::as_u64).unwrap_or(0) as usize,
        Some(Value::Number(n)) => n.as_u64().unwrap_or(0) as usize,
        _ => 0,
    }
}

/// Parse `aggregations.kinds.buckets` and `aggregations.subjects.buckets`. Missing
/// aggregations (e.g. older mocks/responses) yield an empty `SearchFacets`.
pub fn parse_search_facets(json: &Value) -> SearchFacets {
    fn buckets(json: &Value, name: &str) -> BTreeMap<String, usize> {
        let mut out = BTreeMap::new();
        let path = format!("/aggregations/{name}/buckets");
        if let Some(arr) = json.pointer(&path).and_then(Value::as_array) {
            for bucket in arr {
                if let Some(key) = bucket.get("key").and_then(Value::as_str) {
                    let count =
                        bucket.get("doc_count").and_then(Value::as_u64).unwrap_or(0) as usize;
                    out.insert(key.to_string(), count);
                }
            }
        }
        out
    }
    SearchFacets {
        kinds: buckets(json, "kinds"),
        subjects: buckets(json, "subjects"),
    }
}

fn highlight_fragments(hit: &Value, field: &str) -> Vec<String> {
    hit.pointer(&format!("/highlight/{field}"))
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .filter(|s| !s.trim().is_empty())
                .take(2)
                .map(String::from)
                .collect()
        })
        .unwrap_or_default()
}

fn strip_mark_tags(input: &str) -> String {
    input
        .replace("<mark>", "")
        .replace("</mark>", "")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn normalize_for_compare(input: &str) -> String {
    input
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}

fn truncate_snippet_preview(input: &str, max_chars: usize) -> String {
    let cleaned = clean_snippet_text(input);
    if cleaned.chars().count() <= max_chars {
        return cleaned;
    }
    let mut out: String = cleaned.chars().take(max_chars).collect();
    if let Some(idx) = out.rfind(' ') {
        if idx > max_chars / 2 {
            out.truncate(idx);
        }
    }
    let trimmed = out.trim_end_matches(|c: char| {
        c.is_whitespace() || matches!(c, ',' | ';' | ':' | '-' | '–' | '(')
    });
    format!("{trimmed}…")
}

/// Build a sanitized snippet from highlight fragments, avoiding rows whose snippet merely
/// repeats the title. Up to two body fragments are joined with `" … "`; when no usable body
/// highlight exists, a non-duplicate title highlight is used, otherwise a short preview of
/// the source body.
pub fn build_highlight_snippet(
    body_fragments: &[String],
    title_fragment: Option<String>,
    source_body: &str,
    cleaned_title: &str,
) -> String {
    let title_key = normalize_for_compare(cleaned_title);

    // 1. Body highlights (up to 2 distinct fragments joined for richer context).
    let mut cleaned_body: Vec<String> = Vec::new();
    for fragment in body_fragments.iter().take(2) {
        let cleaned = clean_snippet_text(fragment);
        if !cleaned.trim().is_empty() && !cleaned_body.contains(&cleaned) {
            cleaned_body.push(cleaned);
        }
    }
    if !cleaned_body.is_empty() {
        let candidate = sanitize_highlight_snippet(&cleaned_body.join(" … "));
        let plain_key = normalize_for_compare(&strip_mark_tags(&candidate));
        if title_key.is_empty() || plain_key != title_key {
            return candidate;
        }
    }

    // 2. Title highlight, unless it is just the full title repeated verbatim.
    if let Some(fragment) = title_fragment {
        let candidate = sanitize_highlight_snippet(&clean_snippet_text(&fragment));
        let plain_key = normalize_for_compare(&strip_mark_tags(&candidate));
        if !candidate.trim().is_empty() && (title_key.is_empty() || plain_key != title_key) {
            return candidate;
        }
    }

    // 3. Fallback: beginning of the document body.
    if !source_body.trim().is_empty() {
        let preview = truncate_snippet_preview(source_body, 220);
        if !preview.trim().is_empty() && normalize_for_compare(&preview) != title_key {
            return sanitize_highlight_snippet(&preview);
        }
    }

    String::new()
}

/// Collapse duplicate transcript hits for the same episode into a single result.
///
/// Transcript documents are indexed once per turn and all share the episode slug; without
/// collapsing, one episode can crowd a result page with near-identical rows. Only `kind ==
/// "transcript"` hits are merged: chapters, exercises, and flashcards intentionally share
/// their document slug and must remain separate results. When more than one turn of an
/// episode matched, the merged hit carries `group_count = Some(N)` so clients can render
/// "N Textstellen" without baking UI copy into the snippet.
pub fn collapse_transcript_hits(hits: Vec<SearchHit>) -> Vec<SearchHit> {
    let mut counts: HashMap<String, usize> = HashMap::new();
    for h in &hits {
        if h.kind == "transcript" {
            *counts.entry(h.slug.clone()).or_insert(0) += 1;
        }
    }

    let mut seen_episodes: HashSet<String> = HashSet::new();
    let mut out = Vec::with_capacity(hits.len());
    for mut h in hits {
        if h.kind == "transcript" {
            let count = counts.get(&h.slug).copied().unwrap_or(1);
            if !seen_episodes.insert(h.slug.clone()) {
                continue;
            }
            if count > 1 {
                h.group_count = Some(count);
            }
        }
        out.push(h);
    }
    out
}

/// Clean Markdown formatting from a search result title for plain-text display.
///
/// Strips paired emphasis markers (`**`, `__`, `*`, `_`), inline-code backticks, leading
/// blockquote markers, any leftover `**`, and collapses whitespace. Underscores inside words
/// (`CO_2`, `snake_case`) are preserved; only paired emphasis or delimiters at word boundaries
/// are removed. The result is plain text (the frontend renders it as text, never HTML).
pub fn clean_result_title(input: &str) -> String {
    static BLOCKQUOTE_RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    static BOLD_STAR_RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    static BOLD_UNDER_RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    static ITALIC_STAR_RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    static ITALIC_UNDER_RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();

    let blockquote_re = BLOCKQUOTE_RE
        .get_or_init(|| regex::Regex::new(r"(?m)^[ \t]*>+[ \t]*").expect("blockquote re"));
    let bold_star_re = BOLD_STAR_RE.get_or_init(|| {
        regex::Regex::new(r"\*\*([^\s*](?:[^*]*?[^\s*])?)\*\*").expect("bold star re")
    });
    let bold_under_re = BOLD_UNDER_RE.get_or_init(|| {
        regex::Regex::new(r"\b__([^\s_](?:[\s\S]*?[^\s_])?)__\b").expect("bold under re")
    });
    let italic_star_re = ITALIC_STAR_RE.get_or_init(|| {
        regex::Regex::new(r"\*([^\s*](?:[^*]*?[^\s*])?)\*").expect("italic star re")
    });
    let italic_under_re = ITALIC_UNDER_RE.get_or_init(|| {
        regex::Regex::new(r"\b_([^\s_](?:[^_]*?[^\s_])?)_\b").expect("italic under re")
    });

    let s = blockquote_re.replace_all(input, "");
    let s = s.replace('`', "");
    let s = bold_star_re.replace_all(&s, "$1");
    let s = bold_under_re.replace_all(&s, "$1");
    let s = italic_star_re.replace_all(&s, "$1");
    let s = italic_under_re.replace_all(&s, "$1");
    let s = s
        .replace("**", "")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    strip_redundant_episode_prefix(&s)
}

/// Strip only unmistakable redundant episode labels (`Podcast EP08:`,
/// `EP08 — Podcast EP08:`) so they are removed even for callers without kind context.
fn strip_redundant_episode_prefix(input: &str) -> String {
    static PREFIX_RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let re = PREFIX_RE.get_or_init(|| {
        regex::Regex::new(
            r"(?i)^(?:Podcast\s+EP\d{2}|EP\d{2}\s*[-–—]?\s*Podcast\s+EP\d{2})\s*[:–—\-]*\s*",
        )
        .expect("redundant episode prefix re")
    });
    let mut current = input.trim().to_string();
    while re.is_match(&current) {
        let next = re.replace(&current, "").trim().to_string();
        if next == current {
            break;
        }
        current = next;
    }
    if current.is_empty() {
        input.trim().to_string()
    } else {
        current
    }
}

/// Clean a podcast/transcript title for search display.
///
/// Mirrors the frontend `cleanPodcastTitle` helper: removes `.mp3` suffixes and underscores,
/// strips redundant leading episode labels such as `Podcast EP08:`, `EP08 — Podcast EP08:`,
/// `EP08 – Podcast EP08:` (repeatedly, to guard duplicate prefixes), leading two-digit chapter
/// markers, and redundant subject prefixes while preserving speaker suffixes like `(ALEX)`.
pub fn clean_podcast_result_title(input: &str) -> String {
    static EP_PREFIX_RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    static LEADING_NUM_RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    static SUBJECT_PREFIX_RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();

    let trimmed = input.trim();
    let without_mp3 = if trimmed
        .get(trimmed.len().saturating_sub(4)..)
        .is_some_and(|suffix| suffix.eq_ignore_ascii_case(".mp3"))
    {
        &trimmed[..trimmed.len() - 4]
    } else {
        trimmed
    };
    let mut body = without_mp3
        .replace('_', " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");

    let ep_prefix_re = EP_PREFIX_RE.get_or_init(|| {
        regex::Regex::new(
            r"(?i)^(?:Podcast\s+EP\d{2}|EP\d{2}(?:\s*[-–—]\s*Podcast\s+EP\d{2})?)\s*[:–—\-]*\s*",
        )
        .expect("episode prefix re")
    });
    while ep_prefix_re.is_match(&body) {
        let next = ep_prefix_re.replace(&body, "").trim().to_string();
        if next == body {
            break;
        }
        body = next;
    }

    let leading_num_re =
        LEADING_NUM_RE.get_or_init(|| regex::Regex::new(r"^\d{2}\s+").expect("leading num re"));
    body = leading_num_re.replace(&body, "").trim().to_string();

    let subject_prefix_re = SUBJECT_PREFIX_RE.get_or_init(|| {
        regex::Regex::new(
            r"(?i)^(?:Mathematik|Physik|Chemie|Biologie|Geschichte|Geografie|Deutsch|Englisch)(?:\s+und\s+(?:Mathematik|Physik|Chemie|Biologie|Geschichte|Geografie|Deutsch|Englisch))?[\s:–—\-]+",
        )
        .expect("subject prefix re")
    });
    let without_subject = subject_prefix_re.replace(&body, "").trim().to_string();
    if without_subject.chars().count() >= 6 {
        body = without_subject;
    }

    if body.is_empty() {
        input.trim().to_string()
    } else {
        body
    }
}

/// Clean a search result title according to its document kind.
///
/// All kinds get Markdown cleanup via [`clean_result_title`]; podcast and transcript titles
/// additionally drop raw episode prefixes (`Podcast EP08:`, `EP08 — Podcast EP08: …`) so
/// search and the CommandPalette never show duplicate episode labels.
pub fn clean_result_title_for_kind(kind: &str, input: &str) -> String {
    let cleaned = clean_result_title(input);
    if matches!(kind, "podcast" | "transcript") {
        clean_podcast_result_title(&cleaned)
    } else {
        cleaned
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

fn push_html_escaped_char(out: &mut String, ch: char) {
    match ch {
        '<' => out.push_str("&lt;"),
        '>' => out.push_str("&gt;"),
        '"' => out.push_str("&quot;"),
        '\'' => out.push_str("&#x27;"),
        '&' => out.push_str("&amp;"),
        _ => out.push(ch),
    }
}

/// Parse an HTML numeric character reference (`&#47;`, `&#x2F;`) at the start of `input`.
/// Returns the decoded character and the number of bytes consumed. Control characters and
/// invalid/surrogate code points are rejected so they stay escaped as literal text.
fn parse_numeric_html_entity(input: &str) -> Option<(char, usize)> {
    let rest = input.strip_prefix("&#")?;
    let (radix, digits_src, prefix_len) =
        if let Some(hex) = rest.strip_prefix('x').or_else(|| rest.strip_prefix('X')) {
            (16u32, hex, 3usize)
        } else {
            (10u32, rest, 2usize)
        };
    let max_digits = if radix == 16 { 6 } else { 7 };
    let digits_len = digits_src
        .bytes()
        .take(max_digits + 1)
        .take_while(|b| {
            if radix == 16 {
                b.is_ascii_hexdigit()
            } else {
                b.is_ascii_digit()
            }
        })
        .count();
    if digits_len == 0 || digits_len > max_digits {
        return None;
    }
    if digits_src.as_bytes().get(digits_len) != Some(&b';') {
        return None;
    }
    let code = u32::from_str_radix(&digits_src[..digits_len], radix).ok()?;
    let ch = char::from_u32(code)?;
    if ch.is_control() {
        return None;
    }
    Some((ch, prefix_len + digits_len + 1))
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
            continue;
        }
        if let Some(after) = rest.strip_prefix("</mark>") {
            escaped.push_str("</mark>");
            rest = after;
            continue;
        }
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
                } else if let Some((decoded, consumed)) = parse_numeric_html_entity(rest) {
                    // OpenSearch/Lucene encodes `/` as `&#x2F;`; decode safe numeric entities
                    // to characters (re-escaping HTML-special ones) so they never leak as
                    // double-encoded text like `&amp;#x2F;`.
                    push_html_escaped_char(&mut escaped, decoded);
                    rest = &rest[consumed..];
                    continue;
                } else {
                    escaped.push_str("&amp;");
                }
            }
            _ => escaped.push(ch),
        }
        rest = &rest[ch.len_utf8()..];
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
    fn debug_redacts_password_and_keeps_non_secret_metadata() {
        let cfg = OpenSearchConfig {
            url: "https://opensearch.example.test:9200".into(),
            username: Some("passerelle".into()),
            password: Some("opensearch-super-secret-password".into()),
            ca_cert_path: Some("/etc/ssl/ca.pem".into()),
        };
        let debug = format!("{cfg:?}");
        assert!(!debug.contains("opensearch-super-secret-password"));
        assert!(debug.contains("<redacted>"));
        assert!(debug.contains("OpenSearchConfig"));
        assert!(debug.contains("https://opensearch.example.test:9200"));
        assert!(debug.contains("passerelle"));
        assert!(debug.contains("/etc/ssl/ca.pem"));
    }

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
    fn sanitize_highlight_decodes_numeric_entities_without_leaking() {
        // Actual live fixture snippet: OpenSearch HTML-encodes `/` as `&#x2F;`.
        let fixture = "Produkt-, Quotienten- und <mark>Kettenregel</mark>), Ableitungen von e^x, ln(x), sin(x), cos(x), die komplette Kurvendiskussion, Tangenten&#x2F;Normalen, Extremwertaufgaben";
        let clean = sanitize_highlight_snippet(fixture);
        assert!(clean.contains("Tangenten/Normalen"), "got: {clean}");
        assert!(!clean.contains("&#x2F;"), "got: {clean}");
        assert!(!clean.contains("&amp;#x2F;"), "got: {clean}");
        assert!(clean.contains("<mark>Kettenregel</mark>"));

        // Decimal and hex forms, apostrophes, and existing named entities stay valid.
        assert_eq!(
            sanitize_highlight_snippet("Tangenten&#47;Normalen"),
            "Tangenten/Normalen"
        );
        assert_eq!(
            sanitize_highlight_snippet("Atmung &amp; Photosynthese &lt; 500 m"),
            "Atmung &amp; Photosynthese &lt; 500 m"
        );
        assert_eq!(
            sanitize_highlight_snippet("f&#x27;(x) und 3&#39;"),
            "f&#x27;(x) und 3&#39;"
        );
        assert_eq!(sanitize_highlight_snippet("f&#039;(x)"), "f&#x27;(x)");

        // Numeric entities cannot smuggle markup into the output.
        let dangerous = sanitize_highlight_snippet(
            "&#x3C;script&#x3E;alert(1)&#x3C;/script&#x3E; <mark>sicher</mark>",
        );
        assert!(dangerous.contains("&lt;script&gt;"));
        assert!(!dangerous.contains("<script"));
        assert!(dangerous.contains("<mark>sicher</mark>"));
        let img = sanitize_highlight_snippet("&#x3C;img src=x onerror=alert(1)&#x3E;");
        assert!(!img.contains("<img"));
        assert!(img.contains("&lt;img"));

        // Legacy double-encoded input is only decoded once; malformed entities stay literal text.
        assert_eq!(sanitize_highlight_snippet("&amp;#x2F;"), "&amp;#x2F;");
        assert_eq!(
            sanitize_highlight_snippet("&#xZZ; &#x2F"),
            "&amp;#xZZ; &amp;#x2F"
        );
        assert_eq!(sanitize_highlight_snippet("&#0;"), "&amp;#0;");

        // End-to-end highlight builder pipeline keeps the decoded slash.
        let snippet = build_highlight_snippet(
            &[
                "Produkt-, Quotienten- und <mark>Kettenregel</mark>), Tangenten&#x2F;Normalen"
                    .to_string(),
            ],
            None,
            "",
            "Kettenregel",
        );
        assert!(snippet.contains("Tangenten/Normalen"), "got: {snippet}");
        assert!(!snippet.contains("&#x2F;"), "got: {snippet}");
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
    fn clean_result_title_strips_markdown_and_preserves_underscores() {
        assert_eq!(clean_result_title("**fett**"), "fett");
        assert_eq!(clean_result_title("*kursiv*"), "kursiv");
        assert_eq!(clean_result_title("`code`"), "code");
        assert_eq!(
            clean_result_title("__fett__ und _kursiv_"),
            "fett und kursiv"
        );
        assert_eq!(clean_result_title("CO_2 und H_2O"), "CO_2 und H_2O");
        assert_eq!(clean_result_title("snake_case_name"), "snake_case_name");
        assert_eq!(
            clean_result_title(
                "**Auf welchen physikalischen Erhaltungssätzen beruhen die beiden Kirchhoffschen Regeln?**"
            ),
            "Auf welchen physikalischen Erhaltungssätzen beruhen die beiden Kirchhoffschen Regeln?"
        );
        assert_eq!(
            clean_result_title("> Zitat   mit\nZeilen"),
            "Zitat mit Zeilen"
        );
        assert_eq!(clean_result_title("**unclosed"), "unclosed");
        // Titles are plain text; the helper does not generate or escape HTML markup.
        assert_eq!(clean_result_title("<b>fett</b> **x**"), "<b>fett</b> x");
        assert!(!clean_result_title("**x** `y`").contains('<'));
    }

    #[test]
    fn clean_result_title_for_kind_strips_podcast_and_transcript_prefixes() {
        // Actual live fixture strings.
        assert_eq!(
            clean_result_title_for_kind(
                "podcast",
                "Podcast EP08: Intuition hinter Ableiten, Kurvendiskussion, Optimierung & Integral"
            ),
            "Intuition hinter Ableiten, Kurvendiskussion, Optimierung & Integral"
        );
        assert_eq!(
            clean_result_title_for_kind(
                "transcript",
                "EP08 — Podcast EP08: Intuition hinter Ableiten, Kurvendiskussion, Optimierung & Integral (ALEX)"
            ),
            "Intuition hinter Ableiten, Kurvendiskussion, Optimierung & Integral (ALEX)"
        );
        assert_eq!(
            clean_result_title_for_kind(
                "transcript",
                "EP01 — Podcast EP01: Zelle, Osmose, Enzyme, Zellatmung & Photosynthese (ALEX)"
            ),
            "Zelle, Osmose, Enzyme, Zellatmung & Photosynthese (ALEX)"
        );
        assert_eq!(
            clean_result_title_for_kind(
                "podcast",
                "Podcast EP07: Schwerpunkt Sommer 2027: China (+ Winter 2027 USA)"
            ),
            "Schwerpunkt Sommer 2027: China (+ Winter 2027 USA)"
        );
        assert_eq!(
            clean_result_title_for_kind(
                "podcast",
                "Podcast EP20: Kapitel 4: Schweizer Geschichte 1848 bis heute"
            ),
            "Kapitel 4: Schweizer Geschichte 1848 bis heute"
        );
        assert_eq!(
            clean_result_title_for_kind(
                "podcast",
                "EP08 – Podcast EP08: Analysis – Ableiten & Integrieren"
            ),
            "Analysis – Ableiten & Integrieren"
        );
        assert_eq!(
            clean_result_title_for_kind(
                "podcast",
                "EP01 Podcast EP01: Zelle, Osmose, Enzyme, Zellatmung & Photosynthese"
            ),
            "Zelle, Osmose, Enzyme, Zellatmung & Photosynthese"
        );
        // Markdown is still stripped before podcast prefix cleanup.
        assert_eq!(
            clean_result_title_for_kind("podcast", "Podcast EP08: **Intuition** & `Ableitung`"),
            "Intuition & Ableitung"
        );
        // Redundant subject prefixes match the frontend `cleanPodcastTitle` behavior.
        assert_eq!(
            clean_result_title_for_kind("podcast", "Mathematik: Analysis – Ableiten & Integrieren"),
            "Analysis – Ableiten & Integrieren"
        );
        // Already-clean titles and non-podcast kinds keep their existing behavior.
        assert_eq!(
            clean_result_title_for_kind(
                "podcast",
                "Intuition hinter Ableiten, Kurvendiskussion, Optimierung & Integral"
            ),
            "Intuition hinter Ableiten, Kurvendiskussion, Optimierung & Integral"
        );
        assert_eq!(
            clean_result_title_for_kind("chapter", "**Differentialrechnung** und `Kettenregel`"),
            "Differentialrechnung und Kettenregel"
        );
        assert_eq!(
            clean_result_title_for_kind("flashcard", "Was ist Photosynthese?"),
            "Was ist Photosynthese?"
        );
        assert_eq!(
            clean_result_title_for_kind("chapter", "Kapitel 03: Ableitung"),
            "Kapitel 03: Ableitung"
        );
        // Unmistakable duplicate episode labels are stripped even without a podcast kind.
        assert_eq!(
            clean_result_title("Podcast EP08: Intuition & Integral"),
            "Intuition & Integral"
        );
        assert_eq!(
            clean_result_title("EP08 — Podcast EP08: Intuition (ALEX)"),
            "Intuition (ALEX)"
        );
        assert_eq!(
            clean_result_title("EP01 Podcast EP01: Zelle, Osmose, Enzyme"),
            "Zelle, Osmose, Enzyme"
        );
    }

    #[test]
    fn collapse_transcript_hits_merges_episode_turns_only() {
        fn hit(kind: &str, slug: &str, snippet: &str) -> SearchHit {
            SearchHit {
                kind: kind.into(),
                slug: slug.into(),
                title: format!("{kind} title"),
                subject_slug: None,
                snippet: snippet.into(),
                rank: 1.0,
                group_count: None,
            }
        }

        let collapsed = collapse_transcript_hits(vec![
            hit(
                "transcript",
                "EP01_Test",
                "<mark>Photosynthese</mark> erster Treffer",
            ),
            hit(
                "chapter",
                "01_Zelle",
                "<mark>Photosynthese</mark> im Kapitel",
            ),
            hit("transcript", "EP02_Test", ""),
            hit(
                "transcript",
                "EP01_Test",
                "<mark>Photosynthese</mark> zweiter Treffer",
            ),
            hit("exercise", "01_Zelle", "Aufgabe"),
            hit(
                "transcript",
                "EP02_Test",
                "<mark>Photosynthese</mark> dritter",
            ),
        ]);

        assert_eq!(collapsed.len(), 4);
        assert_eq!(collapsed[0].kind, "transcript");
        assert_eq!(collapsed[0].slug, "EP01_Test");
        assert_eq!(
            collapsed[0].snippet,
            "<mark>Photosynthese</mark> erster Treffer"
        );
        assert_eq!(collapsed[0].group_count, Some(2));
        assert_eq!(collapsed[1].kind, "chapter");
        assert_eq!(collapsed[1].group_count, None);
        assert_eq!(collapsed[2].kind, "transcript");
        assert_eq!(collapsed[2].slug, "EP02_Test");
        assert_eq!(collapsed[2].snippet, "");
        assert_eq!(collapsed[2].group_count, Some(2));
        assert_eq!(collapsed[3].kind, "exercise");

        let single = collapse_transcript_hits(vec![hit("transcript", "EP03", "nur ein Treffer")]);
        assert_eq!(single.len(), 1);
        assert_eq!(single[0].snippet, "nur ein Treffer");
        assert_eq!(single[0].group_count, None);
    }

    #[test]
    fn fuzzy_query_uses_auto_fuzziness_prefix_and_filters() {
        let q = OpenSearchClient::build_search_query(
            "Mitohondrien",
            Some("chapter"),
            Some("biologie"),
            20,
            0,
        );
        let bool_query = &q["query"]["function_score"]["query"]["bool"];
        let mm = &bool_query["must"][0]["multi_match"];
        assert_eq!(mm["fuzziness"], "AUTO");
        assert_eq!(mm["prefix_length"], 2);
        assert_eq!(mm["operator"], "or");
        // Single-term queries still require one matching term.
        assert_eq!(mm["minimum_should_match"], 1);
        // Kind is a post_filter so aggregations count all kinds for the subject.
        assert!(bool_query["filter"].as_array().unwrap().len() == 1);
        assert_eq!(bool_query["filter"][0]["term"]["subject_slug"], "biologie");
        assert_eq!(q["post_filter"]["term"]["kind"], "chapter");
        assert_eq!(q["highlight"]["encoder"], "html");
        assert_eq!(q["highlight"]["pre_tags"][0], "<mark>");
        assert_eq!(q["highlight"]["post_tags"][0], "</mark>");
        assert_eq!(q["highlight"]["fields"]["body"]["number_of_fragments"], 2);
        assert_eq!(q["highlight"]["fields"]["body"]["fragment_size"], 150);
        assert_eq!(q["aggs"]["kinds"]["terms"]["field"], "kind");
        assert_eq!(q["aggs"]["subjects"]["terms"]["field"], "subject_slug");
        assert_eq!(q["track_total_hits"], true);
    }

    #[test]
    fn query_boosts_exact_phrases_terms_and_kind_preference() {
        let q = OpenSearchClient::build_search_query("Kettenregel", None, None, 20, 0);
        let bool_query = &q["query"]["function_score"]["query"]["bool"];
        let should = bool_query["should"].as_array().unwrap();
        assert_eq!(
            should.len(),
            4,
            "single-term queries skip the all-terms bonus"
        );

        let title_phrase = should
            .iter()
            .find(|c| c.get("match_phrase").and_then(|m| m.get("title")).is_some())
            .expect("title phrase boost");
        assert_eq!(title_phrase["match_phrase"]["title"]["boost"], 8.0);
        assert_eq!(
            title_phrase["match_phrase"]["title"]["query"],
            "Kettenregel"
        );

        let body_phrase = should
            .iter()
            .find(|c| c.get("match_phrase").and_then(|m| m.get("body")).is_some())
            .expect("body phrase boost");
        assert_eq!(body_phrase["match_phrase"]["body"]["boost"], 3.0);

        let title_exact = should
            .iter()
            .find(|c| c.get("match").and_then(|m| m.get("title")).is_some())
            .expect("title exact-term boost");
        assert_eq!(title_exact["match"]["title"]["fuzziness"], 0);
        assert_eq!(title_exact["match"]["title"]["boost"], 6.0);

        let tags_exact = should
            .iter()
            .find(|c| c.get("match").and_then(|m| m.get("tags")).is_some())
            .expect("tags exact-term boost");
        assert_eq!(tags_exact["match"]["tags"]["fuzziness"], 0);
        assert_eq!(tags_exact["match"]["tags"]["boost"], 3.0);

        let functions = q["query"]["function_score"]["functions"]
            .as_array()
            .unwrap();
        // Catch-all base weight prevents unboosted kinds from multiplying to 0.
        assert_eq!(functions.len(), 4);
        assert_eq!(functions[0]["weight"], 1.0);
        assert!(functions[0].get("filter").is_none());
        let chapter_fn = functions
            .iter()
            .find(|f| {
                f["filter"]["terms"]["kind"]
                    .as_array()
                    .map(|k| k.iter().any(|v| v == "chapter") && k.iter().any(|v| v == "probetest"))
                    .unwrap_or(false)
            })
            .expect("chapter/probetest preference");
        assert_eq!(chapter_fn["weight"].as_f64(), Some(0.3));
        let podcast_fn = functions
            .iter()
            .find(|f| f["filter"]["term"]["kind"] == "podcast")
            .expect("podcast preference");
        assert_eq!(podcast_fn["weight"].as_f64(), Some(0.2));
        assert_eq!(q["query"]["function_score"]["score_mode"], "sum");
        assert_eq!(q["query"]["function_score"]["boost_mode"], "multiply");
    }

    #[test]
    fn multi_word_query_requires_majority_and_rewards_all_terms() {
        assert_eq!(min_terms_to_match("Photosynthese"), 1);
        assert_eq!(min_terms_to_match("Kettenregel Ableitung"), 2);
        assert_eq!(min_terms_to_match("Bundesverfassung von 1848"), 3);
        assert_eq!(min_terms_to_match("Satz des Pythagoras im Dreieck"), 4);
        assert_eq!(min_terms_to_match("a b c d"), 3);
        assert_eq!(min_terms_to_match("a b c d e"), 4);

        let q = OpenSearchClient::build_search_query("Bundesverfassung 1848", None, None, 20, 0);
        let bool_query = &q["query"]["function_score"]["query"]["bool"];
        assert_eq!(
            bool_query["must"][0]["multi_match"]["minimum_should_match"],
            2
        );
        let should = bool_query["should"].as_array().unwrap();
        assert_eq!(should.len(), 5);
        let all_terms = should
            .iter()
            .find(|c| c.get("multi_match").is_some())
            .expect("all-terms multi_match bonus");
        assert_eq!(all_terms["multi_match"]["operator"], "and");
        assert_eq!(all_terms["multi_match"]["boost"], 5.0);
        // No kind filter -> no post_filter key.
        assert!(q.get("post_filter").is_none());
    }

    #[test]
    fn parse_search_facets_reads_buckets_and_tolerates_missing_aggs() {
        let json = json!({
            "aggregations": {
                "kinds": { "buckets": [
                    { "key": "chapter", "doc_count": 4 },
                    { "key": "transcript", "doc_count": 101 }
                ]},
                "subjects": { "buckets": [
                    { "key": "biologie", "doc_count": 105 }
                ]}
            }
        });
        let facets = parse_search_facets(&json);
        assert_eq!(facets.kinds.get("chapter"), Some(&4));
        assert_eq!(facets.kinds.get("transcript"), Some(&101));
        assert_eq!(facets.subjects.get("biologie"), Some(&105));
        assert!(!facets.is_empty());

        let empty = parse_search_facets(&json!({ "hits": { "total": { "value": 0 } } }));
        assert!(empty.is_empty());
    }

    #[test]
    fn highlight_snippet_joins_two_fragments_and_cleans_latex() {
        let snippet = build_highlight_snippet(
            &[
                r#"Die <mark>Photosynthese</mark> nutzt $CO_2$ und \alpha"#.to_string(),
                r#"In den <mark>Chloroplasten</mark> läuft $\frac{x}{2}$ ab"#.to_string(),
            ],
            None,
            "Quelltext",
            "Photosynthese",
        );
        assert!(snippet.contains("<mark>Photosynthese</mark>"));
        assert!(snippet.contains(" … "));
        assert!(snippet.contains("<mark>Chloroplasten</mark>"));
        assert!(snippet.contains("x/2"));
        assert!(!snippet.contains('\\'));
        assert!(!snippet.contains('$'));
    }

    #[test]
    fn highlight_snippet_avoids_title_duplicates_and_falls_back_to_body() {
        // Body highlight equals the cleaned title -> fall back to source body preview.
        let dup = build_highlight_snippet(
            &["<mark>Photosynthese</mark>".to_string()],
            None,
            "Die Photosynthese läuft in den Chloroplasten ab und erzeugt Glukose.",
            "Photosynthese",
        );
        assert_eq!(
            dup,
            "Die Photosynthese läuft in den Chloroplasten ab und erzeugt Glukose."
        );

        // Title-only highlight repeating the full title -> body preview, not title.
        let title_dup = build_highlight_snippet(
            &[],
            Some("**Photosynthese**".to_string()),
            "Zellatmung und Gärung im Vergleich.",
            "Photosynthese",
        );
        assert_eq!(title_dup, "Zellatmung und Gärung im Vergleich.");

        // Full-title highlight (OpenSearch returns the whole title field) also falls back.
        let partial = build_highlight_snippet(
            &[],
            Some("Was ist <mark>Photosynthese</mark>?".to_string()),
            "Zellatmung und Gärung im Vergleich.",
            "Was ist Photosynthese?",
        );
        assert_eq!(partial, "Zellatmung und Gärung im Vergleich.");

        // A title highlight that is not the full title is kept (e.g. a title fragment).
        let kept = build_highlight_snippet(
            &[],
            Some("<mark>Photosynthese</mark>".to_string()),
            "Zellatmung und Gärung im Vergleich.",
            "Was ist Photosynthese?",
        );
        assert_eq!(kept, "<mark>Photosynthese</mark>");

        // Source body is truncated to a word boundary.
        let fallback = build_highlight_snippet(
            &[],
            Some("Photosynthese".to_string()),
            &"Wort ".repeat(100),
            "Photosynthese",
        );
        assert!(fallback.ends_with('…'));
        assert!(fallback.chars().count() <= 222);

        // Source body is sanitized as well.
        let unsafe_preview = build_highlight_snippet(
            &[],
            Some("Photosynthese".to_string()),
            "<script>alert(1)</script> Photosynthese im Blatt",
            "Photosynthese",
        );
        assert!(!unsafe_preview.contains("<script>"));
        assert!(unsafe_preview.contains("&lt;script&gt;"));

        // Nothing to show -> empty string instead of repeating the title.
        let empty =
            build_highlight_snippet(&[], Some("Photosynthese".to_string()), "", "Photosynthese");
        assert_eq!(empty, "");
    }

    #[tokio::test]
    async fn index_creation_error_omits_raw_opensearch_response_body() {
        let app = Router::new().route(
            "/passerelle_content",
            head(|| async { StatusCode::NOT_FOUND }).merge(put(|| async {
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "RAW_OPENSEARCH_SECRET_BODY internal-details",
                )
            })),
        );
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });

        let client = OpenSearchClient::new(OpenSearchConfig {
            url: format!("http://{addr}"),
            username: None,
            password: None,
            ca_cert_path: None,
        })
        .unwrap();
        let err = client.ensure_index().await.unwrap_err().to_string();
        assert!(err.contains("500"), "err: {err}");
        assert!(!err.contains("RAW_OPENSEARCH_SECRET_BODY"), "err: {err}");
        assert!(!err.contains("internal-details"), "err: {err}");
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
            force_resync: false,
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

        let outcome = client
            .search("Mitohondrien", Some("chapter"), Some("biologie"), 10, 0)
            .await
            .unwrap();
        assert_eq!(outcome.total, 1);
        assert_eq!(outcome.hits[0].slug, "01_Zellbiologie_und_Biomembranen");
        assert!(outcome.hits[0]
            .snippet
            .contains("<mark>Mitochondrien</mark>"));
        assert!(!outcome.hits[0].snippet.contains("<b>"));
        // The mock returns no aggregations -> facets stay empty (API omits them).
        assert!(outcome.facets.is_empty());
    }

    #[tokio::test]
    async fn search_cleans_titles_joins_fragments_and_collapses_transcript_hits_against_mock() {
        let app = Router::new().route(
            "/passerelle_content/_search",
            post(|| async {
                Json(json!({
                    "hits": {
                        "total": { "value": 3 },
                        "hits": [
                            {
                                "_score": 9.0,
                                "_source": {
                                    "kind": "transcript",
                                    "slug": "EP01_Test",
                                    "subject_slug": "biologie",
                                    "title": "EP01 — Zelle (LINA)"
                                },
                                "highlight": {
                                    "body": [
                                        "<mark>Photosynthese</mark> erster Treffer",
                                        "In den Chloroplasten läuft $\\frac{x}{2}$ ab"
                                    ]
                                }
                            },
                            {
                                "_score": 8.0,
                                "_source": {
                                    "kind": "flashcard",
                                    "slug": "01_Zelle",
                                    "subject_slug": "biologie",
                                    "title": "**Was ist Photosynthese?**"
                                },
                                "highlight": {
                                    "title": ["Was ist <mark>Photosynthese</mark>?"]
                                }
                            },
                            {
                                "_score": 7.0,
                                "_source": {
                                    "kind": "transcript",
                                    "slug": "EP01_Test",
                                    "subject_slug": "biologie",
                                    "title": "EP01 — Zelle (ALEX)"
                                },
                                "highlight": {
                                    "body": ["<mark>Photosynthese</mark> zweiter Treffer"]
                                }
                            }
                        ]
                    }
                }))
            }),
        );

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });

        let client = OpenSearchClient::new(OpenSearchConfig {
            url: format!("http://{addr}"),
            username: None,
            password: None,
            ca_cert_path: None,
        })
        .unwrap();

        let outcome = client
            .search("Photosynthese", None, None, 10, 0)
            .await
            .unwrap();
        // total is OpenSearch's raw matching-document count (2 transcript turns + 1 flashcard).
        assert_eq!(outcome.total, 3);
        assert_eq!(outcome.hits.len(), 2);
        assert_eq!(outcome.hits[0].kind, "transcript");
        assert_eq!(outcome.hits[0].slug, "EP01_Test");
        assert_eq!(outcome.hits[0].group_count, Some(2));
        assert!(outcome.hits[0]
            .snippet
            .contains("<mark>Photosynthese</mark>"));
        assert!(
            outcome.hits[0].snippet.contains(" … "),
            "got: {}",
            outcome.hits[0].snippet
        );
        assert!(outcome.hits[0].snippet.contains("x/2"));
        assert!(!outcome.hits[0].snippet.contains('\\'));
        assert_eq!(outcome.hits[1].kind, "flashcard");
        assert_eq!(outcome.hits[1].title, "Was ist Photosynthese?");
        // Title-only highlight equals the title and no source body exists -> empty snippet.
        assert_eq!(outcome.hits[1].snippet, "");
    }

    #[tokio::test]
    async fn search_cleans_podcast_titles_and_highlight_entities_against_mock() {
        let app = Router::new().route(
            "/passerelle_content/_search",
            post(|| async {
                Json(json!({
                    "hits": {
                        "total": { "value": 4 },
                        "hits": [
                            {
                                "_score": 9.0,
                                "_source": {
                                    "kind": "podcast",
                                    "slug": "EP08_Mathematik_Analysis_Differential_und_Integral",
                                    "subject_slug": "mathematik",
                                    "title": "Podcast EP08: Intuition hinter Ableiten, Kurvendiskussion, Optimierung & Integral",
                                    "body": "Ableitungen und Tangenten/Normalen"
                                },
                                "highlight": {
                                    "body": ["Produkt-, Quotienten- und <mark>Kettenregel</mark>), Tangenten&#x2F;Normalen, Extremwertaufgaben"]
                                }
                            },
                            {
                                "_score": 8.0,
                                "_source": {
                                    "kind": "transcript",
                                    "slug": "EP08_Mathematik_Analysis_Differential_und_Integral",
                                    "subject_slug": "mathematik",
                                    "title": "EP08 — Podcast EP08: Intuition hinter Ableiten, Kurvendiskussion, Optimierung & Integral (ALEX)",
                                    "body": "Die Kettenregel hilft bei Tangenten/Normalen"
                                },
                                "highlight": {
                                    "body": ["Die <mark>Kettenregel</mark> hilft bei Tangenten&#x2F;Normalen"]
                                }
                            },
                            {
                                "_score": 7.0,
                                "_source": {
                                    "kind": "chapter",
                                    "slug": "03_Differentialrechnung_und_Kurvendiskussion",
                                    "subject_slug": "mathematik",
                                    "title": "**Differentialrechnung** und `Kettenregel`",
                                    "body": "Die Kettenregel wird angewendet"
                                },
                                "highlight": {
                                    "body": ["Die <mark>Kettenregel</mark> wird angewendet"]
                                }
                            },
                            {
                                "_score": 6.0,
                                "_source": {
                                    "kind": "transcript",
                                    "slug": "EP02_Biologie_Genetik_DNA_und_Gentechnik",
                                    "subject_slug": "biologie",
                                    "title": "EP02 — Podcast EP02: DNA, Proteinbiosynthese, Meiose, Mendel & CRISPR (LINA)",
                                    "body": "DNA, Proteinbiosynthese, Meiose, Mendel und CRISPR"
                                },
                                "highlight": {
                                    "title": ["EP02 — Podcast EP02: <mark>DNA</mark>, Proteinbiosynthese, Meiose, Mendel &amp; CRISPR (LINA)"]
                                }
                            }
                        ]
                    }
                }))
            }),
        );

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });

        let client = OpenSearchClient::new(OpenSearchConfig {
            url: format!("http://{addr}"),
            username: None,
            password: None,
            ca_cert_path: None,
        })
        .unwrap();

        let outcome = client
            .search("Kettenregel", None, None, 10, 0)
            .await
            .unwrap();
        assert_eq!(outcome.total, 4);
        assert_eq!(outcome.hits.len(), 4);

        assert_eq!(outcome.hits[0].kind, "podcast");
        assert_eq!(
            outcome.hits[0].title,
            "Intuition hinter Ableiten, Kurvendiskussion, Optimierung & Integral"
        );
        assert!(
            outcome.hits[0].snippet.contains("Tangenten/Normalen"),
            "got: {}",
            outcome.hits[0].snippet
        );
        assert!(!outcome.hits[0].snippet.contains("&#x2F;"));
        assert!(!outcome.hits[0].snippet.contains("&amp;#x2F;"));

        assert_eq!(outcome.hits[1].kind, "transcript");
        assert_eq!(
            outcome.hits[1].title,
            "Intuition hinter Ableiten, Kurvendiskussion, Optimierung & Integral (ALEX)"
        );
        assert!(
            outcome.hits[1].snippet.contains("Tangenten/Normalen"),
            "got: {}",
            outcome.hits[1].snippet
        );
        assert!(!outcome.hits[1].snippet.contains("&#x2F;"));

        assert_eq!(outcome.hits[2].kind, "chapter");
        assert_eq!(
            outcome.hits[2].title,
            "Differentialrechnung und Kettenregel"
        );

        // Title-only transcript highlight must not leak the raw episode prefix into the snippet.
        assert_eq!(outcome.hits[3].kind, "transcript");
        assert_eq!(
            outcome.hits[3].title,
            "DNA, Proteinbiosynthese, Meiose, Mendel & CRISPR (LINA)"
        );
        assert!(
            outcome.hits[3].snippet.contains("<mark>DNA</mark>"),
            "got: {}",
            outcome.hits[3].snippet
        );
        assert!(!outcome.hits[3].snippet.contains("Podcast EP02"));
        assert!(!outcome.hits[3].snippet.contains("EP02 —"));
    }

    #[tokio::test]
    async fn search_returns_raw_total_and_facets_with_kind_post_filter() {
        let captured: Arc<Mutex<Vec<Value>>> = Arc::new(Mutex::new(Vec::new()));
        let store = captured.clone();
        let app =
            Router::new()
                .route(
                    "/passerelle_content/_search",
                    post(
                        move |State(store): State<Arc<Mutex<Vec<Value>>>>,
                              Json(body): Json<Value>| async move {
                            store.lock().unwrap().push(body);
                            Json(json!({
                                "hits": {
                                    "total": { "value": 105 },
                                    "hits": [
                                        {
                                            "_score": 12.0,
                                            "_source": {
                                                "kind": "chapter",
                                                "slug": "03_Biologie_Photosynthese",
                                                "subject_slug": "biologie",
                                                "title": "Photosynthese",
                                                "body": "Die Photosynthese in Pflanzen"
                                            },
                                            "highlight": {
                                                "body": ["<mark>Photosynthese</mark> in Pflanzen"]
                                            }
                                        },
                                        {
                                            "_score": 11.0,
                                            "_source": {
                                                "kind": "chapter",
                                                "slug": "02_Zellatmung",
                                                "subject_slug": "biologie",
                                                "title": "Zellatmung",
                                                "body": "Vergleich mit Photosynthese"
                                            },
                                            "highlight": {
                                                "body": ["Vergleich mit <mark>Photosynthese</mark>"]
                                            }
                                        }
                                    ]
                                },
                                "aggregations": {
                                    "kinds": { "buckets": [
                                        { "key": "chapter", "doc_count": 4 },
                                        { "key": "transcript", "doc_count": 70 },
                                        { "key": "exercise", "doc_count": 20 },
                                        { "key": "flashcard", "doc_count": 11 }
                                    ]},
                                    "subjects": { "buckets": [
                                        { "key": "biologie", "doc_count": 105 }
                                    ]}
                                }
                            }))
                        },
                    ),
                )
                .with_state(store);

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });

        let client = OpenSearchClient::new(OpenSearchConfig {
            url: format!("http://{addr}"),
            username: None,
            password: None,
            ca_cert_path: None,
        })
        .unwrap();

        let outcome = client
            .search("Photosynthese", Some("chapter"), Some("biologie"), 10, 0)
            .await
            .unwrap();
        assert_eq!(
            outcome.total, 105,
            "raw total is preserved, not the page length"
        );
        assert_eq!(outcome.hits.len(), 2);
        assert_eq!(outcome.facets.kinds.get("chapter"), Some(&4));
        assert_eq!(outcome.facets.kinds.get("transcript"), Some(&70));
        assert_eq!(outcome.facets.kinds.get("flashcard"), Some(&11));
        assert_eq!(outcome.facets.subjects.get("biologie"), Some(&105));

        let requests = captured.lock().unwrap();
        assert_eq!(requests.len(), 1, "short page stops the over-fetch loop");
        let body = &requests[0];
        assert_eq!(body["post_filter"]["term"]["kind"], "chapter");
        assert_eq!(
            body["query"]["function_score"]["query"]["bool"]["filter"][0]["term"]["subject_slug"],
            "biologie"
        );
        assert_eq!(body["aggs"]["kinds"]["terms"]["field"], "kind");
        assert_eq!(body["aggs"]["subjects"]["terms"]["field"], "subject_slug");
        assert_eq!(body["size"], 100);
    }

    #[tokio::test]
    async fn multi_word_search_relaxes_minimum_should_match_when_strict_pass_is_empty() {
        let captured: Arc<Mutex<Vec<Value>>> = Arc::new(Mutex::new(Vec::new()));
        let store = captured.clone();
        let app = Router::new().route(
            "/passerelle_content/_search",
            post(
                move |State(store): State<Arc<Mutex<Vec<Value>>>>, Json(body): Json<Value>| async move {
                    let min = body["query"]["function_score"]["query"]["bool"]["must"][0]
                        ["multi_match"]["minimum_should_match"]
                        .as_u64()
                        .unwrap_or(0);
                    store.lock().unwrap().push(body);
                    if min > 1 {
                        return Json(json!({
                            "hits": { "total": { "value": 0 }, "hits": [] },
                            "aggregations": { "kinds": { "buckets": [] }, "subjects": { "buckets": [] } }
                        }));
                    }
                    Json(json!({
                        "hits": {
                            "total": { "value": 5 },
                            "hits": [{
                                "_score": 3.0,
                                "_source": {
                                    "kind": "podcast",
                                    "slug": "EP05_Verfassung",
                                    "subject_slug": "geschichte",
                                    "title": "Bundesverfassung 1848",
                                    "body": "Die Bundesverfassung von 1848"
                                },
                                "highlight": {
                                    "body": ["Die <mark>Bundesverfassung</mark> von 1848"]
                                }
                            }]
                        },
                        "aggregations": {
                            "kinds": { "buckets": [{ "key": "podcast", "doc_count": 5 }] },
                            "subjects": { "buckets": [{ "key": "geschichte", "doc_count": 5 }] }
                        }
                    }))
                },
            ),
        )
        .with_state(store);

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });

        let client = OpenSearchClient::new(OpenSearchConfig {
            url: format!("http://{addr}"),
            username: None,
            password: None,
            ca_cert_path: None,
        })
        .unwrap();

        let outcome = client
            .search("Bundesverfassung 1848", None, None, 10, 0)
            .await
            .unwrap();
        assert_eq!(outcome.total, 5);
        assert_eq!(outcome.facets.kinds.get("podcast"), Some(&5));
        assert_eq!(outcome.hits.len(), 1);
        assert_eq!(outcome.hits[0].slug, "EP05_Verfassung");

        let requests = captured.lock().unwrap();
        assert_eq!(requests.len(), 2, "strict pass + one relaxed retry");
        let strict_min = requests[0]["query"]["function_score"]["query"]["bool"]["must"][0]
            ["multi_match"]["minimum_should_match"]
            .as_u64();
        let relaxed_min = requests[1]["query"]["function_score"]["query"]["bool"]["must"][0]
            ["multi_match"]["minimum_should_match"]
            .as_u64();
        assert_eq!(strict_min, Some(2));
        assert_eq!(relaxed_min, Some(1));
    }
}
