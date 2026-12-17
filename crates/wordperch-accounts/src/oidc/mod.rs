//! An OpenID Connect relying party for the authorization-code flow with PKCE, as Kotlin's `auth/OpenIdConnect.kt`
//! is one: discovery, the authorization request, the code exchange, refresh-token grants and back-channel logout
//! tokens. Its refusals are Kotlin's codes, checked in Kotlin's order.
//!
//! Each [`Client`] keeps the provider's discovery document and keys for an hour, and fetches the keys again (at most
//! once a minute) when a token names a key it doesn't know, as Kotlin does. Requests use rustls with the web's root
//! certificates, never follow redirects, and give up after 10 seconds connecting or 15 seconds in all.

pub mod jwt;

use std::fmt::Write as _;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use base64::Engine as _;
use serde_json::Value;
use tokio::sync::Mutex;

use crate::identity::{OidcSettings, endpoint, normal_email, primitive_content};
use jwt::{Object, text};
use wordperch_domain::kotlin;

pub use jwt::Logout;

/// A refusal, as Kotlin's `OidcFailure(reason)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Failure(pub &'static str);

const CACHE: Duration = Duration::from_hours(1);
const REFRESH: Duration = Duration::from_secs(60);
const MAX_RESPONSE: usize = 256 * 1024;

/// Who the provider says signed in, and the role their claims map to.
#[derive(Clone, PartialEq, Eq)]
pub struct Identity {
    pub issuer: String,
    pub subject: String,
    /// "administrator", "reader", or `None` when the claims grant neither.
    pub role: Option<&'static str>,
    /// The provider's session ID, for a back-channel logout that names the session.
    pub sid: Option<String>,
    pub refresh_token: Option<String>,
    /// The account's email, only when the provider verified it, in lower case.
    pub email: Option<String>,
    /// The role claim's values, such as the account's groups.
    pub groups: Vec<String>,
}

impl std::fmt::Debug for Identity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Identity(issuer={}, subject={}, role={:?})",
            self.issuer, self.subject, self.role
        )
    }
}

/// What the provider said when a sign-in's refresh token was used.
#[derive(Debug)]
pub enum Refresh {
    /// The provider no longer honours the sign-in.
    Rejected,
    /// The provider couldn't be asked just now.
    Unavailable,
    /// Still valid; `claims` is `None` when no new ID token came to read the role from.
    Renewed {
        refresh_token: Option<String>,
        claims: Option<Object>,
    },
}

/// Where to send the browser, with the values the callback must find again.
#[derive(Debug)]
pub struct Authorization {
    pub url: String,
    pub state: String,
    pub nonce: String,
    pub code_verifier: String,
}

#[derive(Debug, Clone)]
struct Discovery {
    issuer: String,
    authorization: String,
    token: String,
    jwks: String,
}

#[derive(Debug, Default)]
struct Cache {
    discovered: Option<(Discovery, Instant)>,
    keys: Option<(Vec<Value>, Instant)>,
}

/// One provider's relying party.
#[derive(Debug)]
pub struct Client {
    pub settings: OidcSettings,
    cache: Mutex<Cache>,
}

/// The HTTP client every provider shares: rustls with ring and the web's roots, no redirects, no proxies.
fn http() -> Result<&'static reqwest::Client, Failure> {
    static CLIENT: OnceLock<Option<reqwest::Client>> = OnceLock::new();
    CLIENT
        .get_or_init(|| {
            #[expect(
                deprecated,
                reason = "ring is the provider the workspace uses; aws-lc-rs is refused by cargo deny"
            )]
            let provider = Arc::new(rustls::crypto::ring::default_provider());
            let roots = rustls::RootCertStore {
                roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
            };
            let tls = rustls::ClientConfig::builder_with_provider(provider)
                .with_safe_default_protocol_versions()
                .ok()?
                .with_root_certificates(roots)
                .with_no_client_auth();
            reqwest::Client::builder()
                .tls_backend_preconfigured(tls)
                .redirect(reqwest::redirect::Policy::none())
                .connect_timeout(Duration::from_secs(10))
                .no_proxy()
                .build()
                .ok()
        })
        .as_ref()
        .ok_or(Failure("oidc_unavailable"))
}

/// Java's `URLEncoder.encode(value, UTF_8)`: letters, digits and `.-*_` as they are, a space as `+`, the rest
/// percent-encoded in upper case.
pub fn form_encode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for b in value.bytes() {
        match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'.' | b'-' | b'*' | b'_' => out.push(char::from(b)),
            b' ' => out.push('+'),
            _ => {
                let _ = write!(out, "%{b:02X}");
            }
        }
    }
    out
}

