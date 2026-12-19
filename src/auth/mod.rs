pub mod middleware;
pub mod oidc;
pub mod session;

use crate::config::Config;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::sync::Arc;
use subtle::ConstantTimeEq;
use uuid::Uuid;

pub use middleware::{RequireAdminSync, RequireUser};
pub use oidc::{JwksClient, OidcDiscovery, OidcService};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthMethod {
    Cookie,
    BearerJwt,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthUser {
    pub id: Uuid,
    pub zitadel_sub: String,
    pub email: Option<String>,
    pub display_name: Option<String>,
    pub roles: Vec<String>,
    #[serde(skip)]
    pub auth_method: Option<AuthMethod>,
    #[serde(skip)]
    pub session_id: Option<Uuid>,
}

/// Strictly extract Zitadel project-scoped roles from:
/// `urn:zitadel:iam:org:project:{project_id}:roles`
/// NEVER trusts unnamespaced `groups`, `role`, or `roles` claims alone!
pub fn extract_project_roles(claims: &serde_json::Value, project_id: &str) -> Vec<String> {
    if project_id.trim().is_empty() {
        return Vec::new();
    }
    let claim_key = format!("urn:zitadel:iam:org:project:{project_id}:roles");
    let mut roles = BTreeSet::new();

    if let Some(val) = claims.get(&claim_key) {
        if let Some(obj) = val.as_object() {
            // Zitadel encodes project roles as `{ "role_key": { "<org_id>": "<org_domain>" } }`
            for key in obj.keys() {
                if !key.trim().is_empty() {
                    roles.insert(key.trim().to_string());
                }
            }
        } else if let Some(arr) = val.as_array() {
            for item in arr {
                if let Some(s) = item.as_str() {
                    if !s.trim().is_empty() {
                        roles.insert(s.trim().to_string());
                    }
                }
            }
        }
    }

    roles.into_iter().collect()
}

pub fn has_required_role(user_roles: &[String], required_roles: &[String]) -> bool {
    if required_roles.is_empty() {
        return false;
    }
    user_roles
        .iter()
        .any(|r| required_roles.iter().any(|req| req == r))
}

/// Constant-time comparison of presented sync admin token against configured secret.
/// Compares SHA-256 digests so token length does not leak via timing.
pub fn verify_sync_token_ct(presented: &str, expected: &str) -> bool {
    if presented.is_empty() || expected.is_empty() {
        return false;
    }
    let presented_hash = Sha256::digest(presented.as_bytes());
    let expected_hash = Sha256::digest(expected.as_bytes());
    presented_hash.ct_eq(&expected_hash).into()
}

#[derive(Clone)]
pub struct AuthState {
    pub config: Arc<Config>,
    pub oidc: Arc<OidcService>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn extract_project_roles_ignores_unnamespaced_groups() {
        let claims = json!({
            "sub": "user-1",
            "groups": ["admin", "student"],
            "roles": ["admin"],
            "role": "admin",
            "urn:zitadel:iam:org:project:other-project:roles": {
                "admin": { "org1": "voyagera.ch" }
            }
        });
        assert!(extract_project_roles(&claims, "passerelle-proj").is_empty());
    }

    #[test]
    fn extract_project_roles_reads_exact_zitadel_project_claim() {
        let claims = json!({
            "sub": "user-1",
            "urn:zitadel:iam:org:project:passerelle-proj:roles": {
                "passerelle:user": { "org1": "voyagera.ch" },
                "passerelle:admin": { "org1": "voyagera.ch" }
            }
        });
        assert_eq!(
            extract_project_roles(&claims, "passerelle-proj"),
            vec![
                "passerelle:admin".to_string(),
                "passerelle:user".to_string()
            ]
        );
    }

    #[test]
    fn constant_time_sync_token_check() {
        let secret = "a".repeat(48);
        assert!(verify_sync_token_ct(&secret, &secret));
        assert!(!verify_sync_token_ct(&"b".repeat(48), &secret));
        assert!(!verify_sync_token_ct("short", &secret));
        assert!(!verify_sync_token_ct("", &secret));
        assert!(!verify_sync_token_ct(&secret, ""));
    }

    #[test]
    fn role_check_requires_match() {
        let req = vec!["passerelle:user".into(), "passerelle:admin".into()];
        assert!(has_required_role(&["passerelle:user".into()], &req));
        assert!(has_required_role(&["passerelle:admin".into()], &req));
        assert!(!has_required_role(&["admin".into()], &req)); // unnamespaced rejected!
        assert!(!has_required_role(&["viewer".into()], &req));
        assert!(!has_required_role(&[], &req));
    }
}
