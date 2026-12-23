use std::net::IpAddr;
use std::str::FromStr as _;
use std::time::Duration;

use futures_util::StreamExt as _;
use http_body_util::{LengthLimitError, Limited};
use oci_client::client::{ClientConfig, ClientProtocol};
use oci_client::errors::OciDistributionError;
use oci_client::manifest::{OCI_IMAGE_MEDIA_TYPE, OciImageManifest};
use oci_client::secrets::RegistryAuth;
use oci_client::transport::{Body, BoxError, EffectiveUrl, NoRedirect, Request, Response};
use reqwest::{Url, redirect};

pub use oci_client::Reference;
pub use oci_client::manifest::OciDescriptor;

use crate::sha256;
use crate::signing::{self, BUNDLE, Keys};

const MAX_BUNDLE: u64 = 256 * 1024;
const MAX_METADATA: usize = 4 * 1024 * 1024;
const MAX_SIGNATURES: usize = 10;
const MAX_REDIRECTS: usize = 5;
const TOKEN_ORIGINS: &[(&str, &str)] = &[("registry.gitlab.com", "https://gitlab.com")];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    NoAnswer,
    Elsewhere,
    Answered(u16),
    SignIn,
    TooLarge,
    Tampered,
    Unreadable,
}

impl Problem {
    pub fn message(self) -> String {
        match self {
            Self::NoAnswer => "The registry didn't answer.".to_owned(),
            Self::Elsewhere => "The registry sent this server to an address it doesn't trust.".to_owned(),
            Self::Answered(code) => format!("The registry answered {code}."),
            Self::SignIn => "The registry asked for a sign-in. Only public registries can be added.".to_owned(),
            Self::TooLarge => "The registry sent more than it listed.".to_owned(),
            Self::Tampered => "The download doesn't match the digest the registry signed.".to_owned(),
            Self::Unreadable => "The registry sent an unreadable manifest.".to_owned(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Registry {
    following: reqwest::Client,
    direct: reqwest::Client,
    largest: u64,
    hosts: Option<&'static [&'static str]>,
    loopback_http: bool,
}

#[derive(Debug)]
struct Moved;

impl std::fmt::Display for Moved {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the registry points somewhere else")
    }
}

impl std::error::Error for Moved {}

pub struct Artifact {
    client: oci_client::Client,
    at: Reference,
    digest: String,
    manifest: OciImageManifest,
}

impl std::fmt::Debug for Artifact {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Artifact({})", self.at)
    }
}

impl Registry {
    pub fn new(largest: u64) -> Result<Self, Problem> {
        Self::reaching(largest, None)
    }

    pub fn keeping_to(largest: u64, hosts: &'static [&'static str]) -> Result<Self, Problem> {
        Self::reaching(largest, Some(hosts))
    }

    fn reaching(largest: u64, hosts: Option<&'static [&'static str]>) -> Result<Self, Problem> {
        let policy = redirect::Policy::custom(move |attempt| {
            if within(hosts, attempt.url()) {
                follow(attempt)
            } else {
                attempt.error(Moved)
            }
        });
        let build = |policy| {
            reqwest::Client::builder()
                .tls_backend_preconfigured(wordperch_net::tls())
                .redirect(policy)
                .no_proxy()
                .connect_timeout(Duration::from_secs(10))
                .timeout(Duration::from_secs(120))
                .build()
                .map_err(|_| Problem::NoAnswer)
        };
        Ok(Self {
            following: build(policy)?,
            direct: build(redirect::Policy::none())?,
            largest,
            hosts,
            loopback_http: false,
        })
    }

    #[doc(hidden)]
    #[must_use]
    pub fn allowing_loopback_http_for_tests(mut self) -> Self {
        self.loopback_http = true;
        self
    }

    pub fn address(text: &str) -> Option<Reference> {
        let (host, _) = text.split_once('/')?;
        let named = host.contains('.') || host.contains(':') || host == "localhost";
        if !named || text.contains("://") || text.contains('@') {
            return None;
        }
        Reference::from_str(text).ok()
    }

    pub async fn open(&self, at: &Reference) -> Result<Artifact, Problem> {
        let client = self.client(at);
        let (manifest, digest) = manifest(&client, at).await?;
        Ok(Artifact {
            at: pin(at, at.repository(), &digest).ok_or(Problem::Unreadable)?,
            client,
            digest,
            manifest,
        })
    }

    fn client(&self, at: &Reference) -> oci_client::Client {
        let host = at.resolve_registry().to_owned();
        let plain = self.loopback_http && loopback(&host);
        let trusted_token_origins = TOKEN_ORIGINS
            .iter()
            .filter_map(|(registry, origin)| Some(((*registry).to_owned(), vec![Url::parse(origin).ok()?])))
            .collect();
        let config = ClientConfig {
            protocol: if plain {
                ClientProtocol::HttpsExcept(vec![host])
            } else {
                ClientProtocol::Https
            },
            trusted_token_origins,
            max_listing_pages: 1,
            user_agent: "WordPerch",
            ..ClientConfig::default()
        };
        let transport = self.clone();
        oci_client::Client::new_with_transport(
            config,
            tower::service_fn(move |request| {
                let transport = transport.clone();
                async move { transport.send(request).await }
            }),
        )
    }

    async fn send(&self, request: Request) -> Result<Response, BoxError> {
        let http = if request.extensions().get::<NoRedirect>().is_some() {
            &self.direct
        } else {
            &self.following
        };
        let request = reqwest::Request::try_from(request)?;
        if !within(self.hosts, request.url()) {
            return Err(Moved.into());
        }
        if !self.allowed(request.url()) {
            return Err("only https registries are reached".into());
        }
        let limit = if request.url().path().contains("/blobs/") {
            usize::try_from(self.largest)?
        } else {
            MAX_METADATA
        };
        let response = http.execute(request).await.map_err(moved)?;
        let from = response.url().as_str().parse();
        let mut response = http::Response::from(response).map(|body| Body::wrap(Limited::new(body, limit)));
        if let Ok(from) = from {
            response.extensions_mut().insert(EffectiveUrl(from));
        }
        Ok(response)
    }

    fn allowed(&self, url: &Url) -> bool {
        url.scheme() == "https" || (self.loopback_http && url.host_str().is_some_and(loopback))
    }
}