fn form(fields: &[(&str, &str)]) -> String {
    fields
        .iter()
        .map(|(k, v)| format!("{}={}", form_encode(k), form_encode(v)))
        .collect::<Vec<_>>()
        .join("&")
}

/// Kotlin's `parse`: a JSON object in strict UTF-8, or `oidc_unavailable`.
fn parse(bytes: &[u8]) -> Result<Object, Failure> {
    let text = std::str::from_utf8(bytes).map_err(|_| Failure("oidc_unavailable"))?;
    match serde_json::from_str::<Value>(text) {
        Ok(Value::Object(map)) => Ok(map),
        _ => Err(Failure("oidc_unavailable")),
    }
}

async fn send(request: reqwest::RequestBuilder) -> Result<(u16, Vec<u8>), Failure> {
    let mut response = request
        .timeout(Duration::from_secs(15))
        .send()
        .await
        .map_err(|_| Failure("oidc_unavailable"))?;
    let status = response.status().as_u16();
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| Failure("oidc_unavailable"))? {
        body.extend_from_slice(&chunk);
        if body.len() > MAX_RESPONSE {
            return Err(Failure("oidc_unavailable"));
        }
    }
    Ok((status, body))
}

async fn get_json(url: &str) -> Result<Object, Failure> {
    let (status, body) = send(http()?.get(url).header("Accept", "application/json")).await?;
    if !(200..=299).contains(&status) {
        return Err(Failure("oidc_unavailable"));
    }
    parse(&body)
}

/// A new random value: 32 bytes, unpadded base64url.
fn random_token() -> Result<String, Failure> {
    wordperch_crypto::tokens::secret_token().map_err(|_| Failure("oidc_unavailable"))
}

impl Client {
    pub fn new(settings: OidcSettings) -> Self {
        Self {
            settings,
            cache: Mutex::default(),
        }
    }

    /// The provider's discovery document, checked against the configured issuer (OpenID Connect Discovery 4.3).
    async fn discovery(&self) -> Result<Discovery, Failure> {
        let mut cache = self.cache.lock().await;
        if let Some((found, at)) = &cache.discovered
            && at.elapsed() < CACHE
        {
            return Ok(found.clone());
        }
        let document = get_json(&format!(
            "{}/.well-known/openid-configuration",
            self.settings.issuer.trim_end_matches('/')
        ))
        .await?;
        let field = |name: &str| {
            document
                .get(name)
                .and_then(primitive_content)
                .ok_or(Failure("oidc_unavailable"))
        };
        let found = Discovery {
            issuer: field("issuer")?,
            authorization: field("authorization_endpoint")?,
            token: field("token_endpoint")?,
            jwks: field("jwks_uri")?,
        };
        if found.issuer != self.settings.issuer {
            return Err(Failure("oidc_issuer_mismatch"));
        }
        for address in [&found.authorization, &found.token, &found.jwks] {
            if !endpoint(address, self.settings.allow_http) {
                return Err(Failure("oidc_misconfigured"));
            }
        }
        if let Some(Value::Array(methods)) = document.get("code_challenge_methods_supported")
            && !methods.iter().any(|m| primitive_content(m).as_deref() == Some("S256"))
        {
            return Err(Failure("oidc_pkce_unsupported"));
        }
        cache.discovered = Some((found.clone(), Instant::now()));
        Ok(found)
    }

    /// Asks the provider for its discovery document now, as saving the owner's settings does.
    pub async fn check(&self) -> Result<(), Failure> {
        self.discovery().await.map(drop)
    }

    /// Where to send the browser to sign in.
    pub async fn authorization(&self) -> Result<Authorization, Failure> {
        let endpoint = self.discovery().await?.authorization;
        let state = random_token()?;
        let nonce = random_token()?;
        let code_verifier = random_token()?;
        let challenge = wordperch_crypto::tokens::pkce_challenge(&code_verifier);
        let scope = self.settings.scopes.join(" ");
        let query = form(&[
            ("response_type", "code"),
            ("client_id", &self.settings.client_id),
            ("redirect_uri", &self.settings.redirect_uri),
            ("scope", &scope),
            ("state", &state),
            ("nonce", &nonce),
            ("code_challenge", &challenge),
            ("code_challenge_method", "S256"),
        ]);
        let joiner = if endpoint.contains('?') { '&' } else { '?' };
        Ok(Authorization {
            url: format!("{endpoint}{joiner}{query}"),
            state,
            nonce,
            code_verifier,
        })
    }

