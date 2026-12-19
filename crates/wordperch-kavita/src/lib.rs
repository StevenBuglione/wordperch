mod browse;
mod catalog;
mod cover;
mod download;
mod provider;
pub mod setup;
mod time;

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use reqwest::{Client, StatusCode, redirect};
use rustls::pki_types::CertificateDer;
use rustls::pki_types::pem::PemObject as _;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

pub use browse::{Filter, SeriesPage};
pub use catalog::{Page, ReadingList, ReadingListItem, Series};
pub use cover::{COVER_TYPES, Cover, MAX_COVER};
pub use download::{MAX_ORIGINAL_BYTES, Receipt};
pub use provider::KavitaLibraryProvider;

use workspace_hack as _;

pub const VERSION: &str = "0.9.1.4";
const MAX_REPLY: usize = 1_048_576;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct Failure(pub &'static str);

#[derive(Debug, thiserror::Error)]
#[error("invalid Kavita CA bundle: {0}")]
pub struct TrustError(String);

#[must_use]
pub fn is_key(value: &str) -> bool {
    (8..=128).contains(&value.len()) && value.bytes().all(|b| b.is_ascii_alphanumeric() || b"._~-".contains(&b))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    pub id: String,
    pub name: String,
    pub created: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct KavitaAccount {
    id: i32,
    username: String,
    kavita_version: String,
    created_utc: String,
    #[serde(default)]
    roles: Vec<String>,
}

#[derive(Serialize)]
struct LoginBody<'a> {
    username: &'a str,
    password: &'a str,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Login {
    #[serde(default)]
    api_key: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Kavita {
    base: String,
    http: Client,
}

impl Kavita {
    pub fn new(base: &str, ca: Option<&Path>) -> Result<Self, TrustError> {
        let https = base.starts_with("https:");
        let mut roots = rustls::RootCertStore::empty();
        match ca.filter(|_| https) {
            Some(path) => {
                let bytes = std::fs::read(path).map_err(|e| TrustError(e.to_string()))?;
                if bytes.is_empty() || bytes.len() > 65_536 {
                    return Err(TrustError("size".into()));
                }
                let certs: Vec<CertificateDer<'static>> = CertificateDer::pem_slice_iter(&bytes)
                    .collect::<Result<_, _>>()
                    .map_err(|e| TrustError(e.to_string()))?;
                if !(1..=16).contains(&certs.len()) {
                    return Err(TrustError("count".into()));
                }
                for cert in certs {
                    roots.add(cert).map_err(|e| TrustError(e.to_string()))?;
                }
            }
            None => roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned()),
        }
        #[expect(
            deprecated,
            reason = "aws-lc-rs's OpenSSL licence isn't allowed, so ring, without post-quantum exchange"
        )]
        let provider = rustls::crypto::ring::default_provider();
        let tls = rustls::ClientConfig::builder_with_provider(Arc::new(provider))
            .with_safe_default_protocol_versions()
            .map_err(|e| TrustError(e.to_string()))?
            .with_root_certificates(roots)
            .with_no_client_auth();
        let http = Client::builder()
            .tls_backend_preconfigured(tls)
            .redirect(redirect::Policy::none())
            .no_proxy()
            .connect_timeout(Duration::from_secs(3))
            .timeout(Duration::from_secs(8))
            .build()
            .map_err(|e| TrustError(e.to_string()))?;
        Ok(Self {
            base: base.trim_end_matches('/').to_owned(),
            http,
        })
    }

    fn endpoint(&self, route: &str) -> String {
        format!("{}/api/{route}", self.base)
    }

    pub async fn account(&self, key: &str) -> Result<Account, Failure> {
        let (account, created) = self.checked_account(key).await?;
        Ok(Account {
            id: account.id.to_string(),
            name: account.username,
            created,
        })
    }

    async fn checked_account(&self, key: &str) -> Result<(KavitaAccount, String), Failure> {
        let account: KavitaAccount = reply(
            self.http
                .get(self.endpoint("Account"))
                .header("x-api-key", key)
                .send()
                .await,
        )
        .await?;
        if account.id <= 0 || account.username.chars().all(is_text_whitespace) {
            return Err(Failure("upstream_contract"));
        }
        let created = time::creation(&account.created_utc).ok_or(Failure("upstream_contract"))?;
        if account
            .kavita_version
            .strip_prefix('v')
            .unwrap_or(&account.kavita_version)
            != VERSION
        {
            return Err(Failure("upstream_version"));
        }
        Ok((account, created))
    }

    pub async fn login(&self, username: &str, password: &str) -> Result<String, Failure> {
        let sent = self
            .http
            .post(self.endpoint("Account/login"))
            .json(&LoginBody { username, password })
            .send()
            .await;
        let login: Login = reply(sent).await.map_err(|e| {
            if e.0 == "upstream_key_rejected" {
                Failure("upstream_credentials_rejected")
            } else {
                e
            }
        })?;
        login
            .api_key
            .map(|k| trim(&k).to_owned())
            .filter(|k| is_key(k))
            .ok_or(Failure("upstream_contract"))
    }
}