impl Artifact {
    pub fn digest(&self) -> &str {
        &self.digest
    }

    pub fn config_type(&self) -> &str {
        &self.manifest.config.media_type
    }

    pub fn only_layer(&self) -> Option<&OciDescriptor> {
        match self.manifest.layers.as_slice() {
            [layer] => Some(layer),
            _ => None,
        }
    }

    pub async fn signer(&self, keys: &Keys) -> Result<Option<String>, Problem> {
        let found = self
            .client
            .pull_referrers(&self.at, Some(BUNDLE))
            .await
            .map_err(|error| failed(&error))?;
        for entry in found.manifests.iter().take(MAX_SIGNATURES) {
            let Some(signature) = pin(&self.at, self.at.repository(), &entry.digest) else {
                continue;
            };
            let (manifest, _) = manifest(&self.client, &signature).await?;
            let Some(layer) = manifest.layers.first().filter(|layer| layer.media_type == BUNDLE) else {
                continue;
            };
            let bundle = blob(&self.client, &signature, layer, MAX_BUNDLE).await?;
            if let Some(key) = signing::signer(&bundle, &self.digest, keys) {
                return Ok(Some(key));
            }
        }
        Ok(None)
    }

    pub async fn blob(&self, layer: &OciDescriptor, limit: u64) -> Result<Vec<u8>, Problem> {
        blob(&self.client, &self.at, layer, limit).await
    }
}

fn within(hosts: Option<&[&str]>, url: &Url) -> bool {
    hosts.is_none_or(|hosts| url.host_str().is_some_and(|host| hosts.contains(&host)))
}

fn moved(error: reqwest::Error) -> BoxError {
    let elsewhere = std::error::Error::source(&error).is_some_and(<dyn std::error::Error>::is::<Moved>);
    if elsewhere { Moved.into() } else { error.into() }
}

pub(crate) fn follow(attempt: redirect::Attempt<'_>) -> redirect::Action {
    let from_https = attempt.previous().iter().any(|url| url.scheme() == "https");
    let to_loopback = attempt.url().host_str().is_some_and(loopback);
    if attempt.previous().len() > MAX_REDIRECTS {
        attempt.error("too many redirects")
    } else if attempt.url().scheme() == "https" || (!from_https && to_loopback) {
        attempt.follow()
    } else {
        attempt.error("a redirect left https")
    }
}

