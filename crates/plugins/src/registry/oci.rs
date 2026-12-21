use std::net::IpAddr;
use std::str::FromStr as _;
use std::time::Duration;

use futures_util::StreamExt as _;
use http_body_util::{LengthLimitError, Limited};
use oci_client::client::{ClientConfig, ClientProtocol};
use oci_client::errors::OciDistributionError;
use oci_client::manifest::{OCI_IMAGE_MEDIA_TYPE, OciDescriptor, OciImageManifest};
use oci_client::secrets::RegistryAuth;
use oci_client::transport::{Body, BoxError, EffectiveUrl, NoRedirect, Request, Response};
use oci_client::{Client, Reference};
use reqwest::{Url, redirect};
use sha2::{Digest as _, Sha256};
use wordperch_crypto::tokens::to_hex;

use super::wire::{Catalog, CatalogEntry};
use super::{Failure, MAX_PACKAGE};
use crate::signing::{self, BUNDLE, Keys};

pub const CATALOG: &str = "application/vnd.wordperch.plugin.catalog.v1+json";
const WASM: &str = "application/wasm";
const WASM_CONFIG: &str = "application/vnd.wasm.config.v0+json";
const MAX_CATALOG: u64 = 1024 * 1024;
const MAX_BUNDLE: u64 = 256 * 1024;
const MAX_METADATA: usize = 4 * 1024 * 1024;
const MAX_ENTRIES: usize = 500;
const MAX_SIGNATURES: usize = 10;
const MAX_REDIRECTS: usize = 5;
const TOKEN_ORIGINS: &[(&str, &str)] = &[("registry.gitlab.com", "https://gitlab.com")];

#[derive(Debug, Clone)]
pub(super) struct Oci {
    following: reqwest::Client,
    direct: reqwest::Client,
    pub(super) loopback_http: bool,
}

#[derive(Debug)]
pub(super) struct Opened {
    pub catalog: Catalog,
    pub signed_by: String,
}

#[derive(Debug)]
pub(super) struct Download {
    pub package: Vec<u8>,
    pub sha256: String,
    pub signed_by: String,
}

impl Oci {
    pub(super) fn new() -> Result<Self, Failure> {
        let build = |policy| {
            reqwest::Client::builder()
                .tls_backend_preconfigured(crate::http::tls())
                .redirect(policy)
                .no_proxy()
                .connect_timeout(Duration::from_secs(10))
                .timeout(Duration::from_secs(120))
                .build()
                .map_err(|_| unreachable("The registry didn't answer."))
        };
        Ok(Self {
            following: build(redirect::Policy::custom(follow))?,
            direct: build(redirect::Policy::none())?,
            loopback_http: false,
        })
    }

    pub(super) fn address(text: &str) -> Option<Reference> {
        let (host, _) = text.split_once('/')?;
        let named = host.contains('.') || host.contains(':') || host == "localhost";
        if !named || text.contains("://") || text.contains('@') {
            return None;
        }
        Reference::from_str(text).ok()
    }

    pub(super) async fn catalog(&self, address: &str, keys: &Keys) -> Result<Opened, Failure> {
        let at = Self::address(address).ok_or_else(|| {
            Failure::new(
                "invalid_registry",
                422,
                "This registry's address isn't an OCI registry. Remove it and add its new address.",
            )
        })?;
        let client = self.client(&at);
        let refuse = |detail: &str| Failure::new("invalid_registry_index", 502, detail);
        let unreadable = || refuse("The registry's catalog isn't readable.");
        let (manifest, digest) = manifest(&client, &at).await?;
        let pinned = pin(&at, at.repository(), &digest).ok_or_else(unreadable)?;
        let signed_by = signer(&client, &pinned, keys).await?.ok_or_else(|| {
            Failure::new(
                "registry_unsigned",
                422,
                "The registry's catalog isn't signed by a key you trust for it.",
            )
        })?;
        let [layer] = manifest.layers.as_slice() else {
            return Err(unreadable());
        };
        if layer.media_type != CATALOG {
            return Err(refuse(
                "The registry's catalog is in a format this server doesn't know.",
            ));
        }
        let bytes = blob(&client, &pinned, layer, MAX_CATALOG).await?;
        let catalog: Catalog = serde_json::from_slice(&bytes).map_err(|_| unreadable())?;
        if catalog.plugins.len() > MAX_ENTRIES {
            return Err(refuse("The registry lists more than 500 packages."));
        }
        Ok(Opened { catalog, signed_by })
    }

    pub(super) async fn package(&self, address: &str, entry: &CatalogEntry, keys: &Keys) -> Result<Download, Failure> {
        let invalid = || Failure::new("invalid_listing", 422, "The package address isn't valid.");
        let at = Self::address(address)
            .and_then(|at| pin(&at, &entry.package.repository, &entry.package.digest))
            .ok_or_else(invalid)?;
        let client = self.client(&at);
        let (manifest, _) = manifest(&client, &at).await?;
        let signed_by = signer(&client, &at, keys).await?.ok_or_else(|| {
            Failure::new(
                "package_unsigned",
                422,
                "The package isn't signed by a key you trust for this registry. Nothing was installed.",
            )
        })?;
        let mislabelled = || {
            Failure::new(
                "invalid_plugin",
                422,
                "The package isn't a WebAssembly component in the OCI format. Nothing was installed.",
            )
        };
        let [layer] = manifest.layers.as_slice() else {
            return Err(mislabelled());
        };
        if manifest.config.media_type != WASM_CONFIG || layer.media_type != WASM {
            return Err(mislabelled());
        }
        let limit = u64::try_from(entry.package.size).unwrap_or(0).min(MAX_PACKAGE);
        let package = blob(&client, &at, layer, limit).await?;
        Ok(Download {
            sha256: to_hex(&Sha256::digest(&package)),
            package,
            signed_by,
        })
    }