    async fn token_request(&self, endpoints: &Discovery, fields: &[(&str, &str)]) -> Result<(u16, Vec<u8>), Failure> {
        let mut fields = fields.to_vec();
        let mut request = http()?
            .post(&endpoints.token)
            .header("Content-Type", "application/x-www-form-urlencoded")
            .header("Accept", "application/json");
        if let Some(secret) = &self.settings.client_secret {
            // client_secret_basic: both parts are form-encoded before joining (RFC 6749 2.3.1).
            let pair = format!("{}:{}", form_encode(&self.settings.client_id), form_encode(secret));
            request = request.header(
                "Authorization",
                format!("Basic {}", base64::engine::general_purpose::STANDARD.encode(pair)),
            );
        } else {
            fields.push(("client_id", &self.settings.client_id));
        }
        send(request.body(form(&fields))).await
    }

    /// Trades the one-time code for an ID token and returns who it names, after every check passes.
    pub async fn complete(
        &self,
        code: &str,
        code_verifier: &str,
        nonce: &str,
        now: impl Fn() -> i64,
    ) -> Result<Identity, Failure> {
        let endpoints = self.discovery().await?;
        let (status, body) = self
            .token_request(
                &endpoints,
                &[
                    ("grant_type", "authorization_code"),
                    ("code", code),
                    ("redirect_uri", &self.settings.redirect_uri),
                    ("code_verifier", code_verifier),
                ],
            )
            .await?;
        if !(200..=299).contains(&status) {
            return Err(Failure("oidc_code_rejected"));
        }
        let body = parse(&body)?;
        let id_token = body
            .get("id_token")
            .and_then(primitive_content)
            .ok_or(Failure("oidc_token_invalid"))?;
        let claims = self.verify(&id_token, &endpoints, Some(nonce), &now).await?;
        let subject = claims
            .get("sub")
            .and_then(primitive_content)
            .filter(|s| !s.is_empty() && kotlin::utf16_len(s) <= 255)
            .ok_or(Failure("oidc_token_invalid"))?;
        let groups = jwt::claim_values(&claims, &self.settings.role_claim)
            .into_iter()
            .filter(|g| kotlin::utf16_len(g) <= 128 && !g.chars().any(kotlin::is_iso_control))
            .take(64)
            .collect();
        Ok(Identity {
            issuer: endpoints.issuer,
            subject,
            role: self.role(&claims),
            sid: text(&claims, "sid")
                .filter(|s| !s.is_empty() && kotlin::utf16_len(s) <= 255)
                .map(str::to_owned),
            refresh_token: refresh_token(&body),
            email: verified_email(&claims),
            groups,
        })
    }

    /// Uses a sign-in's refresh token (RFC 6749 6). A new ID token must name the same account (OIDC Core 12.2).
    pub async fn refresh(&self, token: &str, subject: &str, now: impl Fn() -> i64) -> Refresh {
        let Ok(endpoints) = self.discovery().await else {
            return Refresh::Unavailable;
        };
        let Ok((status, body)) = self
            .token_request(&endpoints, &[("grant_type", "refresh_token"), ("refresh_token", token)])
            .await
        else {
            return Refresh::Unavailable;
        };
        if status == 400 || status == 401 {
            let error = parse(&body)
                .ok()
                .and_then(|b| b.get("error").and_then(primitive_content));
            // invalid_grant: the refresh token was revoked or expired, or the account was disabled (RFC 6749 5.2).
            return if error.is_none() || error.as_deref() == Some("invalid_grant") || status == 401 {
                Refresh::Rejected
            } else {
                Refresh::Unavailable
            };
        }
        if !(200..=299).contains(&status) {
            return Refresh::Unavailable;
        }
        let Ok(body) = parse(&body) else {
            return Refresh::Unavailable;
        };
        let claims = match body.get("id_token").and_then(primitive_content) {
            Some(token) => match self.verify(&token, &endpoints, None, &now).await {
                Ok(claims) if claims.get("sub").and_then(primitive_content).as_deref() == Some(subject) => Some(claims),
                Err(Failure("oidc_unavailable")) => return Refresh::Unavailable,
                // Another account's token, or one that fails a check: the sign-in no longer stands.
                Ok(_) | Err(_) => return Refresh::Rejected,
            },
            None => None,
        };
        Refresh::Renewed {
            refresh_token: refresh_token(&body),
            claims,
        }
    }