pub(crate) fn loopback(host: &str) -> bool {
    let host = host.rsplit_once(':').map_or(host, |(name, port)| {
        if port.bytes().all(|b| b.is_ascii_digit()) {
            name
        } else {
            host
        }
    });
    host == "localhost" || host.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

pub fn pin(at: &Reference, repository: &str, digest: &str) -> Option<Reference> {
    let pinned = Reference::from_str(&format!("{}/{repository}@{digest}", at.registry())).ok()?;
    let exact = pinned.registry() == at.registry()
        && pinned.repository() == repository
        && pinned.tag().is_none()
        && pinned.digest() == Some(digest)
        && digest.starts_with("sha256:");
    exact.then_some(pinned)
}

async fn manifest(client: &oci_client::Client, at: &Reference) -> Result<(OciImageManifest, String), Problem> {
    let (bytes, _) = client
        .pull_manifest_raw(at, &RegistryAuth::Anonymous, &[OCI_IMAGE_MEDIA_TYPE])
        .await
        .map_err(|error| failed(&error))?;
    let digest = format!("sha256:{}", sha256(&bytes));
    if at.digest().is_some_and(|wanted| wanted != digest) {
        return Err(Problem::Tampered);
    }
    let manifest = serde_json::from_slice(&bytes).map_err(|_| Problem::Unreadable)?;
    Ok((manifest, digest))
}

async fn blob(
    client: &oci_client::Client,
    at: &Reference,
    layer: &OciDescriptor,
    limit: u64,
) -> Result<Vec<u8>, Problem> {
    if u64::try_from(layer.size).map_or(true, |size| size > limit) {
        return Err(Problem::TooLarge);
    }
    let mut stream = client
        .pull_blob_stream(at, layer)
        .await
        .map_err(|error| failed(&error))?
        .stream;
    let mut bytes = Vec::new();
    while let Some(chunk) = stream.next().await {
        bytes.extend_from_slice(&chunk.map_err(|_| Problem::Tampered)?);
        if u64::try_from(bytes.len()).map_or(true, |size| size > limit) {
            return Err(Problem::TooLarge);
        }
    }
    if layer.digest != format!("sha256:{}", sha256(&bytes)) {
        return Err(Problem::Tampered);
    }
    Ok(bytes)
}

fn failed(error: &OciDistributionError) -> Problem {
    if let OciDistributionError::DigestError(_) = error {
        return Problem::Tampered;
    }
    if let OciDistributionError::RegistryError { code, .. } | OciDistributionError::ServerError { code, .. } = error {
        return Problem::Answered(*code);
    }
    if let OciDistributionError::ImageManifestNotFoundError(_) = error {
        return Problem::Answered(404);
    }
    if let OciDistributionError::UnauthorizedError { .. }
    | OciDistributionError::AuthenticationFailure { .. }
    | OciDistributionError::UntrustedTokenRealm { .. } = error
    {
        return Problem::SignIn;
    }
    if let OciDistributionError::TransportError(source) = error
        && source.is::<LengthLimitError>()
    {
        return Problem::TooLarge;
    }
    if let OciDistributionError::TransportError(source) = error
        && source.is::<Moved>()
    {
        return Problem::Elsewhere;
    }
    Problem::NoAnswer
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_names_its_registry_and_nothing_else() {
        for good in [
            "ghcr.io/example/plugins",
            "ghcr.io/example/plugins:stable",
            "registry.example.org:8443/plugins",
            "localhost/plugins",
        ] {
            assert!(Registry::address(good).is_some(), "{good}");
        }
        for bad in [
            "",
            "plugins",
            "example/plugins",
            "https://ghcr.io/example/plugins",
            "http://registry.example/index.json",
            "user:pw@ghcr.io/example/plugins",
            "ghcr.io/Example/Plugins",
            "ghcr.io/example/plugins@sha256:0000000000000000000000000000000000000000000000000000000000000000",
        ] {
            assert!(Registry::address(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn only_https_or_test_loopback_is_reached() {
        let registry = Registry::new(1024).expect("a client");
        let url = |text: &str| Url::parse(text).expect("a url");
        assert!(registry.allowed(&url("https://ghcr.io/v2/")));
        assert!(
            !registry.allowed(&url("http://127.0.0.1:9/v2/")),
            "loopback needs the test switch"
        );
        let registry = registry.allowing_loopback_http_for_tests();
        assert!(registry.allowed(&url("http://127.0.0.1:9/v2/")));
        assert!(!registry.allowed(&url("http://192.0.2.1/v2/")), "never another host");
    }

    #[test]
    fn a_registry_kept_to_its_hosts_reaches_no_other() {
        let hosts: &[&str] = &["ghcr.io", "pkg-containers.githubusercontent.com"];
        let url = |text: &str| Url::parse(text).expect("a url");
        assert!(within(Some(hosts), &url("https://ghcr.io/v2/")));
        assert!(within(
            Some(hosts),
            &url("https://pkg-containers.githubusercontent.com/ghcr1/blobs/x?sig=1")
        ));
        for bad in [
            "https://ghcr.io.example/v2/",
            "https://example.org/ghcr.io",
            "https://user@example.org/",
        ] {
            assert!(!within(Some(hosts), &url(bad)), "{bad}");
        }
        assert!(within(None, &url("https://example.org/")));
    }

    #[test]
    fn a_package_stays_on_its_registry() {
        let at = Reference::from_str("ghcr.io/example/plugins").expect("a reference");
        let digest = format!("sha256:{}", "0".repeat(64));
        assert!(pin(&at, "example/plugins/lookup", &digest).is_some());
        for repository in ["", "../lookup", "example/lookup:1.0.0", "Example/Lookup"] {
            assert!(pin(&at, repository, &digest).is_none(), "{repository}");
        }
        assert!(pin(&at, "example/lookup", "sha256:00").is_none());
        assert!(pin(&at, "example/lookup", &format!("sha512:{}", "0".repeat(128))).is_none());
    }
}
