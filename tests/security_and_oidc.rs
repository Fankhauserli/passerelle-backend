use axum::extract::State;
use axum::routing::get;
use axum::{Json, Router};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use chrono::{Duration, Utc};
use ed25519_dalek::pkcs8::EncodePrivateKey as EdEncodePrivateKey;
use ed25519_dalek::SigningKey as EdSigningKey;
use jsonwebtoken::{encode, Algorithm, EncodingKey, Header};
use p256::ecdsa::SigningKey as P256SigningKey;
use passerelle_backend::auth::oidc::{JwksClient, OidcDiscovery, OidcService};
use passerelle_backend::config::Config;
use rand::rngs::OsRng;
use rsa::pkcs1::EncodeRsaPrivateKey;
use rsa::traits::PublicKeyParts;
use rsa::RsaPrivateKey;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use tokio::net::TcpListener;
use tokio::sync::RwLock;

#[derive(Clone)]
struct MockJwksState {
    keys: Arc<RwLock<Vec<Value>>>,
    fetches: Arc<AtomicUsize>,
}

async fn jwks_endpoint(State(state): State<MockJwksState>) -> Json<Value> {
    state.fetches.fetch_add(1, Ordering::SeqCst);
    let keys = state.keys.read().await.clone();
    Json(json!({ "keys": keys }))
}

async fn start_mock_jwks(initial_keys: Vec<Value>) -> (String, MockJwksState) {
    let state = MockJwksState {
        keys: Arc::new(RwLock::new(initial_keys)),
        fetches: Arc::new(AtomicUsize::new(0)),
    };
    let app = Router::new()
        .route("/oauth/v2/keys", get(jwks_endpoint))
        .with_state(state.clone());

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });

    (format!("http://{addr}"), state)
}

fn rsa_jwk_and_encoding_key(kid: &str) -> (Value, EncodingKey) {
    let priv_key = RsaPrivateKey::new(&mut OsRng, 2048).unwrap();
    let pem = priv_key.to_pkcs1_pem(rsa::pkcs1::LineEnding::LF).unwrap();
    let enc = EncodingKey::from_rsa_pem(pem.as_bytes()).unwrap();
    let n = URL_SAFE_NO_PAD.encode(priv_key.n().to_bytes_be());
    let e = URL_SAFE_NO_PAD.encode(priv_key.e().to_bytes_be());
    let jwk = json!({
        "kty": "RSA",
        "use": "sig",
        "alg": "RS256",
        "kid": kid,
        "n": n,
        "e": e,
    });
    (jwk, enc)
}

fn es256_jwk_and_encoding_key(kid: &str) -> (Value, EncodingKey) {
    let sk = P256SigningKey::random(&mut OsRng);
    let pkcs8 = sk.to_pkcs8_der().unwrap();
    let enc = EncodingKey::from_ec_der(pkcs8.as_bytes());
    let vk = sk.verifying_key();
    let pt = vk.to_encoded_point(false);
    let x = URL_SAFE_NO_PAD.encode(pt.x().unwrap());
    let y = URL_SAFE_NO_PAD.encode(pt.y().unwrap());
    let jwk = json!({
        "kty": "EC",
        "crv": "P-256",
        "use": "sig",
        "alg": "ES256",
        "kid": kid,
        "x": x,
        "y": y,
    });
    (jwk, enc)
}

fn eddsa_jwk_and_encoding_key(kid: &str) -> (Value, EncodingKey) {
    let sk = EdSigningKey::generate(&mut OsRng);
    let pkcs8 = sk.to_pkcs8_der().unwrap();
    let enc = EncodingKey::from_ed_der(pkcs8.as_bytes());
    let x = URL_SAFE_NO_PAD.encode(sk.verifying_key().to_bytes());
    let jwk = json!({
        "kty": "OKP",
        "crv": "Ed25519",
        "use": "sig",
        "alg": "EdDSA",
        "kid": kid,
        "x": x,
    });
    (jwk, enc)
}

