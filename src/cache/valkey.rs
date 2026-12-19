use redis::aio::ConnectionManager;
use redis::{AsyncCommands, Script};
use serde::de::DeserializeOwned;
use serde::Serialize;

pub const DEFAULT_CACHE_TTL_SECS: u64 = 300; // 5 min for shared curriculum payloads

#[derive(Clone)]
pub struct ValkeyCache {
    conn: ConnectionManager,
}

impl ValkeyCache {
    /// Connect to Valkey from `VALKEY_URL` OR `(VALKEY_ADDRS, VALKEY_PASSWORD)`.
    /// Returns `None` gracefully when unconfigured or temporarily unreachable.
    pub async fn connect_optional(
        valkey_url: Option<&str>,
        valkey_addrs: Option<&str>,
        valkey_password: Option<&str>,
    ) -> Option<Self> {
        let url = build_valkey_url(valkey_url, valkey_addrs, valkey_password)?;
        let client = match redis::Client::open(url.as_str()) {
            Ok(c) => c,
            Err(e) => {
                tracing::warn!(error = %e, "invalid Valkey URL; falling back to in-memory/Postgres");
                return None;
            }
        };
        match tokio::time::timeout(
            std::time::Duration::from_secs(3),
            ConnectionManager::new(client),
        )
        .await
        {
            Ok(Ok(conn)) => {
                tracing::info!("Valkey cache & distributed rate limiter connected");
                Some(Self { conn })
            }
            Ok(Err(e)) => {
                tracing::warn!(error = %e, "Valkey connect failed; falling back to in-memory/Postgres");
                None
            }
            Err(_) => {
                tracing::warn!("Valkey connect timed out; falling back to in-memory/Postgres");
                None
            }
        }
    }

    /// Read a shared curriculum payload from Valkey.
    /// NEVER store personal user-scoped data under shared keys!
    pub async fn get_json<T: DeserializeOwned>(&self, key: &str) -> Option<T> {
        let mut conn = self.conn.clone();
        let raw: Option<String> = conn.get(key).await.ok()?;
        serde_json::from_str(&raw?).ok()
    }

    /// Write a shared curriculum payload to Valkey with TTL (default 5 min).
    pub async fn set_json<T: Serialize>(&self, key: &str, value: &T, ttl_secs: u64) {
        let Ok(raw) = serde_json::to_string(value) else {
            return;
        };
        let mut conn = self.conn.clone();
        let _: Result<(), _> = conn.set_ex(key, raw, ttl_secs).await;
    }

    /// Invalidate all shared curriculum keys after `/api/admin/sync/content`.
    pub async fn invalidate_curriculum(&self) -> usize {
        let mut conn = self.conn.clone();
        let mut deleted = 0usize;
        let mut cursor: u64 = 0;
        loop {
            let res: Result<(u64, Vec<String>), _> = redis::cmd("SCAN")
                .arg(cursor)
                .arg("MATCH")
                .arg("curriculum:*")
                .arg("COUNT")
                .arg(200)
                .query_async(&mut conn)
                .await;
            let Ok((next_cursor, keys)) = res else {
                break;
            };
            if !keys.is_empty() {
                let _: Result<(), _> = conn.del(&keys).await;
                deleted += keys.len();
            }
            cursor = next_cursor;
            if cursor == 0 {
                break;
            }
        }
        deleted
    }

    /// Atomic sliding fixed-window rate limiter via Lua `INCR` + `EXPIRE`.
    /// Returns `Some(Ok(()))` if allowed, `Some(Err(retry_after_secs))` if rate-limited,
    /// or `None` if Valkey is unreachable (caller falls back to in-memory limiter).
    pub async fn check_rate_limit(
        &self,
        key: &str,
        max_per_minute: u32,
    ) -> Option<Result<(), u64>> {
        let script = Script::new(
            r#"
            local current = redis.call("INCR", KEYS[1])
            if current == 1 then
                redis.call("EXPIRE", KEYS[1], ARGV[1])
            end
            local ttl = redis.call("TTL", KEYS[1])
            return {current, ttl}
            "#,
        );
        let mut conn = self.conn.clone();
        let rl_key = format!("rl:{key}");
        let res: Result<(i64, i64), _> =
            script.key(rl_key).arg(60i64).invoke_async(&mut conn).await;

        let Ok((count, ttl)) = res else {
            return None;
        };
        if count > max_per_minute as i64 {
            Some(Err(ttl.max(1) as u64))
        } else {
            Some(Ok(()))
        }
    }
}

pub fn build_valkey_url(
    valkey_url: Option<&str>,
    valkey_addrs: Option<&str>,
    valkey_password: Option<&str>,
) -> Option<String> {
    if let Some(u) = valkey_url.map(str::trim).filter(|s| !s.is_empty()) {
        return Some(u.to_string());
    }
    let first_addr =
        valkey_addrs.and_then(|s| s.split(',').map(str::trim).find(|a| !a.is_empty()))?;
    let host_port = first_addr
        .strip_prefix("redis://")
        .or_else(|| first_addr.strip_prefix("rediss://"))
        .unwrap_or(first_addr);
    let scheme = if first_addr.starts_with("rediss://") {
        "rediss"
    } else {
        "redis"
    };
    if let Some(pw) = valkey_password.filter(|p| !p.is_empty()) {
        let encoded_pw = url::form_urlencoded::byte_serialize(pw.as_bytes()).collect::<String>();
        Some(format!("{scheme}://:{encoded_pw}@{host_port}"))
    } else {
        Some(format!("{scheme}://{host_port}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_valkey_url_from_addrs_and_encodes_password() {
        assert_eq!(
            build_valkey_url(Some("redis://valkey:6379/1"), None, None).as_deref(),
            Some("redis://valkey:6379/1")
        );
        assert_eq!(
            build_valkey_url(
                None,
                Some("passerelle-valkey:6379,other:6379"),
                Some("p@ss/w:rd")
            )
            .as_deref(),
            Some("redis://:p%40ss%2Fw%3Ard@passerelle-valkey:6379")
        );
        assert_eq!(build_valkey_url(None, None, None), None);
    }

    #[tokio::test]
    async fn gracefully_returns_none_when_unset_or_unreachable() {
        assert!(ValkeyCache::connect_optional(None, None, None)
            .await
            .is_none());
        assert!(
            ValkeyCache::connect_optional(Some("redis://127.0.0.1:1"), None, None)
                .await
                .is_none()
        );
    }
}