    fn client(&self, at: &Reference) -> Client {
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
        Client::new_with_transport(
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
        if !self.allowed(request.url()) {
            return Err("only https registries are reached".into());
        }
        let limit = if request.url().path().contains("/blobs/") {
            usize::try_from(MAX_PACKAGE)?
        } else {
            MAX_METADATA
        };
        let response = http.execute(request).await?;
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

fn follow(attempt: redirect::Attempt<'_>) -> redirect::Action {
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

fn loopback(host: &str) -> bool {
    let host = host.rsplit_once(':').map_or(host, |(name, port)| {
        if port.bytes().all(|b| b.is_ascii_digit()) {
            name
        } else {
            host
        }
    });
    host == "localhost" || host.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

fn pin(at: &Reference, repository: &str, digest: &str) -> Option<Reference> {
    let pinned = Reference::from_str(&format!("{}/{repository}@{digest}", at.registry())).ok()?;
    let exact = pinned.registry() == at.registry()
        && pinned.repository() == repository
        && pinned.tag().is_none()
        && pinned.digest() == Some(digest)
        && digest.starts_with("sha256:");
    exact.then_some(pinned)
}

async fn manifest(client: &Client, at: &Reference) -> Result<(OciImageManifest, String), Failure> {
    let (bytes, _) = client
        .pull_manifest_raw(at, &RegistryAuth::Anonymous, &[OCI_IMAGE_MEDIA_TYPE])
        .await
        .map_err(|error| failed(&error))?;
    let digest = format!("sha256:{}", to_hex(&Sha256::digest(&bytes)));
    if at.digest().is_some_and(|wanted| wanted != digest) {
        return Err(tampered());
    }
    let manifest = serde_json::from_slice(&bytes).map_err(|_| {
        Failure::new(
            "invalid_registry_index",
            502,
            "The registry sent an unreadable manifest.",
        )
    })?;
    Ok((manifest, digest))
}

async fn blob(client: &Client, at: &Reference, layer: &OciDescriptor, limit: u64) -> Result<Vec<u8>, Failure> {
    let too_large = || Failure::new("registry_too_large", 502, "The registry sent more than it listed.");
    if u64::try_from(layer.size).map_or(true, |size| size > limit) {
        return Err(too_large());
    }
    let mut stream = client
        .pull_blob_stream(at, layer)
        .await
        .map_err(|error| failed(&error))?
        .stream;
    let mut bytes = Vec::new();
    while let Some(chunk) = stream.next().await {
        bytes.extend_from_slice(&chunk.map_err(|_| tampered())?);
        if u64::try_from(bytes.len()).map_or(true, |size| size > limit) {
            return Err(too_large());
        }
    }
    if layer.digest != format!("sha256:{}", to_hex(&Sha256::digest(&bytes))) {
        return Err(tampered());
    }
    Ok(bytes)
}

async fn signer(client: &Client, at: &Reference, keys: &Keys) -> Result<Option<String>, Failure> {
    let Some(digest) = at.digest() else {
        return Ok(None);
    };
    let found = client
        .pull_referrers(at, Some(BUNDLE))
        .await
        .map_err(|error| failed(&error))?;
    for entry in found.manifests.iter().take(MAX_SIGNATURES) {
        let Some(signature) = pin(at, at.repository(), &entry.digest) else {
            continue;
        };
        let (manifest, _) = manifest(client, &signature).await?;
        let Some(layer) = manifest.layers.first().filter(|layer| layer.media_type == BUNDLE) else {
            continue;
        };
        let bundle = blob(client, &signature, layer, MAX_BUNDLE).await?;
        if let Some(key) = signing::signer(&bundle, digest, keys) {
            return Ok(Some(key));
        }
    }
    Ok(None)
}

fn unreachable(detail: &str) -> Failure {
    Failure::new("registry_unreachable", 502, detail)
}

fn tampered() -> Failure {
    Failure::new(
        "package_tampered",
        422,
        "The download doesn't match the digest the registry signed. Nothing was installed.",
    )
}

fn failed(error: &OciDistributionError) -> Failure {
    if let OciDistributionError::DigestError(_) = error {
        return tampered();
    }
    if let OciDistributionError::RegistryError { code, .. } | OciDistributionError::ServerError { code, .. } = error {
        return unreachable(&format!("The registry answered {code}."));
    }
    if let OciDistributionError::ImageManifestNotFoundError(_) = error {
        return unreachable("The registry answered 404.");
    }
    if let OciDistributionError::UnauthorizedError { .. }
    | OciDistributionError::AuthenticationFailure { .. }
    | OciDistributionError::UntrustedTokenRealm { .. } = error
    {
        return unreachable("The registry asked for a sign-in. Only public registries can be added.");
    }
    if let OciDistributionError::TransportError(source) = error
        && source.is::<LengthLimitError>()
    {
        return Failure::new("registry_too_large", 502, "The registry sent more than it listed.");
    }
    unreachable("The registry didn't answer.")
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
            assert!(Oci::address(good).is_some(), "{good}");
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
            assert!(Oci::address(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn only_https_or_test_loopback_is_reached() {
        let mut oci = Oci::new().expect("a client");
        let url = |text: &str| Url::parse(text).expect("a url");
        assert!(oci.allowed(&url("https://ghcr.io/v2/")));
        assert!(
            !oci.allowed(&url("http://127.0.0.1:9/v2/")),
            "loopback needs the test switch"
        );
        oci.loopback_http = true;
        assert!(oci.allowed(&url("http://127.0.0.1:9/v2/")));
        assert!(!oci.allowed(&url("http://192.0.2.1/v2/")), "never another host");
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
