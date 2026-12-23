use crate::media::MediaEncryptionKey;
use anyhow::{bail, Context, Result};
use std::env;
use std::path::PathBuf;

pub const MIN_SYNC_TOKEN_LEN: usize = 32;
pub const DEFAULT_PORT: u16 = 8080;
pub const DEFAULT_METRICS_PORT: u16 = 9090;
pub const MEDIA_ENCRYPTION_KEY_ENV: &str = "MEDIA_ENCRYPTION_KEY";

#[derive(Clone)]
pub struct Config {
    pub db_conn_string: String,
    pub port: u16,
    pub metrics_port: u16,
    pub trusted_proxy_count: usize,
    pub oidc_issuer: String,
    pub oidc_project_id: String,
    pub oidc_client_id: String,
    pub oidc_client_secret: String,
    pub oidc_mobile_client_id: String,
    pub oidc_redirect_url: String,
    pub frontend_origin: String,
    pub allowed_origins: Vec<String>,
    pub cookie_secure: bool,
    pub media_root: PathBuf,
    pub session_secret: String,
    pub sync_admin_token: String,
    pub require_project_role: bool,
    pub required_roles: Vec<String>,
    pub session_ttl_days: i64,
    pub oidc_state_ttl_minutes: i64,
    pub opensearch_url: Option<String>,
    pub opensearch_username: Option<String>,
    pub opensearch_password: Option<String>,
    pub opensearch_ca_cert: Option<String>,
    pub s3_endpoint: Option<String>,
    pub s3_bucket: Option<String>,
    pub s3_region: String,
    pub s3_access_key_id: Option<String>,
    pub s3_secret_access_key: Option<String>,
    pub s3_force_path_style: bool,
    /// Required (32-byte key, 64 hex chars) when S3 storage is configured; optional for local dev.
    pub media_encryption_key: Option<MediaEncryptionKey>,
    pub valkey_url: Option<String>,
    pub valkey_addrs: Option<String>,
    pub valkey_password: Option<String>,
}

impl std::fmt::Debug for Config {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Config")
            .field("db_conn_string", &"<redacted>")
            .field("port", &self.port)
            .field("metrics_port", &self.metrics_port)
            .field("trusted_proxy_count", &self.trusted_proxy_count)
            .field("oidc_issuer", &self.oidc_issuer)
            .field("oidc_project_id", &self.oidc_project_id)
            .field("oidc_client_id", &self.oidc_client_id)
            .field("oidc_client_secret", &"<redacted>")
            .field("oidc_mobile_client_id", &self.oidc_mobile_client_id)
            .field("oidc_redirect_url", &self.oidc_redirect_url)
            .field("frontend_origin", &self.frontend_origin)
            .field("allowed_origins", &self.allowed_origins)
            .field("cookie_secure", &self.cookie_secure)
            .field("media_root", &self.media_root)
            .field("session_secret", &"<redacted>")
            .field("sync_admin_token", &"<redacted>")
            .field("require_project_role", &self.require_project_role)
            .field("required_roles", &self.required_roles)
            .field("session_ttl_days", &self.session_ttl_days)
            .field("oidc_state_ttl_minutes", &self.oidc_state_ttl_minutes)
            .field("opensearch_url", &self.opensearch_url)
            .field("opensearch_username", &self.opensearch_username)
            .field("opensearch_password", &"<redacted>")
            .field("opensearch_ca_cert", &self.opensearch_ca_cert)
            .field("s3_endpoint", &self.s3_endpoint)
            .field("s3_bucket", &self.s3_bucket)
            .field("s3_region", &self.s3_region)
            .field("s3_access_key_id", &self.s3_access_key_id)
            .field("s3_secret_access_key", &"<redacted>")
            .field("s3_force_path_style", &self.s3_force_path_style)
            .field("media_encryption_key", &"<redacted>")
            .field("valkey_url", &"<redacted>")
            .field("valkey_addrs", &self.valkey_addrs)
            .field("valkey_password", &"<redacted>")
            .finish()
    }
}