fn make_config(issuer: &str) -> Arc<Config> {
    Arc::new(Config {
        db_conn_string: "postgres://localhost/test".into(),
        port: 8080,
        oidc_issuer: issuer.into(),
        oidc_project_id: "proj-passerelle".into(),
        oidc_client_id: "web-client".into(),
        oidc_client_secret: "secret".into(),
        oidc_mobile_client_id: "mobile-client".into(),
        oidc_redirect_url: "https://passerelle.voyagera.ch/auth/callback".into(),
        frontend_origin: "https://passerelle.voyagera.ch".into(),
        allowed_origins: vec!["https://passerelle.voyagera.ch".into()],
        cookie_secure: true,
        media_root: PathBuf::from("/data/media"),
        session_secret: "s".repeat(64),
        sync_admin_token: "t".repeat(64),
        require_project_role: true,
        required_roles: vec!["student".into(), "admin".into()],
        session_ttl_days: 14,
        oidc_state_ttl_minutes: 5,
    })
}

fn make_oidc(issuer: &str, min_refresh: std::time::Duration) -> OidcService {
    let cfg = make_config(issuer);
    let disc = OidcDiscovery {
        issuer: issuer.into(),
        authorization_endpoint: format!("{issuer}/oauth/v2/authorize"),
        token_endpoint: format!("{issuer}/oauth/v2/token"),
        jwks_uri: format!("{issuer}/oauth/v2/keys"),
        end_session_endpoint: None,
        userinfo_endpoint: None,
    };
    let jwks = JwksClient::new(reqwest::Client::new(), Some(disc.jwks_uri.clone()))
        .with_min_refresh_interval(min_refresh);
    OidcService::with_discovery_and_jwks(cfg, disc, jwks)
}

fn base_claims(issuer: &str, aud: &str, exp_offset_secs: i64) -> Value {
    let now = Utc::now().timestamp();
    json!({
        "iss": issuer,
        "aud": aud,
        "sub": "user-42",
        "email": "linus@example.ch",
        "iat": now,
        "nbf": now - 5,
        "exp": (Utc::now() + Duration::seconds(exp_offset_secs)).timestamp(),
        "urn:zitadel:iam:org:project:proj-passerelle:roles": {
            "student": { "org1": "voyagera.ch" }
        }
    })
}

#[tokio::test]
async fn verifies_rs256_es256_eddsa_and_extracts_project_roles() {
    let (rsa_jwk, rsa_key) = rsa_jwk_and_encoding_key("rsa-1");
    let (ec_jwk, ec_key) = es256_jwk_and_encoding_key("ec-1");
    let (ed_jwk, ed_key) = eddsa_jwk_and_encoding_key("ed-1");

    let (issuer, _state) = start_mock_jwks(vec![rsa_jwk, ec_jwk, ed_jwk]).await;
    let oidc = make_oidc(&issuer, std::time::Duration::from_secs(0));
    let auds = oidc.bearer_audiences();

    for (alg, kid, key) in [
        (Algorithm::RS256, "rsa-1", &rsa_key),
        (Algorithm::ES256, "ec-1", &ec_key),
        (Algorithm::EdDSA, "ed-1", &ed_key),
    ] {
        let mut h = Header::new(alg);
        h.kid = Some(kid.into());
        let claims = base_claims(&issuer, "proj-passerelle", 300);
        let token = encode(&h, &claims, key).unwrap();
        let verified = oidc.verify_jwt(&token, &auds, None).await.unwrap();
        assert_eq!(verified.sub, "user-42");
        assert_eq!(verified.roles, vec!["student".to_string()]);
    }
}

