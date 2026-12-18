//! The token checks, in their fixed order, with keys made for each test (ECDSA, which ring can generate).

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ring::rand::SystemRandom;
use ring::signature::{ECDSA_P256_SHA256_FIXED_SIGNING, ECDSA_P384_SHA384_FIXED_SIGNING, EcdsaKeyPair, KeyPair as _};
use serde_json::{Value, json};

use super::jwt::{self, Object};
use super::{Client, Failure, form_encode};
use crate::identity::OidcSettings;

const ISSUER: &str = "https://id.example.test";
const CLIENT: &str = "wordperch";
const NOW: i64 = 1_800_000_000;

struct Signer {
    pair: EcdsaKeyPair,
    kid: &'static str,
    alg: &'static str,
}

impl Signer {
    fn new(kid: &'static str, alg: &'static str) -> Self {
        let rng = SystemRandom::new();
        let algorithm = if alg == "ES384" {
            &ECDSA_P384_SHA384_FIXED_SIGNING
        } else {
            &ECDSA_P256_SHA256_FIXED_SIGNING
        };
        let pkcs8 = EcdsaKeyPair::generate_pkcs8(algorithm, &rng).unwrap();
        let pair = EcdsaKeyPair::from_pkcs8(algorithm, pkcs8.as_ref(), &rng).unwrap();
        Self { pair, kid, alg }
    }

    fn jwk(&self) -> Value {
        let point = self.pair.public_key().as_ref();
        let size = (point.len() - 1) / 2;
        json!({
            "kty": "EC",
            "kid": self.kid,
            "use": "sig",
            "crv": if self.alg == "ES384" { "P-384" } else { "P-256" },
            "x": URL_SAFE_NO_PAD.encode(&point[1..=size]),
            "y": URL_SAFE_NO_PAD.encode(&point[1 + size..]),
        })
    }

    fn sign_with(&self, header: &Value, claims: &Value) -> String {
        let signed = format!(
            "{}.{}",
            URL_SAFE_NO_PAD.encode(header.to_string()),
            URL_SAFE_NO_PAD.encode(claims.to_string())
        );
        let signature = self.pair.sign(&SystemRandom::new(), signed.as_bytes()).unwrap();
        format!("{signed}.{}", URL_SAFE_NO_PAD.encode(signature.as_ref()))
    }

    fn sign(&self, claims: &Value) -> String {
        self.sign_with(&json!({ "alg": self.alg, "kid": self.kid }), claims)
    }
}

fn id_claims() -> Value {
    json!({
        "iss": ISSUER,
        "sub": "account-1",
        "aud": CLIENT,
        "iat": NOW,
        "exp": NOW + 300,
        "nonce": "nonce-1",
    })
}

fn with(mut claims: Value, name: &str, value: Value) -> Value {
    claims[name] = value;
    claims
}

fn without(mut claims: Value, name: &str) -> Value {
    claims.as_object_mut().unwrap().remove(name);
    claims
}

fn object(value: &Value) -> Object {
    value.as_object().unwrap().clone()
}

/// Every check a sign-in's ID token goes through, as `Client::verify` runs them.
fn verify(keys: &[Value], token: &str, nonce: Option<&str>) -> Result<Object, Failure> {
    let parsed = jwt::parse(token)?;
    let candidates = jwt::candidates(keys, parsed.kid.as_deref(), parsed.algorithm);
    if !parsed.signed_by_any(&candidates) {
        return Err(Failure("oidc_signature_invalid"));
    }
    jwt::check_signed(&parsed.claims, ISSUER, CLIENT, NOW)?;
    jwt::check_id_token(&parsed.claims, NOW, nonce)?;
    Ok(parsed.claims)
}

fn check(claims: &Value) -> Result<Object, Failure> {
    let signer = Signer::new("k1", "ES256");
    verify(&[signer.jwk()], &signer.sign(claims), Some("nonce-1"))
}