    /// Checks a back-channel logout token (OpenID Connect Back-Channel Logout 1.0, 2.6).
    pub async fn verify_logout(&self, token: &str, now: impl Fn() -> i64) -> Result<Logout, Failure> {
        let endpoints = self.discovery().await?;
        let parsed = self.verify_signed(token, &endpoints, &now).await?;
        jwt::check_logout(&parsed.header, &parsed.claims, &endpoints.issuer, now())
    }

    /// "administrator", "reader", or `None` when the claims grant neither.
    pub fn role(&self, claims: &Object) -> Option<&'static str> {
        let values = jwt::claim_values(claims, &self.settings.role_claim);
        if !self.settings.admin_roles.is_empty() && values.iter().any(|v| self.settings.admin_roles.contains(v)) {
            Some("administrator")
        } else if self.settings.reader_roles.is_empty() || values.iter().any(|v| self.settings.reader_roles.contains(v))
        {
            Some("reader")
        } else {
            None
        }
    }

    /// An ID token's claims after every check (OIDC Core 3.1.3.7). A `None` nonce is for a refresh's ID token.
    async fn verify(
        &self,
        token: &str,
        endpoints: &Discovery,
        nonce: Option<&str>,
        now: &impl Fn() -> i64,
    ) -> Result<Object, Failure> {
        let parsed = self.verify_signed(token, endpoints, now).await?;
        jwt::check_id_token(&parsed.claims, now(), nonce)?;
        Ok(parsed.claims)
    }

    async fn verify_signed(
        &self,
        token: &str,
        endpoints: &Discovery,
        now: &impl Fn() -> i64,
    ) -> Result<jwt::Parsed, Failure> {
        let parsed = jwt::parse(token)?;
        let mut candidates = self.signing_keys(&parsed, false).await?;
        if candidates.is_empty() {
            candidates = self.signing_keys(&parsed, true).await?;
        }
        if !parsed.signed_by_any(&candidates) {
            return Err(Failure("oidc_signature_invalid"));
        }
        jwt::check_signed(&parsed.claims, &endpoints.issuer, &self.settings.client_id, now())?;
        Ok(parsed)
    }

    /// The provider's keys that could have signed `parsed`. A rotation shows up as an unknown key: `refresh` fetches
    /// again, but not more than once a minute.
    async fn signing_keys(&self, parsed: &jwt::Parsed, refresh: bool) -> Result<Vec<jwt::Key>, Failure> {
        let mut cache = self.cache.lock().await;
        let fresh = cache
            .keys
            .as_ref()
            .filter(|(_, at)| at.elapsed() < if refresh { REFRESH } else { CACHE })
            .map(|(keys, _)| keys.clone());
        let keys = if let Some(keys) = fresh {
            keys
        } else {
            let jwks = cache
                .discovered
                .as_ref()
                .map(|(d, _)| d.jwks.clone())
                .ok_or(Failure("oidc_unavailable"))?;
            let Some(Value::Array(keys)) = get_json(&jwks).await?.remove("keys") else {
                return Err(Failure("oidc_unavailable"));
            };
            cache.keys = Some((keys.clone(), Instant::now()));
            keys
        };
        Ok(jwt::candidates(&keys, parsed.kid.as_deref(), parsed.algorithm))
    }

    /// For tests: keys and discovery as if fetched now.
    #[cfg(test)]
    async fn prime(&self, issuer: &str, keys: Vec<Value>) {
        let mut cache = self.cache.lock().await;
        cache.discovered = Some((
            Discovery {
                issuer: issuer.into(),
                authorization: format!("{issuer}/authorize"),
                token: format!("{issuer}/token"),
                jwks: format!("{issuer}/jwks"),
            },
            Instant::now(),
        ));
        cache.keys = Some((keys, Instant::now()));
    }
}

fn refresh_token(body: &Object) -> Option<String> {
    text(body, "refresh_token")
        .filter(|t| !t.is_empty() && kotlin::utf16_len(t) <= 4096)
        .map(str::to_owned)
}

/// The email the provider verified (`email_verified` true, as a boolean or the string "true"), or `None`.
fn verified_email(claims: &Object) -> Option<String> {
    let verified = claims.get("email_verified").and_then(primitive_content).as_deref() == Some("true");
    let email = text(claims, "email").filter(|_| verified)?;
    let email = kotlin::trim(email).to_lowercase();
    normal_email(&email).map(|_| email)
}

#[cfg(test)]
mod tests;
