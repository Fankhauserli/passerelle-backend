use crate::config::Config;
use crate::error::{AppError, AppResult};
use crate::AppState;
use axum::body::{to_bytes, Body};
use axum::extract::{ConnectInfo, State};
use axum::http::{header, HeaderMap, HeaderValue, Request, Response};
use axum::middleware::Next;
use serde_json::Value;
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Instant;
use tokio::sync::Mutex;
use tower_http::request_id::RequestId;

/// Strict CSRF `X-Requested-With` header value per API_CONTRACT.md.
pub const REQUIRED_X_REQUESTED_WITH: &str = "passerelle-web";
const MAX_RATE_LIMIT_BUCKETS: usize = 8192;

/// Verify CSRF protection for cookie-authenticated state-changing requests:
/// 1. Require `Origin` (or fallback `Referer` origin) matching exact configured allowlist.
/// 2. Require `X-Requested-With: passerelle-web`.
/// 3. If `Sec-Fetch-Site` is present, reject `cross-site`.
pub fn check_csrf(headers: &HeaderMap, config: &Config) -> AppResult<()> {
    if let Some(sfs) = headers.get("sec-fetch-site").and_then(|v| v.to_str().ok()) {
        if sfs.eq_ignore_ascii_case("cross-site") {
            return Err(AppError::CsrfFailed("cross-site fetch rejected".into()));
        }
    }

    let origin_candidate = headers
        .get(header::ORIGIN)
        .and_then(|v| v.to_str().ok())
        .map(String::from)
        .or_else(|| {
            headers
                .get(header::REFERER)
                .and_then(|v| v.to_str().ok())
                .and_then(|r| {
                    url::Url::parse(r).ok().and_then(|u| {
                        u.host_str().map(|h| {
                            if let Some(port) = u.port() {
                                format!("{}://{}:{}", u.scheme(), h, port)
                            } else {
                                format!("{}://{}", u.scheme(), h)
                            }
                        })
                    })
                })
        });

    let Some(origin) = origin_candidate else {
        return Err(AppError::CsrfFailed("missing Origin/Referer header".into()));
    };

    if !config.is_allowed_origin(&origin) {
        return Err(AppError::CsrfFailed("origin not in allowlist".into()));
    }

    let xrw = headers
        .get("x-requested-with")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .unwrap_or("");

    if !xrw.eq_ignore_ascii_case(REQUIRED_X_REQUESTED_WITH) {
        return Err(AppError::CsrfFailed(
            "missing or invalid X-Requested-With header".into(),
        ));
    }

    Ok(())
}

/// Extract client IP safely for rate limiting.
/// Uses socket peer IP (`ConnectInfo<SocketAddr>`) by default so spoofed `X-Forwarded-For`
/// headers are ignored. When `trusted_proxy_count > 0`, reads the hop `trusted_proxy_count`
/// positions from the RIGHT of `X-Forwarded-For` (never the spoofable leftmost value).
pub fn extract_client_key(
    headers: &HeaderMap,
    peer: Option<SocketAddr>,
    trusted_proxy_count: usize,
) -> String {
    if trusted_proxy_count > 0 {
        if let Some(xff) = headers.get("x-forwarded-for").and_then(|v| v.to_str().ok()) {
            let hops: Vec<&str> = xff
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .collect();
            if hops.len() >= trusted_proxy_count {
                let idx = hops.len() - trusted_proxy_count;
                if hops[idx].parse::<std::net::IpAddr>().is_ok() {
                    return hops[idx].to_string();
                }
            }
        }
    }
    peer.map(|addr| addr.ip().to_string())
        .unwrap_or_else(|| "direct".to_string())
}

