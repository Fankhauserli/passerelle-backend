use crate::auth::extract_project_roles;
use crate::config::Config;
use crate::error::{AppError, AppResult};
use anyhow::{anyhow, Context, Result};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use jsonwebtoken::jwk::{Jwk, JwkSet};
use jsonwebtoken::{decode, decode_header, Algorithm, DecodingKey, Validation};
use rand::rngs::OsRng;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::{Mutex, RwLock};
use url::Url;

/// Strict asymmetric algorithm allowlist (rejects `none` and all HMAC `HS*`).
pub const ALLOWED_ALGORITHMS: &[Algorithm] =
    &[Algorithm::RS256, Algorithm::ES256, Algorithm::EdDSA];

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct OidcDiscovery {
    pub issuer: String,
    pub authorization_endpoint: String,
    pub token_endpoint: String,
    pub jwks_uri: String,
    #[serde(default)]
    pub end_session_endpoint: Option<String>,
    #[serde(default)]
    pub userinfo_endpoint: Option<String>,
}

#[derive(Debug, Clone)]
pub struct VerifiedClaims {
    pub sub: String,
    pub email: Option<String>,
    pub display_name: Option<String>,
    pub roles: Vec<String>,
    pub nonce: Option<String>,
    pub raw: Value,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TokenResponse {
    pub access_token: String,
    pub id_token: Option<String>,
    #[serde(default)]
    pub token_type: Option<String>,
    #[serde(default)]
    pub expires_in: Option<u64>,
}

struct CachedJwks {
    keys: HashMap<String, Jwk>,
    fetched_at: Instant,
}

pub struct JwksClient {
    http: reqwest::Client,
    jwks_uri: RwLock<Option<String>>,
    cache: RwLock<Option<CachedJwks>>,
    refresh_lock: Mutex<()>,
    last_forced_refresh: Mutex<Option<Instant>>,
    ttl: Duration,
    min_refresh_interval: Duration,
}

impl JwksClient {
    pub fn new(http: reqwest::Client, jwks_uri: Option<String>) -> Self {
        Self {
            http,
            jwks_uri: RwLock::new(jwks_uri),
            cache: RwLock::new(None),
            refresh_lock: Mutex::new(()),
            last_forced_refresh: Mutex::new(None),
            ttl: Duration::from_secs(3600),
            min_refresh_interval: Duration::from_secs(30),
        }
    }

    pub async fn set_jwks_uri(&self, uri: String) {
        *self.jwks_uri.write().await = Some(uri);
    }

    pub fn with_min_refresh_interval(mut self, interval: Duration) -> Self {
        self.min_refresh_interval = interval;
        self
    }

    async fn fetch_jwks(&self) -> Result<CachedJwks> {
        let uri = self
            .jwks_uri
            .read()
            .await
            .clone()
            .ok_or_else(|| anyhow!("JWKS URI not configured"))?;

        let resp = self
            .http
            .get(&uri)
            .timeout(Duration::from_secs(10))
            .send()
            .await
            .context("failed to fetch JWKS")?;

        if !resp.status().is_success() {
            return Err(anyhow!("JWKS fetch failed with status {}", resp.status()));
        }

        let jwks: JwkSet = resp.json().await.context("failed to parse JWKS JSON")?;
        let mut keys = HashMap::new();
        for jwk in jwks.keys {
            if let Some(kid) = jwk.common.key_id.clone() {
                keys.insert(kid, jwk);
            }
        }
        Ok(CachedJwks {
            keys,
            fetched_at: Instant::now(),
        })
    }

    pub async fn get_decoding_key(&self, kid: &str) -> Result<DecodingKey> {
        // Fast path: cached and fresh
        if let Some(cached) = self.cache.read().await.as_ref() {
            if cached.fetched_at.elapsed() < self.ttl {
                if let Some(jwk) = cached.keys.get(kid) {
                    return DecodingKey::from_jwk(jwk).context("invalid JWK");
                }
            }
        }

        // Single-flight refresh (either expired cache or unknown `kid`)
        let _guard = self.refresh_lock.lock().await;

        // Re-check cache in case another task refreshed while waiting
        let mut need_refresh = true;
        if let Some(cached) = self.cache.read().await.as_ref() {
            if cached.fetched_at.elapsed() < self.ttl {
                if let Some(jwk) = cached.keys.get(kid) {
                    return DecodingKey::from_jwk(jwk).context("invalid JWK");
                }
                // Rate-limit forced refreshes on unknown `kid`
                if let Some(last) = *self.last_forced_refresh.lock().await {
                    if last.elapsed() < self.min_refresh_interval {
                        need_refresh = false;
                    }
                }
            }
        }

        if need_refresh {
            *self.last_forced_refresh.lock().await = Some(Instant::now());
            let fetched = self.fetch_jwks().await?;
            let found = fetched
                .keys
                .get(kid)
                .map(DecodingKey::from_jwk)
                .transpose()
                .context("invalid JWK")?;
            *self.cache.write().await = Some(fetched);
            if let Some(key) = found {
                return Ok(key);
            }
        }

        Err(anyhow!("unknown JWK kid"))
    }
}

pub struct OidcService {
    pub config: Arc<Config>,
    pub http: reqwest::Client,
    discovery: RwLock<Option<OidcDiscovery>>,
    pub jwks: JwksClient,
}

impl OidcService {
    pub fn new(config: Arc<Config>) -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .build()
            .expect("reqwest client");
        Self {
            config,
            http: http.clone(),
            discovery: RwLock::new(None),
            jwks: JwksClient::new(http, None),
        }
    }