impl Config {
    pub fn from_env() -> Result<Self> {
        let db_conn_string = env::var("DB_CONN_STRING")
            .or_else(|_| env::var("DATABASE_URL"))
            .context("DB_CONN_STRING (or DATABASE_URL) must be set")?;

        let port = env::var("PORT")
            .ok()
            .and_then(|v| v.parse::<u16>().ok())
            .unwrap_or(DEFAULT_PORT);

        let metrics_port = env::var("METRICS_PORT")
            .ok()
            .and_then(|v| v.parse::<u16>().ok())
            .unwrap_or(DEFAULT_METRICS_PORT);

        let trusted_proxy_count = env::var("TRUSTED_PROXY_COUNT")
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
            .unwrap_or(0);

        let oidc_issuer = env::var("OIDC_ISSUER")
            .context("OIDC_ISSUER must be set")?
            .trim_end_matches('/')
            .to_string();
        let oidc_project_id = env::var("OIDC_PROJECT_ID").context("OIDC_PROJECT_ID must be set")?;
        let oidc_client_id = env::var("OIDC_CLIENT_ID").context("OIDC_CLIENT_ID must be set")?;
        let oidc_client_secret =
            env::var("OIDC_CLIENT_SECRET").context("OIDC_CLIENT_SECRET must be set")?;
        let oidc_mobile_client_id =
            env::var("OIDC_MOBILE_CLIENT_ID").unwrap_or_else(|_| oidc_client_id.clone());
        let oidc_redirect_url =
            env::var("OIDC_REDIRECT_URL").context("OIDC_REDIRECT_URL must be set")?;

        let frontend_origin = env::var("FRONTEND_ORIGIN")
            .or_else(|_| env::var("PASSERELLE_PUBLIC_ORIGIN"))
            .context("FRONTEND_ORIGIN must be set")?
            .trim_end_matches('/')
            .to_string();

        let mut allowed_origins = vec![frontend_origin.clone()];
        if let Ok(extra) = env::var("ALLOWED_ORIGINS") {
            for origin in extra.split(',') {
                let trimmed = origin.trim().trim_end_matches('/');
                if !trimmed.is_empty() && !allowed_origins.iter().any(|o| o == trimmed) {
                    allowed_origins.push(trimmed.to_string());
                }
            }
        }

        let cookie_secure = parse_bool_env("COOKIE_SECURE", true);
        let media_root =
            PathBuf::from(env::var("MEDIA_ROOT").unwrap_or_else(|_| "/data/media".to_string()));
        let session_secret = env::var("SESSION_SECRET").unwrap_or_default();
        let sync_admin_token =
            env::var("SYNC_ADMIN_TOKEN").context("SYNC_ADMIN_TOKEN must be set")?;

        if sync_admin_token.len() < MIN_SYNC_TOKEN_LEN {
            bail!(
                "SYNC_ADMIN_TOKEN must be at least {} characters long",
                MIN_SYNC_TOKEN_LEN
            );
        }

        let require_project_role = parse_bool_env("REQUIRE_PROJECT_ROLE", true);
        let required_roles = env::var("REQUIRED_PROJECT_ROLES")
            .map(|s| {
                s.split(',')
                    .map(|r| r.trim().to_string())
                    .filter(|r| !r.is_empty())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_else(|_| {
                vec![
                    "passerelle:user".to_string(),
                    "passerelle:admin".to_string(),
                ]
            });

        let session_ttl_days = env::var("SESSION_TTL_DAYS")
            .ok()
            .and_then(|v| v.parse::<i64>().ok())
            .filter(|v| *v > 0 && *v <= 90)
            .unwrap_or(14);

        let oidc_state_ttl_minutes = env::var("OIDC_STATE_TTL_MINUTES")
            .ok()
            .and_then(|v| v.parse::<i64>().ok())
            .filter(|v| *v > 0 && *v <= 15)
            .unwrap_or(5);

        let opensearch_url = env::var("OPENSEARCH_URL")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty());
        let opensearch_username = env::var("OPENSEARCH_USERNAME")
            .ok()
            .filter(|v| !v.trim().is_empty());
        let opensearch_password = env::var("OPENSEARCH_PASSWORD")
            .ok()
            .filter(|v| !v.is_empty());
        let opensearch_ca_cert = env::var("OPENSEARCH_CA_CERT")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty());

        let s3_endpoint = env::var("S3_ENDPOINT")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty());
        let s3_bucket = env::var("S3_BUCKET")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty());
        let s3_region = env::var("S3_REGION")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| "us-east-1".to_string());
        let s3_access_key_id = env::var("S3_ACCESS_KEY_ID")
            .ok()
            .filter(|v| !v.trim().is_empty());
        let s3_secret_access_key = env::var("S3_SECRET_ACCESS_KEY")
            .ok()
            .filter(|v| !v.is_empty());
        let s3_force_path_style = parse_bool_env("S3_FORCE_PATH_STYLE", true);
        // Fail closed whenever any S3 setting is present: S3 media must be encrypted at rest.
        let s3_configured = s3_endpoint.is_some()
            || s3_bucket.is_some()
            || s3_access_key_id.is_some()
            || s3_secret_access_key.is_some();
        let media_key_raw = env::var(MEDIA_ENCRYPTION_KEY_ENV).ok();
        let media_encryption_key =
            resolve_media_encryption_key(s3_configured, media_key_raw.as_deref())?;

        let valkey_url = env::var("VALKEY_URL")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty());
        let valkey_addrs = env::var("VALKEY_ADDRS")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty());
        let valkey_password = env::var("VALKEY_PASSWORD").ok().filter(|v| !v.is_empty());

        Ok(Self {
            db_conn_string,
            port,
            metrics_port,
            trusted_proxy_count,
            oidc_issuer,
            oidc_project_id,
            oidc_client_id,
            oidc_client_secret,
            oidc_mobile_client_id,
            oidc_redirect_url,
            frontend_origin,
            allowed_origins,
            cookie_secure,
            media_root,
            session_secret,
            sync_admin_token,
            require_project_role,
            required_roles,
            session_ttl_days,
            oidc_state_ttl_minutes,
            opensearch_url,
            opensearch_username,
            opensearch_password,
            opensearch_ca_cert,
            s3_endpoint,
            s3_bucket,
            s3_region,
            s3_access_key_id,
            s3_secret_access_key,
            s3_force_path_style,
            media_encryption_key,
            valkey_url,
            valkey_addrs,
            valkey_password,
        })
    }

    /// True when any S3 setting is present. Used for fail-closed encryption-key validation;
    /// the S3 store itself is selected only when endpoint + bucket + credentials are all set.
    pub fn s3_configured(&self) -> bool {
        self.s3_endpoint.is_some()
            || self.s3_bucket.is_some()
            || self.s3_access_key_id.is_some()
            || self.s3_secret_access_key.is_some()
    }

    /// Fail closed: S3 media storage requires an encryption-at-rest key.
    pub fn validate(&self) -> Result<()> {
        if self.s3_configured() && self.media_encryption_key.is_none() {
            bail!(
                "{MEDIA_ENCRYPTION_KEY_ENV} must be set (64 hex characters / 32 bytes) when S3 media storage is configured"
            );
        }
        Ok(())
    }

    pub fn oidc_state_cookie_name(&self) -> &'static str {
        if self.cookie_secure {
            "__Host-passerelle_oidc_state"
        } else {
            "passerelle_oidc_state"
        }
    }

    pub fn session_cookie_name(&self) -> &'static str {
        if self.cookie_secure {
            "__Host-passerelle_session"
        } else {
            "passerelle_session"
        }
    }

    pub fn is_allowed_origin(&self, origin: &str) -> bool {
        let normalized = origin.trim().trim_end_matches('/');
        self.allowed_origins.iter().any(|o| o == normalized)
    }

    pub fn oidc_issuer_host(&self) -> Option<String> {
        url::Url::parse(&self.oidc_issuer).ok().and_then(|u| {
            u.host_str().map(|h| {
                if let Some(p) = u.port() {
                    format!("{}://{}:{}", u.scheme(), h, p)
                } else {
                    format!("{}://{}", u.scheme(), h)
                }
            })
        })
    }
}