/// Apply OWASP security headers and CSP to every HTTP response.
pub async fn security_headers_middleware(
    State(state): State<AppState>,
    req: Request<Body>,
    next: Next,
) -> Response<Body> {
    let req_id = req
        .extensions()
        .get::<RequestId>()
        .and_then(|id| id.header_value().to_str().ok())
        .map(String::from);

    let mut res = next.run(req).await;

    // Populate `error.request_id` on JSON error responses so clients always receive correlation ID.
    if res.status().as_u16() >= 400 {
        let is_json = res
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .is_some_and(|ct| ct.contains("application/json"));
        if is_json {
            let corr_id = req_id.or_else(|| {
                res.headers()
                    .get("x-request-id")
                    .and_then(|v| v.to_str().ok())
                    .map(String::from)
            });
            if let Some(id_val) = corr_id {
                let (mut parts, body) = res.into_parts();
                if let Ok(bytes) = to_bytes(body, 64 * 1024).await {
                    if let Ok(mut json) = serde_json::from_slice::<Value>(&bytes) {
                        if let Some(err_obj) = json.get_mut("error").and_then(Value::as_object_mut)
                        {
                            err_obj.insert("request_id".into(), Value::String(id_val));
                            if let Ok(new_bytes) = serde_json::to_vec(&json) {
                                parts.headers.remove(header::CONTENT_LENGTH);
                                res = Response::from_parts(parts, Body::from(new_bytes));
                            } else {
                                res = Response::from_parts(parts, Body::from(bytes));
                            }
                        } else {
                            res = Response::from_parts(parts, Body::from(bytes));
                        }
                    } else {
                        res = Response::from_parts(parts, Body::from(bytes));
                    }
                } else {
                    res = Response::from_parts(parts, Body::empty());
                }
            }
        }
    }

    let headers = res.headers_mut();
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("strict-origin-when-cross-origin"),
    );
    headers.insert(
        axum::http::HeaderName::from_static("permissions-policy"),
        HeaderValue::from_static("camera=(), microphone=(), geolocation=(), payment=()"),
    );
    headers.insert(
        axum::http::HeaderName::from_static("cross-origin-opener-policy"),
        HeaderValue::from_static("same-origin"),
    );
    headers.insert(
        axum::http::HeaderName::from_static("cross-origin-resource-policy"),
        HeaderValue::from_static("same-origin"),
    );

    if state.config.cookie_secure {
        headers.insert(
            header::STRICT_TRANSPORT_SECURITY,
            HeaderValue::from_static("max-age=63072000; includeSubDomains"),
        );
    }

    let issuer_host = state
        .config
        .oidc_issuer_host()
        .unwrap_or_else(|| "'self'".to_string());
    let csp = format!(
        "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; font-src 'self'; img-src 'self' data: blob:; media-src 'self' blob:; connect-src 'self' {issuer_host}; frame-ancestors 'none'; base-uri 'self'; form-action 'self' {issuer_host}; object-src 'none'"
    );
    if let Ok(val) = HeaderValue::from_str(&csp) {
        headers.insert(header::CONTENT_SECURITY_POLICY, val);
    }

    res
}

/// Bounded per-key fixed-window rate limiter.
#[derive(Clone)]
pub struct RateLimiter {
    buckets: Arc<Mutex<HashMap<String, (Instant, u32)>>>,
}

impl Default for RateLimiter {
    fn default() -> Self {
        Self::new()
    }
}