#[test]
fn accepts_a_token_signed_by_the_providers_key() {
    for alg in ["ES256", "ES384"] {
        let signer = Signer::new("k1", alg);
        let claims = verify(&[signer.jwk()], &signer.sign(&id_claims()), Some("nonce-1")).unwrap();
        assert_eq!(claims["sub"], "account-1");
    }
}

#[test]
fn refuses_other_keys_and_altered_tokens() {
    let signer = Signer::new("k1", "ES256");
    let other = Signer::new("k1", "ES256");
    let token = other.sign(&id_claims());
    assert_eq!(
        verify(&[signer.jwk()], &token, Some("nonce-1")),
        Err(Failure("oidc_signature_invalid"))
    );
    // A key the token doesn't name isn't tried.
    let named = Signer::new("k2", "ES256");
    let token = named.sign(&id_claims());
    let mut renamed = named.jwk();
    renamed["kid"] = json!("k3");
    assert_eq!(
        verify(&[renamed], &token, Some("nonce-1")),
        Err(Failure("oidc_signature_invalid"))
    );
    // A key for another algorithm or use isn't tried either.
    let mut encryption = signer.jwk();
    encryption["use"] = json!("enc");
    let token = signer.sign(&id_claims());
    assert_eq!(
        verify(&[encryption], &token, Some("nonce-1")),
        Err(Failure("oidc_signature_invalid"))
    );
    let mut other_alg = signer.jwk();
    other_alg["alg"] = json!("ES384");
    assert_eq!(
        verify(&[other_alg], &token, Some("nonce-1")),
        Err(Failure("oidc_signature_invalid"))
    );
    // Claims changed after signing.
    let parts: Vec<&str> = token.split('.').collect();
    let forged = format!(
        "{}.{}.{}",
        parts[0],
        URL_SAFE_NO_PAD.encode(with(id_claims(), "sub", json!("account-2")).to_string()),
        parts[2]
    );
    assert_eq!(
        verify(&[signer.jwk()], &forged, Some("nonce-1")),
        Err(Failure("oidc_signature_invalid"))
    );
}

#[test]
fn refuses_unsigned_and_shared_secret_algorithms() {
    let signer = Signer::new("k1", "ES256");
    for alg in ["none", "HS256", "RS1", "EdDSA"] {
        let token = signer.sign_with(&json!({ "alg": alg, "kid": "k1" }), &id_claims());
        assert_eq!(
            jwt::parse(&token).map(drop),
            Err(Failure("oidc_algorithm_rejected")),
            "{alg}"
        );
    }
    let token = signer.sign_with(&json!({ "kid": "k1" }), &id_claims());
    assert_eq!(jwt::parse(&token).map(drop), Err(Failure("oidc_token_invalid")));
    let token = signer.sign_with(&json!({ "alg": "ES256", "crit": ["exp"] }), &id_claims());
    assert_eq!(jwt::parse(&token).map(drop), Err(Failure("oidc_token_invalid")));
    for shape in ["a.b", "a.b.c.d", "", "...."] {
        assert_eq!(
            jwt::parse(shape).map(drop),
            Err(Failure("oidc_token_invalid")),
            "{shape}"
        );
    }
}

#[test]
fn refuses_short_rsa_keys() {
    let short = json!({ "kty": "RSA", "kid": "r", "n": URL_SAFE_NO_PAD.encode([0xC1; 128]), "e": "AQAB" });
    let long = json!({ "kty": "RSA", "kid": "r", "n": URL_SAFE_NO_PAD.encode([0xC1; 256]), "e": "AQAB" });
    // Leading zero bytes don't count towards the key's size.
    let mut padded = vec![0_u8; 128];
    padded.extend([0xC1; 128]);
    let padded = json!({ "kty": "RSA", "kid": "r", "n": URL_SAFE_NO_PAD.encode(padded), "e": "AQAB" });
    let parsed =
        jwt::parse(&Signer::new("r", "ES256").sign_with(&json!({ "alg": "RS256", "kid": "r" }), &id_claims())).unwrap();
    assert_eq!(jwt::candidates(&[short, padded], Some("r"), parsed.algorithm).len(), 0);
    assert_eq!(jwt::candidates(&[long], Some("r"), parsed.algorithm).len(), 1);
}

