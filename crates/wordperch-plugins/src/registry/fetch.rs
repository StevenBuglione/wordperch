//! Reading a registry over HTTPS (`PluginRegistries.fetch` and `fetchIndex`): no redirects, no proxy, 10 seconds to
//! connect and 30 for the request, and never more bytes than the caller allows.

use std::net::IpAddr;
use std::sync::Arc;
use std::time::Duration;

use reqwest::{Client, Url, redirect};

use super::wire::RegistryIndex;
use super::{FORMAT, Failure};

/// The most an index may be: 1 MiB.
pub(super) const MAX_INDEX: u64 = 1024 * 1024;
/// The most packages an index may list.
const MAX_ENTRIES: usize = 500;
/// What a registry is asked for. Kotlin asked for `application/java-archive`; packages are components now.
const ACCEPT: &str = "application/json, application/wasm";

/// The registry client, and whether plain HTTP to loopback is allowed (tests only).
#[derive(Debug, Clone)]
pub(super) struct Fetcher {
    http: Client,
    pub(super) loopback_http: bool,
}

impl Fetcher {
    pub(super) fn new() -> Result<Self, Failure> {
        let mut roots = rustls::RootCertStore::empty();
        roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
        #[expect(
            deprecated,
            reason = "aws-lc-rs's OpenSSL licence isn't allowed, so ring, without post-quantum exchange"
        )]
        let provider = rustls::crypto::ring::default_provider();
        let unavailable = |_| Failure::new("registry_unreachable", 502, "The registry didn't answer.");
        let tls = rustls::ClientConfig::builder_with_provider(Arc::new(provider))
            .with_safe_default_protocol_versions()
            .map_err(unavailable)?
            .with_root_certificates(roots)
            .with_no_client_auth();
        let http = Client::builder()
            .tls_backend_preconfigured(tls)
            .redirect(redirect::Policy::none())
            .no_proxy()
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(30))
            .build()
            .map_err(|_| Failure::new("registry_unreachable", 502, "The registry didn't answer."))?;
        Ok(Self {
            http,
            loopback_http: false,
        })
    }

    /// The index at `url`, checked: readable, in [`FORMAT`], and listing at most 500 packages.
    pub(super) async fn index(&self, url: &str) -> Result<RegistryIndex, Failure> {
        let bytes = self.fetch(url, MAX_INDEX).await?;
        let refuse = |detail: &str| Failure::new("invalid_registry_index", 502, detail);
        // Kotlin decodes the bytes as UTF-8, replacing what isn't, before it parses them.
        let index: RegistryIndex = serde_json::from_str(&String::from_utf8_lossy(&bytes))
            .map_err(|_| refuse("The registry's index isn't readable."))?;
        if index.format != FORMAT {
            return Err(refuse("The registry's index is in a format this server doesn't know."));
        }
        if index.plugins.len() > MAX_ENTRIES {
            return Err(refuse("The registry lists more than 500 packages."));
        }
        Ok(index)
    }

    /// The body at `url` if it answers 200 with at most `max` bytes.
    pub(super) async fn fetch(&self, url: &str, max: u64) -> Result<Vec<u8>, Failure> {
        if !self.allowed(url) {
            return Err(Failure::new(
                "invalid_registry",
                422,
                "Registry addresses must start with https://.",
            ));
        }
        let unreachable = || Failure::new("registry_unreachable", 502, "The registry didn't answer.");
        let mut response = self
            .http
            .get(url)
            .header("Accept", ACCEPT)
            .send()
            .await
            .map_err(|_| unreachable())?;
        if response.status().as_u16() != 200 {
            let status = response.status().as_u16();
            return Err(Failure::new(
                "registry_unreachable",
                502,
                &format!("The registry answered {status}."),
            ));
        }
        let mut body = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(|_| unreachable())? {
            body.extend_from_slice(&chunk);
            if body.len() as u64 > max {
                return Err(Failure::new(
                    "registry_too_large",
                    502,
                    "The registry sent more than it listed.",
                ));
            }
        }
        Ok(body)
    }

    /// `allowedAddress`: https anywhere; plain http only to loopback, and only in tests. No user information.
    pub(super) fn allowed(&self, url: &str) -> bool {
        let Ok(url) = Url::parse(url) else {
            return false;
        };
        let Some(host) = url.host_str().filter(|host| !host.is_empty()) else {
            return false;
        };
        if !url.username().is_empty() || url.password().is_some() {
            return false;
        }
        match url.scheme() {
            "https" => true,
            "http" => self.loopback_http && loopback(host),
            _ => false,
        }
    }
}

fn loopback(host: &str) -> bool {
    host.eq_ignore_ascii_case("localhost")
        || host
            .trim_start_matches('[')
            .trim_end_matches(']')
            .parse::<IpAddr>()
            .is_ok_and(|ip| ip.is_loopback())
}

/// A package's address: `package` resolved against the index's address (`resolve`). Java's `URI` refuses spaces,
/// control characters and other characters a URI can't hold; so does this, before resolving.
pub(super) fn resolve(index: &str, package: &str) -> Result<String, Failure> {
    let invalid = || Failure::new("invalid_listing", 422, "The package address isn't valid.");
    if package.chars().any(|c| {
        c.is_whitespace() || c.is_control() || matches!(c, '"' | '<' | '>' | '\\' | '^' | '`' | '{' | '|' | '}')
    }) {
        return Err(invalid());
    }
    let base = Url::parse(index).map_err(|_| invalid())?;
    base.join(package).map(String::from).map_err(|_| invalid())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_https_or_test_loopback_is_allowed() {
        let mut fetcher = Fetcher::new().expect("a client");
        assert!(fetcher.allowed("https://registry.example.org/index.json"));
        assert!(
            !fetcher.allowed("http://127.0.0.1:9/index.json"),
            "loopback needs the test switch"
        );
        assert!(!fetcher.allowed("https://user:pw@registry.example.org/index.json"));
        assert!(!fetcher.allowed("ftp://registry.example.org/index.json"));
        assert!(!fetcher.allowed("registry.example.org/index.json"));
        fetcher.loopback_http = true;
        assert!(fetcher.allowed("http://127.0.0.1:9/index.json"));
        assert!(fetcher.allowed("http://[::1]:9/index.json"));
        assert!(fetcher.allowed("http://localhost:9/index.json"));
        assert!(!fetcher.allowed("http://192.0.2.1/index.json"), "never another host");
    }

    #[test]
    fn package_addresses_resolve_against_the_index() {
        let index = "https://registry.example.org/plugins/index.json";
        assert_eq!(
            resolve(index, "packages/a.wasm").expect("relative"),
            "https://registry.example.org/plugins/packages/a.wasm"
        );
        assert_eq!(
            resolve(index, "/a.wasm").expect("absolute path"),
            "https://registry.example.org/a.wasm"
        );
        assert_eq!(
            resolve(index, "https://cdn.example.org/a.wasm").expect("absolute"),
            "https://cdn.example.org/a.wasm"
        );
        assert_eq!(resolve(index, "a b.wasm").map_err(|f| f.code), Err("invalid_listing"));
    }
}