    pub fn with_discovery_and_jwks(
        config: Arc<Config>,
        discovery: OidcDiscovery,
        jwks: JwksClient,
    ) -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .build()
            .expect("reqwest client");
        Self {
            config,
            http,
            discovery: RwLock::new(Some(discovery)),
            jwks,
        }
    }

    pub async fn discovery(&self) -> Result<OidcDiscovery> {
        if let Some(d) = self.discovery.read().await.clone() {
            return Ok(d);
        }
        let url = format!(
            "{}/.well-known/openid-configuration",
            self.config.oidc_issuer
        );
        let resp = self
            .http
            .get(&url)
            .send()
            .await
            .context("OIDC discovery request failed")?;
        if !resp.status().is_success() {
            return Err(anyhow!("OIDC discovery returned status {}", resp.status()));
        }
        let doc: OidcDiscovery = resp.json().await.context("invalid OIDC discovery JSON")?;
        let doc_issuer = doc.issuer.trim_end_matches('/');
        if doc_issuer != self.config.oidc_issuer {
            return Err(anyhow!(
                "OIDC discovery issuer mismatch: expected {}, got {}",
                self.config.oidc_issuer,
                doc_issuer
            ));
        }
        self.jwks.set_jwks_uri(doc.jwks_uri.clone()).await;
        *self.discovery.write().await = Some(doc.clone());
        Ok(doc)
    }

    pub async fn build_authorization_url(
        &self,
        state: &str,
        nonce: &str,
        code_challenge: &str,
    ) -> AppResult<String> {
        let disc = self
            .discovery()
            .await
            .map_err(|e| AppError::ServiceUnavailable(format!("OIDC unavailable: {e}")))?;

        let mut url = Url::parse(&disc.authorization_endpoint)
            .map_err(|e| AppError::Internal(anyhow!("invalid auth endpoint: {e}")))?;

        let scope = format!(
            "openid profile email urn:zitadel:iam:org:project:id:{}:aud",
            self.config.oidc_project_id
        );

        url.query_pairs_mut()
            .append_pair("client_id", &self.config.oidc_client_id)
            .append_pair("redirect_uri", &self.config.oidc_redirect_url)
            .append_pair("response_type", "code")
            .append_pair("scope", &scope)
            .append_pair("state", state)
            .append_pair("nonce", nonce)
            .append_pair("code_challenge", code_challenge)
            .append_pair("code_challenge_method", "S256");

        Ok(url.to_string())
    }

    pub async fn exchange_code(&self, code: &str, code_verifier: &str) -> AppResult<TokenResponse> {
        let disc = self
            .discovery()
            .await
            .map_err(|e| AppError::ServiceUnavailable(format!("OIDC unavailable: {e}")))?;

        let params = [
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", self.config.oidc_redirect_url.as_str()),
            ("code_verifier", code_verifier),
        ];

        let resp = self
            .http
            .post(&disc.token_endpoint)
            .basic_auth(
                &self.config.oidc_client_id,
                Some(&self.config.oidc_client_secret),
            )
            .form(&params)
            .send()
            .await
            .map_err(|e| {
                tracing::warn!(error = %e, "OIDC token exchange request failed");
                AppError::Unauthorized("token exchange failed".into())
            })?;

        if !resp.status().is_success() {
            tracing::warn!(status = %resp.status(), "OIDC token endpoint rejected code");
            return Err(AppError::Unauthorized("token exchange rejected".into()));
        }

        resp.json::<TokenResponse>().await.map_err(|e| {
            tracing::warn!(error = %e, "invalid token response JSON");
            AppError::Unauthorized("invalid token response".into())
        })
    }

    /// Validate an ID token or Bearer access token against JWKS, enforcing:
    /// - strict `alg` allowlist (`RS256`, `ES256`, `EdDSA` ONLY — rejects `none` and `HS*`)
    /// - `iss`, `aud`, `exp`, `nbf`, non-empty `sub`
    /// - optional `nonce` exact match (for OIDC `id_token`)
    /// - unknown `kid` triggers rate-limited single-flight JWKS refresh
    pub async fn verify_jwt(
        &self,
        token: &str,
        expected_audiences: &[String],
        expected_nonce: Option<&str>,
    ) -> AppResult<VerifiedClaims> {
        // Ensure discovery has populated jwks_uri if needed
        let _ = self.discovery().await;

        let header = decode_header(token)
            .map_err(|_| AppError::Unauthorized("malformed JWT header".into()))?;

        if !ALLOWED_ALGORITHMS.contains(&header.alg) {
            return Err(AppError::Unauthorized("disallowed JWT algorithm".into()));
        }

        let kid = header
            .kid
            .as_deref()
            .filter(|k| !k.trim().is_empty())
            .ok_or_else(|| AppError::Unauthorized("missing JWT kid".into()))?;

        let key = self
            .jwks
            .get_decoding_key(kid)
            .await
            .map_err(|_| AppError::Unauthorized("unable to verify JWT signing key".into()))?;

        let mut validation = Validation::new(header.alg);
        validation.algorithms = vec![header.alg];
        validation.set_issuer(&[self.config.oidc_issuer.as_str()]);
        validation.set_audience(expected_audiences);
        validation.validate_exp = true;
        validation.validate_nbf = true;
        validation.leeway = 60;
        validation.set_required_spec_claims(&["exp", "iss", "aud", "sub"]);

        let token_data = decode::<Value>(token, &key, &validation)
            .map_err(|e| AppError::Unauthorized(format!("invalid JWT: {e}")))?;

        let raw = token_data.claims;
        let sub = raw
            .get("sub")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| AppError::Unauthorized("missing JWT sub claim".into()))?
            .to_string();

        let nonce = raw.get("nonce").and_then(Value::as_str).map(String::from);
        if let Some(expected) = expected_nonce {
            if nonce.as_deref() != Some(expected) {
                return Err(AppError::Unauthorized("OIDC nonce mismatch".into()));
            }
        }

        let email = raw.get("email").and_then(Value::as_str).map(String::from);
        let display_name = raw
            .get("name")
            .or_else(|| raw.get("preferred_username"))
            .and_then(Value::as_str)
            .map(String::from);
        let roles = extract_project_roles(&raw, &self.config.oidc_project_id);

        Ok(VerifiedClaims {
            sub,
            email,
            display_name,
            roles,
            nonce,
            raw,
        })
    }

    pub fn bearer_audiences(&self) -> Vec<String> {
        let mut auds = vec![
            self.config.oidc_project_id.clone(),
            self.config.oidc_client_id.clone(),
            self.config.oidc_mobile_client_id.clone(),
        ];
        auds.sort();
        auds.dedup();
        auds
    }

    pub async fn end_session_url(&self) -> Option<String> {
        let disc = self.discovery().await.ok()?;
        let base = disc.end_session_endpoint?;
        let mut url = Url::parse(&base).ok()?;
        url.query_pairs_mut().append_pair(
            "post_logout_redirect_uri",
            &format!("{}/", self.config.frontend_origin),
        );
        Some(url.to_string())
    }
}