#[test]
fn checks_issuer_audience_and_authorized_party() {
    assert!(check(&id_claims()).is_ok());
    let invalid = Err(Failure("oidc_token_invalid"));
    assert_eq!(
        check(&with(id_claims(), "iss", json!("https://other.example.test"))),
        invalid
    );
    assert_eq!(check(&with(id_claims(), "aud", json!("someone-else"))), invalid);
    assert_eq!(check(&without(id_claims(), "aud")), invalid);
    assert!(check(&with(id_claims(), "aud", json!([CLIENT]))).is_ok());
    // More than one audience: this client must be the authorized party.
    let shared = with(id_claims(), "aud", json!([CLIENT, "other"]));
    assert_eq!(check(&shared), invalid);
    assert_eq!(check(&with(shared.clone(), "azp", json!("other"))), invalid);
    assert!(check(&with(shared, "azp", json!(CLIENT))).is_ok());
}

#[test]
fn allows_two_minutes_of_clock_difference() {
    let invalid = Err(Failure("oidc_token_invalid"));
    let expired = Err(Failure("oidc_token_expired"));
    assert!(check(&with(id_claims(), "iat", json!(NOW + 120))).is_ok());
    assert_eq!(check(&with(id_claims(), "iat", json!(NOW + 121))), invalid);
    assert!(check(&with(id_claims(), "nbf", json!(NOW + 120))).is_ok());
    assert_eq!(check(&with(id_claims(), "nbf", json!(NOW + 121))), invalid);
    assert!(check(&with(id_claims(), "exp", json!(NOW - 119))).is_ok());
    assert_eq!(check(&with(id_claims(), "exp", json!(NOW - 120))), expired);
    assert_eq!(check(&without(id_claims(), "exp")), invalid);
    // A number written as a string isn't a time.
    assert_eq!(
        check(&with(id_claims(), "exp", json!((NOW + 300).to_string()))),
        invalid
    );
}

#[test]
fn checks_the_nonce_sent_with_the_sign_in() {
    let invalid = Err(Failure("oidc_token_invalid"));
    assert_eq!(check(&with(id_claims(), "nonce", json!("nonce-2"))), invalid);
    assert_eq!(check(&without(id_claims(), "nonce")), invalid);
    // A refresh's ID token has no nonce to check.
    let signer = Signer::new("k1", "ES256");
    let token = signer.sign(&without(id_claims(), "nonce"));
    assert!(verify(&[signer.jwk()], &token, None).is_ok());
}

fn logout_claims() -> Value {
    json!({
        "iss": ISSUER,
        "aud": CLIENT,
        "iat": NOW,
        "jti": "logout-1",
        "sub": "account-1",
        "events": { "http://schemas.openid.net/event/backchannel-logout": {} },
    })
}

fn logout(header: &Value, claims: &Value) -> Result<jwt::Logout, Failure> {
    jwt::check_logout(&object(header), &object(claims), ISSUER, NOW)
}

#[test]
fn checks_logout_tokens() {
    let header = json!({ "alg": "ES256", "typ": "logout+jwt" });
    let done = logout(&header, &logout_claims()).unwrap();
    assert_eq!(done.subject.as_deref(), Some("account-1"));
    assert_eq!(done.sid, None);
    assert_eq!(done.expires_at, NOW + 600 + 120);
    let invalid = Err(Failure("oidc_token_invalid"));
    for typ in ["JWT", "application/logout+jwt", "Application/JWT"] {
        assert!(logout(&json!({ "typ": typ }), &logout_claims()).is_ok(), "{typ}");
    }
    assert_eq!(logout(&json!({ "typ": "at+jwt" }), &logout_claims()), invalid);
    assert!(logout(&json!({}), &logout_claims()).is_ok());
    assert_eq!(logout(&header, &without(logout_claims(), "events")), invalid);
    assert_eq!(
        logout(&header, &with(logout_claims(), "events", json!({ "other": {} }))),
        invalid
    );
    assert_eq!(logout(&header, &with(logout_claims(), "nonce", json!("n"))), invalid);
    assert_eq!(logout(&header, &without(logout_claims(), "jti")), invalid);
    assert_eq!(logout(&header, &without(logout_claims(), "sub")), invalid);
    let by_session = with(without(logout_claims(), "sub"), "sid", json!("session-1"));
    assert_eq!(logout(&header, &by_session).unwrap().sid.as_deref(), Some("session-1"));
    assert_eq!(
        logout(&header, &with(logout_claims(), "iat", json!(NOW - 601))),
        Err(Failure("oidc_token_expired"))
    );
    assert_eq!(
        logout(&header, &with(logout_claims(), "exp", json!(NOW - 120))),
        Err(Failure("oidc_token_expired"))
    );
    let later = logout(&header, &with(logout_claims(), "exp", json!(NOW + 3600))).unwrap();
    assert_eq!(later.expires_at, NOW + 3600 + 120);
}