impl RateLimiter {
    pub fn new() -> Self {
        Self {
            buckets: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub async fn check(&self, key: &str, max_per_minute: u32) -> Result<(), u64> {
        let mut map = self.buckets.lock().await;
        let now = Instant::now();
        if map.len() >= MAX_RATE_LIMIT_BUCKETS {
            map.retain(|_, (started, _)| started.elapsed().as_secs() < 60);
            if map.len() >= MAX_RATE_LIMIT_BUCKETS {
                // Evict oldest window entries to keep memory strictly bounded under flood
                if let Some(oldest_key) = map
                    .iter()
                    .min_by_key(|(_, (started, _))| *started)
                    .map(|(k, _)| k.clone())
                {
                    map.remove(&oldest_key);
                }
            }
        }
        let entry = map.entry(key.to_string()).or_insert((now, 0));
        if entry.0.elapsed().as_secs() >= 60 {
            *entry = (now, 1);
            return Ok(());
        }
        if entry.1 >= max_per_minute {
            let retry = 60u64.saturating_sub(entry.0.elapsed().as_secs()).max(1);
            return Err(retry);
        }
        entry.1 += 1;
        Ok(())
    }
}

pub async fn rate_limit_middleware(
    State(state): State<AppState>,
    req: Request<Body>,
    next: Next,
) -> Result<Response<Body>, AppError> {
    let path = req.uri().path();
    // Only lightweight liveness/readiness probes are exempt from rate limiting
    if matches!(
        path,
        "/healthz" | "/readyz" | "/api/healthz" | "/api/readyz"
    ) {
        return Ok(next.run(req).await);
    }

    let peer = req
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|ci| ci.0);
    let client_key = extract_client_key(req.headers(), peer, state.config.trusted_proxy_count);

    let (bucket_prefix, limit) = if path.starts_with("/auth/") {
        ("auth", 60)
    } else if path.starts_with("/api/search") {
        ("search", 120)
    } else if path.starts_with("/api/admin/sync/") {
        ("sync", 300)
    } else {
        ("api", 600)
    };

    let key = format!("{bucket_prefix}:{client_key}");
    // Use Valkey atomic distributed rate limiting when connected; fallback cleanly to in-memory
    let rl_res = if let Some(cache) = state.cache.as_ref() {
        match cache.check_rate_limit(&key, limit).await {
            Some(res) => res,
            None => state.rate_limiter.check(&key, limit).await,
        }
    } else {
        state.rate_limiter.check(&key, limit).await
    };
    if let Err(retry_after) = rl_res {
        return Err(AppError::RateLimited(retry_after));
    }

    Ok(next.run(req).await)
}

pub async fn metrics_middleware(req: Request<Body>, next: Next) -> Response<Body> {
    let method = req.method().as_str().to_string();
    let path = req.uri().path().to_string();
    let start = Instant::now();
    let res = next.run(req).await;
    let status = res.status().as_u16().to_string();
    let elapsed = start.elapsed().as_secs_f64();

    // Strict low-cardinality route allowlist; collapse ALL unknown paths to `__other__`.
    let route_group = match path.as_str() {
        "/healthz"
        | "/readyz"
        | "/api/healthz"
        | "/api/readyz"
        | "/auth/login"
        | "/auth/callback"
        | "/auth/logout"
        | "/api/me"
        | "/api/dashboard"
        | "/api/subjects"
        | "/api/schedule"
        | "/api/probetests"
        | "/api/podcasts"
        | "/api/diagrams"
        | "/api/search"
        | "/api/admin/sync/status"
        | "/api/admin/sync/content" => path.as_str(),
        p if p.starts_with("/api/chapters/") => "/api/chapters/:slug",
        p if p.starts_with("/api/documents/") => "/api/documents/:slug",
        p if p.starts_with("/api/subjects/") => "/api/subjects/:slug",
        p if p.starts_with("/api/probetests/") => "/api/probetests/:slug",
        p if p.starts_with("/api/podcasts/") => "/api/podcasts/:slug",
        p if p.starts_with("/api/media/audio/") => "/api/media/audio/:file",
        p if p.starts_with("/api/media/diagrams/") => "/api/media/diagrams/:file",
        p if p.starts_with("/api/admin/sync/media/") => "/api/admin/sync/media",
        p if p.starts_with("/api/study/sketches/") => "/api/study/sketches/:scope/:key",
        p if p.starts_with("/api/study/") => "/api/study/*",
        _ => "__other__",
    };

    metrics::counter!(
        "http_requests_total",
        "method" => method.clone(),
        "route" => route_group.to_string(),
        "status" => status
    )
    .increment(1);
    metrics::histogram!(
        "http_request_duration_seconds",
        "method" => method,
        "route" => route_group.to_string()
    )
    .record(elapsed);

    res
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn cfg() -> Config {
        Config {
            db_conn_string: "postgres://localhost/test".into(),
            port: 8080,
            metrics_port: 9090,
            trusted_proxy_count: 0,
            oidc_issuer: "https://auth.voyagera.ch".into(),
            oidc_project_id: "p1".into(),
            oidc_client_id: "c1".into(),
            oidc_client_secret: "s1".into(),
            oidc_mobile_client_id: "m1".into(),
            oidc_redirect_url: "https://passerelle.voyagera.ch/auth/callback".into(),
            frontend_origin: "https://passerelle.voyagera.ch".into(),
            allowed_origins: vec!["https://passerelle.voyagera.ch".into()],
            cookie_secure: true,
            media_root: PathBuf::from("/data/media"),
            session_secret: "x".repeat(64),
            sync_admin_token: "t".repeat(64),
            require_project_role: true,
            required_roles: vec!["passerelle:user".into(), "passerelle:admin".into()],
            session_ttl_days: 14,
            oidc_state_ttl_minutes: 5,
            opensearch_url: None,
            opensearch_username: None,
            opensearch_password: None,
            opensearch_ca_cert: None,
            s3_endpoint: None,
            s3_bucket: None,
            s3_region: "us-east-1".into(),
            s3_access_key_id: None,
            s3_secret_access_key: None,
            s3_force_path_style: true,
            media_encryption_key: None,
            valkey_url: None,
            valkey_addrs: None,
            valkey_password: None,
        }
    }

    #[test]
    fn csrf_accepts_only_documented_header() {
        let mut h = HeaderMap::new();
        h.insert(
            header::ORIGIN,
            "https://passerelle.voyagera.ch".parse().unwrap(),
        );
        h.insert("x-requested-with", "passerelle-web".parse().unwrap());
        assert!(check_csrf(&h, &cfg()).is_ok());

        // Legacy undocumented value rejected (#31 item #8)
        h.insert("x-requested-with", "passerelle".parse().unwrap());
        assert!(check_csrf(&h, &cfg()).is_err());
    }

    #[test]
    fn csrf_rejects_missing_origin_wrong_origin_or_missing_header() {
        let c = cfg();
        let mut h1 = HeaderMap::new();
        h1.insert("x-requested-with", "passerelle-web".parse().unwrap());
        assert!(check_csrf(&h1, &c).is_err());

        let mut h2 = HeaderMap::new();
        h2.insert(header::ORIGIN, "https://evil.example".parse().unwrap());
        h2.insert("x-requested-with", "passerelle-web".parse().unwrap());
        assert!(check_csrf(&h2, &c).is_err());

        let mut h3 = HeaderMap::new();
        h3.insert(
            header::ORIGIN,
            "https://passerelle.voyagera.ch".parse().unwrap(),
        );
        assert!(check_csrf(&h3, &c).is_err());

        let mut h4 = HeaderMap::new();
        h4.insert(
            header::ORIGIN,
            "https://passerelle.voyagera.ch".parse().unwrap(),
        );
        h4.insert("x-requested-with", "passerelle-web".parse().unwrap());
        h4.insert("sec-fetch-site", "cross-site".parse().unwrap());
        assert!(check_csrf(&h4, &c).is_err());
    }

    #[test]
    fn csrf_allows_referer_fallback_when_origin_absent() {
        let mut h = HeaderMap::new();
        h.insert(
            header::REFERER,
            "https://passerelle.voyagera.ch/kapitel/01_Test"
                .parse()
                .unwrap(),
        );
        h.insert("x-requested-with", "passerelle-web".parse().unwrap());
        assert!(check_csrf(&h, &cfg()).is_ok());
    }

    #[test]
    fn client_key_ignores_spoofed_leftmost_xff() {
        let mut h = HeaderMap::new();
        h.insert("x-forwarded-for", "1.2.3.4, 198.51.100.10".parse().unwrap());
        let peer: SocketAddr = "10.0.0.5:43210".parse().unwrap();

        // Untrusted proxy mode: always use peer IP
        assert_eq!(extract_client_key(&h, Some(peer), 0), "10.0.0.5");

        // Trusted 1 proxy hop: read rightmost IP, ignoring spoofed leftmost 1.2.3.4
        assert_eq!(extract_client_key(&h, Some(peer), 1), "198.51.100.10");
    }
}
