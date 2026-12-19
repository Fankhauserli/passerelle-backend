use crate::config::Config;
use crate::error::{AppError, AppResult};
use crate::AppState;
use axum::body::Body;
use axum::extract::State;
use axum::http::{header, HeaderMap, HeaderValue, Request, Response};
use axum::middleware::Next;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;
use tokio::sync::Mutex;

/// Accepted `X-Requested-With` header values for CSRF protection on cookie mutations.
pub const ACCEPTED_XR_VALUES: &[&str] = &["passerelle-web", "passerelle"];

/// Verify CSRF protection for cookie-authenticated state-changing requests:
/// 1. Require `Origin` (or fallback `Referer` origin) matching exact configured allowlist.
/// 2. Require `X-Requested-With` matching `passerelle-web` or `passerelle`.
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

    if !ACCEPTED_XR_VALUES
        .iter()
        .any(|ok| xrw.eq_ignore_ascii_case(ok))
    {
        return Err(AppError::CsrfFailed(
            "missing or invalid X-Requested-With header".into(),
        ));
    }

    Ok(())
}

/// Apply OWASP security headers and CSP to every HTTP response.
pub async fn security_headers_middleware(
    State(state): State<AppState>,
    req: Request<Body>,
    next: Next,
) -> Response<Body> {
    let mut res = next.run(req).await;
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

/// Simple per-key fixed-window rate limiter.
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
        // Periodically prune stale buckets if map grows large
        if map.len() > 4096 {
            map.retain(|_, (started, _)| started.elapsed().as_secs() < 120);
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
    // Skip health & metrics probes
    if matches!(
        path,
        "/healthz" | "/readyz" | "/metrics" | "/api/healthz" | "/api/readyz"
    ) {
        return Ok(next.run(req).await);
    }

    let client_key = req
        .headers()
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.split(',').next())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("unknown");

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
    if let Err(retry_after) = state.rate_limiter.check(&key, limit).await {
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

    // Collapse high-cardinality paths to coarse groups for Prometheus labels
    let route_group = if path.starts_with("/api/chapters/") {
        "/api/chapters/:slug"
    } else if path.starts_with("/api/documents/") {
        "/api/documents/:slug"
    } else if path.starts_with("/api/subjects/") {
        "/api/subjects/:slug"
    } else if path.starts_with("/api/probetests/") {
        "/api/probetests/:slug"
    } else if path.starts_with("/api/podcasts/") {
        "/api/podcasts/:slug"
    } else if path.starts_with("/api/media/audio/") {
        "/api/media/audio/:file"
    } else if path.starts_with("/api/media/diagrams/") {
        "/api/media/diagrams/:file"
    } else if path.starts_with("/api/admin/sync/media/") {
        "/api/admin/sync/media"
    } else if path.starts_with("/api/study/") {
        "/api/study/*"
    } else {
        &path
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
            required_roles: vec!["student".into(), "admin".into()],
            session_ttl_days: 14,
            oidc_state_ttl_minutes: 5,
        }
    }

    #[test]
    fn csrf_accepts_valid_origin_and_header() {
        let mut h = HeaderMap::new();
        h.insert(
            header::ORIGIN,
            "https://passerelle.voyagera.ch".parse().unwrap(),
        );
        h.insert("x-requested-with", "passerelle-web".parse().unwrap());
        assert!(check_csrf(&h, &cfg()).is_ok());

        h.insert("x-requested-with", "passerelle".parse().unwrap());
        assert!(check_csrf(&h, &cfg()).is_ok());
    }

    #[test]
    fn csrf_rejects_missing_origin_wrong_origin_or_missing_header() {
        let c = cfg();
        // Missing origin
        let mut h1 = HeaderMap::new();
        h1.insert("x-requested-with", "passerelle-web".parse().unwrap());
        assert!(check_csrf(&h1, &c).is_err());

        // Evil origin
        let mut h2 = HeaderMap::new();
        h2.insert(header::ORIGIN, "https://evil.example".parse().unwrap());
        h2.insert("x-requested-with", "passerelle-web".parse().unwrap());
        assert!(check_csrf(&h2, &c).is_err());

        // Missing X-Requested-With
        let mut h3 = HeaderMap::new();
        h3.insert(
            header::ORIGIN,
            "https://passerelle.voyagera.ch".parse().unwrap(),
        );
        assert!(check_csrf(&h3, &c).is_err());

        // Cross-site Sec-Fetch-Site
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
}