#[test]
fn reads_claim_values_along_a_path() {
    let claims = object(&json!({
        "groups": ["readers", "owners", "readers", 7],
        "scope": "a  b a",
        "realm_access": { "roles": ["admin"] },
    }));
    assert_eq!(jwt::claim_values(&claims, "groups"), ["readers", "owners"]);
    assert_eq!(jwt::claim_values(&claims, "scope"), ["a", "b"]);
    assert_eq!(jwt::claim_values(&claims, "realm_access.roles"), ["admin"]);
    assert_eq!(jwt::claim_values(&claims, "missing.path"), Vec::<String>::new());
}

fn settings(readers: &[&str], admins: &[&str]) -> OidcSettings {
    OidcSettings::new(
        ISSUER.into(),
        CLIENT.into(),
        None,
        "Example".into(),
        "https://books.example.test/api/v2/auth/oidc/callback".into(),
        vec!["openid".into(), "profile".into(), "email".into()],
        "groups".into(),
        readers.iter().map(|&r| r.to_owned()).collect(),
        admins.iter().map(|&a| a.to_owned()).collect(),
        false,
        900,
        3600,
    )
    .unwrap()
}

#[test]
fn maps_groups_to_roles() {
    let claims = |groups: &[&str]| object(&json!({ "groups": groups }));
    let open = Client::new(settings(&[], &["owners"]));
    assert_eq!(open.role(&claims(&["owners"])), Some("administrator"));
    assert_eq!(open.role(&claims(&[])), Some("reader"));
    let closed = Client::new(settings(&["readers"], &[]));
    assert_eq!(closed.role(&claims(&["owners"])), None);
    assert_eq!(closed.role(&claims(&["readers"])), Some("reader"));
}

#[tokio::test]
async fn an_unknown_key_is_not_fetched_again_within_a_minute() {
    let signer = Signer::new("k1", "ES256");
    let client = Client::new(settings(&[], &[]));
    client.prime(ISSUER, vec![signer.jwk()]).await;
    let endpoints = client.discovery().await.unwrap();
    let now = || NOW;
    let claims = client
        .verify(&signer.sign(&id_claims()), &endpoints, Some("nonce-1"), &now)
        .await
        .unwrap();
    assert_eq!(claims["sub"], "account-1");
    // Rotated: the cached set was fetched under a minute ago, so the provider isn't asked (it can't be, here).
    let rotated = Signer::new("k2", "ES256");
    assert_eq!(
        client
            .verify(&rotated.sign(&id_claims()), &endpoints, Some("nonce-1"), &now)
            .await,
        Err(Failure("oidc_signature_invalid"))
    );
}

#[test]
fn encodes_forms_as_java_does() {
    assert_eq!(form_encode("openid profile email"), "openid+profile+email");
    assert_eq!(form_encode("a.b-c*d_e~f"), "a.b-c*d_e%7Ef");
    assert_eq!(
        form_encode("https://books.example.test/cb?x=1&y=é"),
        "https%3A%2F%2Fbooks.example.test%2Fcb%3Fx%3D1%26y%3D%C3%A9"
    );
}