fn is_text_whitespace(c: char) -> bool {
    c.is_whitespace() || matches!(c, '\u{1C}'..='\u{1F}')
}

fn trim(s: &str) -> &str {
    s.trim_matches(is_text_whitespace)
}

async fn reply<T: DeserializeOwned>(sent: reqwest::Result<reqwest::Response>) -> Result<T, Failure> {
    reply_with_header(sent, "").await.map(|(value, _)| value)
}

async fn reply_with_header<T: DeserializeOwned>(
    sent: reqwest::Result<reqwest::Response>,
    name: &str,
) -> Result<(T, Option<String>), Failure> {
    let response = sent.map_err(|e| transport(&e))?;
    let header = (!name.is_empty())
        .then(|| response.headers().get(name))
        .flatten()
        .map(|v| v.as_bytes().iter().map(|&b| char::from(b)).collect());
    match response.status() {
        StatusCode::OK => {}
        StatusCode::UNAUTHORIZED => return Err(Failure("upstream_key_rejected")),
        StatusCode::FORBIDDEN => return Err(Failure("upstream_access_denied")),
        StatusCode::NOT_FOUND => return Err(Failure("upstream_not_found")),
        s if s.is_redirection() => return Err(Failure("upstream_redirect_denied")),
        _ => return Err(Failure("upstream_unavailable")),
    }
    let mut response = response;
    let mut data = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|e| transport(&e))? {
        data.extend_from_slice(&chunk);
        if data.len() > MAX_REPLY {
            return Err(Failure("upstream_contract"));
        }
    }
    let text = std::str::from_utf8(&data).map_err(|_| Failure("upstream_unavailable"))?;
    let value = serde_json::from_str(text).map_err(|_| Failure("upstream_contract"))?;
    Ok((value, header))
}

fn transport(error: &(dyn std::error::Error + 'static)) -> Failure {
    let mut source = Some(error);
    while let Some(e) = source {
        if e.downcast_ref::<rustls::Error>().is_some() {
            return Failure("upstream_tls_error");
        }
        if e.to_string().contains("dns error") {
            return Failure("upstream_dns_error");
        }
        source = match e.downcast_ref::<std::io::Error>().and_then(std::io::Error::get_ref) {
            Some(wrapped) => Some(wrapped as &(dyn std::error::Error + 'static)),
            None => e.source(),
        };
    }
    Failure("upstream_unavailable")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refused_certificate_inside_an_io_error_is_a_tls_failure() {
        let refused = rustls::Error::InvalidCertificate(rustls::CertificateError::NotValidForName);
        let wrapped = std::io::Error::new(std::io::ErrorKind::InvalidData, refused);
        assert_eq!(transport(&wrapped).0, "upstream_tls_error");
        let refused = std::io::Error::from(std::io::ErrorKind::ConnectionRefused);
        assert_eq!(transport(&refused).0, "upstream_unavailable");
    }

    #[test]
    fn keys_look_like_kavitas() {
        assert!(is_key("abcd-EFG.h~_1"));
        assert!(!is_key("short"));
        assert!(!is_key("has space in it"));
        assert!(!is_key(&"k".repeat(129)));
    }
}