pub fn generate_random_token(num_bytes: usize) -> String {
    let mut buf = vec![0u8; num_bytes];
    OsRng.fill_bytes(&mut buf);
    URL_SAFE_NO_PAD.encode(buf)
}

pub fn pkce_s256_challenge(verifier: &str) -> String {
    let digest = Sha256::digest(verifier.as_bytes());
    URL_SAFE_NO_PAD.encode(digest)
}

/// Reject open redirects; allow only safe single-slash relative paths.
pub fn sanitize_return_to(raw: Option<&str>) -> String {
    let Some(candidate) = raw else {
        return "/".into();
    };
    let s = candidate.trim();
    if s.is_empty()
        || !s.starts_with('/')
        || s.starts_with("//")
        || s.starts_with("/\\")
        || s.contains('\\')
        || s.bytes().any(|b| b < 0x20 || b == 0x7f)
    {
        return "/".into();
    }
    if s.contains("://") {
        return "/".into();
    }
    let lower = s.to_ascii_lowercase();
    if lower.contains("%2f")
        || lower.contains("%5c")
        || lower.contains("%0d")
        || lower.contains("%0a")
        || lower.contains("%00")
    {
        return "/".into();
    }
    s.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pkce_challenge_is_url_safe_sha256_base64() {
        // RFC 7636 Appendix B test vector
        let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        let expected = "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM";
        assert_eq!(pkce_s256_challenge(verifier), expected);
    }

    #[test]
    fn sanitize_return_to_blocks_open_redirects() {
        assert_eq!(sanitize_return_to(Some("/faecher")), "/faecher");
        assert_eq!(
            sanitize_return_to(Some("/kapitel/01_Zellbiologie?tab=notes")),
            "/kapitel/01_Zellbiologie?tab=notes"
        );
        assert_eq!(sanitize_return_to(Some("https://evil.example")), "/");
        assert_eq!(sanitize_return_to(Some("//evil.example")), "/");
        assert_eq!(sanitize_return_to(Some("/\\evil.example")), "/");
        assert_eq!(sanitize_return_to(Some("javascript:alert(1)")), "/");
        assert_eq!(sanitize_return_to(Some("/ok\r\nSet-Cookie: a=b")), "/");
        assert_eq!(sanitize_return_to(None), "/");
    }
}