#[tokio::test]
async fn rejects_hs256_none_bad_iss_bad_aud_expired_and_nonce_mismatch() {
    let (rsa_jwk, rsa_key) = rsa_jwk_and_encoding_key("rsa-1");
    let (issuer, _state) = start_mock_jwks(vec![rsa_jwk]).await;
    let oidc = make_oidc(&issuer, std::time::Duration::from_secs(0));
    let auds = oidc.bearer_audiences();

    // HS256 rejected
    let mut hs_header = Header::new(Algorithm::HS256);
    hs_header.kid = Some("rsa-1".into());
    let hs_token = encode(
        &hs_header,
        &base_claims(&issuer, "proj-passerelle", 300),
        &EncodingKey::from_secret(b"supersecret"),
    )
    .unwrap();
    assert!(oidc.verify_jwt(&hs_token, &auds, None).await.is_err());

    // alg: none forged token rejected
    let none_hdr = URL_SAFE_NO_PAD.encode(r#"{"alg":"none","typ":"JWT","kid":"rsa-1"}"#);
    let none_pay = URL_SAFE_NO_PAD
        .encode(serde_json::to_vec(&base_claims(&issuer, "proj-passerelle", 300)).unwrap());
    let none_token = format!("{none_hdr}.{none_pay}.");
    assert!(oidc.verify_jwt(&none_token, &auds, None).await.is_err());

    // Wrong issuer
    let mut h = Header::new(Algorithm::RS256);
    h.kid = Some("rsa-1".into());
    let bad_iss = encode(
        &h,
        &base_claims("https://evil.example", "proj-passerelle", 300),
        &rsa_key,
    )
    .unwrap();
    assert!(oidc.verify_jwt(&bad_iss, &auds, None).await.is_err());

    // Wrong audience
    let bad_aud = encode(&h, &base_claims(&issuer, "other-proj", 300), &rsa_key).unwrap();
    assert!(oidc.verify_jwt(&bad_aud, &auds, None).await.is_err());

    // Expired
    let expired = encode(&h, &base_claims(&issuer, "proj-passerelle", -600), &rsa_key).unwrap();
    assert!(oidc.verify_jwt(&expired, &auds, None).await.is_err());

    // Nonce mismatch
    let mut with_nonce = base_claims(&issuer, "web-client", 300);
    with_nonce["nonce"] = json!("expected-nonce");
    let nonce_tok = encode(&h, &with_nonce, &rsa_key).unwrap();
    assert!(oidc
        .verify_jwt(&nonce_tok, &["web-client".into()], Some("wrong-nonce"))
        .await
        .is_err());
    assert!(oidc
        .verify_jwt(&nonce_tok, &["web-client".into()], Some("expected-nonce"))
        .await
        .is_ok());
}

#[tokio::test]
async fn unknown_kid_triggers_jwks_refresh_for_key_rotation() {
    let (jwk1, key1) = rsa_jwk_and_encoding_key("kid-old");
    let (issuer, jwks_state) = start_mock_jwks(vec![jwk1]).await;
    let oidc = make_oidc(&issuer, std::time::Duration::from_secs(0));
    let auds = oidc.bearer_audiences();

    // Prime cache with kid-old
    let mut h1 = Header::new(Algorithm::RS256);
    h1.kid = Some("kid-old".into());
    let t1 = encode(&h1, &base_claims(&issuer, "proj-passerelle", 300), &key1).unwrap();
    assert!(oidc.verify_jwt(&t1, &auds, None).await.is_ok());
    assert_eq!(jwks_state.fetches.load(Ordering::SeqCst), 1);

    // Rotate key on mock provider
    let (jwk2, key2) = rsa_jwk_and_encoding_key("kid-new");
    jwks_state.keys.write().await.push(jwk2);

    // Token signed with kid-new triggers refresh and succeeds
    let mut h2 = Header::new(Algorithm::RS256);
    h2.kid = Some("kid-new".into());
    let t2 = encode(&h2, &base_claims(&issuer, "proj-passerelle", 300), &key2).unwrap();
    let verified = oidc.verify_jwt(&t2, &auds, None).await.unwrap();
    assert_eq!(verified.sub, "user-42");
    assert_eq!(jwks_state.fetches.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn unnamespaced_groups_yield_empty_roles_fail_closed() {
    let (rsa_jwk, rsa_key) = rsa_jwk_and_encoding_key("rsa-1");
    let (issuer, _state) = start_mock_jwks(vec![rsa_jwk]).await;
    let oidc = make_oidc(&issuer, std::time::Duration::from_secs(0));
    let auds = oidc.bearer_audiences();

    let now = Utc::now().timestamp();
    let claims = json!({
        "iss": issuer,
        "aud": "proj-passerelle",
        "sub": "user-evil",
        "groups": ["admin", "student"],
        "roles": ["admin"],
        "iat": now,
        "exp": now + 300,
    });
    let mut h = Header::new(Algorithm::RS256);
    h.kid = Some("rsa-1".into());
    let tok = encode(&h, &claims, &rsa_key).unwrap();
    let verified = oidc.verify_jwt(&tok, &auds, None).await.unwrap();
    assert!(verified.roles.is_empty());
}