fn parse_bool_env(key: &str, default: bool) -> bool {
    match env::var(key) {
        Ok(val) => match val.trim().to_ascii_lowercase().as_str() {
            "true" | "1" | "yes" => true,
            "false" | "0" | "no" => false,
            _ => default,
        },
        Err(_) => default,
    }
}

/// Parse and validate `MEDIA_ENCRYPTION_KEY` (64 hex chars / 32 bytes).
///
/// * Key set (non-empty): must be valid 32-byte hex, otherwise startup fails.
/// * Key unset/empty + S3 configured: fail closed (startup error).
/// * Key unset/empty + local store: encryption disabled (plaintext local dev is allowed).
pub fn resolve_media_encryption_key(
    s3_configured: bool,
    raw_env_value: Option<&str>,
) -> Result<Option<MediaEncryptionKey>> {
    let candidate = raw_env_value.map(str::trim).filter(|v| !v.is_empty());
    match candidate {
        Some(raw) => {
            let key = MediaEncryptionKey::from_hex(raw).with_context(|| {
                format!("{MEDIA_ENCRYPTION_KEY_ENV} must be 64 hex characters (32 bytes)")
            })?;
            Ok(Some(key))
        }
        None => {
            if s3_configured {
                bail!(
                    "{MEDIA_ENCRYPTION_KEY_ENV} must be set (64 hex characters / 32 bytes) when S3 media storage is configured"
                );
            }
            Ok(None)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_config() -> Config {
        Config {
            db_conn_string: "postgres://localhost/test".into(),
            port: 8080,
            metrics_port: 9090,
            trusted_proxy_count: 0,
            oidc_issuer: "https://auth.voyagera.ch".into(),
            oidc_project_id: "proj-123".into(),
            oidc_client_id: "web-client".into(),
            oidc_client_secret: "secret".into(),
            oidc_mobile_client_id: "mobile-client".into(),
            oidc_redirect_url: "https://passerelle.voyagera.ch/auth/callback".into(),
            frontend_origin: "https://passerelle.voyagera.ch".into(),
            allowed_origins: vec![
                "https://passerelle.voyagera.ch".into(),
                "capacitor://localhost".into(),
            ],
            cookie_secure: true,
            media_root: PathBuf::from("/data/media"),
            session_secret: "s".repeat(64),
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
    fn debug_redacts_secret_fields_and_keeps_non_secret_metadata() {
        let mut cfg = test_config();
        let media_key_hex = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";
        let secrets = [
            "db-password-super-secret-value",
            "oidc-client-super-secret-value",
            "session-super-secret-value",
            "sync-token-super-secret-value",
            "opensearch-super-secret-password",
            "s3-super-secret-access-key",
            "valkey-super-secret-password",
            media_key_hex,
        ];
        cfg.db_conn_string =
            "postgres://passerelle:db-password-super-secret-value@localhost/test".into();
        cfg.oidc_client_secret = "oidc-client-super-secret-value".into();
        cfg.session_secret = "session-super-secret-value".into();
        cfg.sync_admin_token = "sync-token-super-secret-value".into();
        cfg.opensearch_password = Some("opensearch-super-secret-password".into());
        cfg.s3_secret_access_key = Some("s3-super-secret-access-key".into());
        cfg.valkey_password = Some("valkey-super-secret-password".into());
        cfg.media_encryption_key = Some(MediaEncryptionKey::from_hex(media_key_hex).unwrap());

        let debug = format!("{cfg:?}");
        for secret in secrets {
            assert!(!debug.contains(secret), "Debug leaked secret: {secret}");
        }
        assert!(debug.contains("<redacted>"));
        assert!(debug.matches("<redacted>").count() >= 7);
        assert!(debug.contains("Config"));
        assert!(debug.contains("https://auth.voyagera.ch"));
        assert!(debug.contains("us-east-1"));
        assert!(debug.contains("/data/media"));
    }

    #[test]
    fn cookie_name_uses_host_prefix_when_secure() {
        let mut cfg = test_config();
        assert_eq!(cfg.session_cookie_name(), "__Host-passerelle_session");
        cfg.cookie_secure = false;
        assert_eq!(cfg.session_cookie_name(), "passerelle_session");
    }

    #[test]
    fn origin_allowlist_checks_exact_match() {
        let cfg = test_config();
        assert!(cfg.is_allowed_origin("https://passerelle.voyagera.ch"));
        assert!(cfg.is_allowed_origin("https://passerelle.voyagera.ch/"));
        assert!(cfg.is_allowed_origin("capacitor://localhost"));
        assert!(!cfg.is_allowed_origin("https://evil.example"));
        assert!(!cfg.is_allowed_origin("https://passerelle.voyagera.ch.evil.example"));
    }

    #[test]
    fn media_encryption_key_env_parsing_accepts_only_32_byte_hex() {
        let valid = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";

        let parsed = resolve_media_encryption_key(true, Some(valid))
            .unwrap()
            .expect("valid key");
        assert_eq!(parsed.as_bytes().len(), 32);
        // whitespace trimmed
        assert!(
            resolve_media_encryption_key(false, Some(&format!("  {valid}\n")))
                .unwrap()
                .is_some()
        );

        // S3 configured: missing/empty/invalid all fail closed
        assert!(resolve_media_encryption_key(true, None).is_err());
        assert!(resolve_media_encryption_key(true, Some("")).is_err());
        assert!(resolve_media_encryption_key(true, Some("   ")).is_err());
        assert!(resolve_media_encryption_key(true, Some(&"a".repeat(63))).is_err());
        assert!(resolve_media_encryption_key(true, Some(&"a".repeat(66))).is_err());
        assert!(resolve_media_encryption_key(true, Some(&"g".repeat(64))).is_err());

        // Local non-S3: key optional, but an explicitly invalid key still fails
        assert!(resolve_media_encryption_key(false, None).unwrap().is_none());
        assert!(resolve_media_encryption_key(false, Some(""))
            .unwrap()
            .is_none());
        assert!(resolve_media_encryption_key(false, Some(valid))
            .unwrap()
            .is_some());
        assert!(resolve_media_encryption_key(false, Some("not-a-key")).is_err());
    }

    #[test]
    fn config_validation_fails_closed_when_s3_without_key() {
        let mut cfg = test_config();
        assert!(!cfg.s3_configured());
        assert!(cfg.validate().is_ok());

        cfg.s3_endpoint = Some("http://seaweedfs:8333".into());
        cfg.s3_bucket = Some("passerelle-media".into());
        cfg.s3_access_key_id = Some("ak".into());
        cfg.s3_secret_access_key = Some("sk".into());
        assert!(cfg.s3_configured());
        let err = cfg.validate().unwrap_err().to_string();
        assert!(err.contains(MEDIA_ENCRYPTION_KEY_ENV));

        cfg.media_encryption_key = Some(MediaEncryptionKey::from_hex(&"ab".repeat(32)).unwrap());
        assert!(cfg.validate().is_ok());

        // Partial S3 config still requires the key fail-closed
        let mut partial = test_config();
        partial.s3_endpoint = Some("http://seaweedfs:8333".into());
        assert!(partial.s3_configured());
        assert!(partial.validate().is_err());
        partial.media_encryption_key =
            Some(MediaEncryptionKey::from_hex(&"ab".repeat(32)).unwrap());
        assert!(partial.validate().is_ok());
    }
}
