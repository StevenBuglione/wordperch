use std::fmt;
use std::net::{IpAddr, SocketAddr};
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use reqwest::header::{HeaderName, HeaderValue};
use reqwest::{Client, Method, Response, Url};
use rustls::pki_types::{CertificateDer, pem::PemObject as _};
use tokio::time::timeout;
use zeroize::Zeroizing;

pub use session::{Message, Session};

mod session;
mod signing;
pub mod storage;

pub const MAX_SENT: usize = 1024 * 1024;
pub const MAX_RECEIVED: u64 = 64 * 1024 * 1024;
pub const MAX_MEDIA: u64 = 4 * 1024 * 1024 * 1024;
pub const PART: usize = 64 * 1024;
const CONNECT: Duration = Duration::from_secs(10);
const ANSWER: Duration = Duration::from_secs(60);
const IDLE: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum KeyHeader {
    #[default]
    Bearer,
    ApiKey,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ServiceError {
    #[error("{0}")]
    Refused(String),
    #[error("The service refused the key.")]
    KeyRejected,
    #[error("{0}")]
    Failed(String),
    #[error("The service took too long.")]
    Timeout,
}

fn refused(reason: &str) -> ServiceError {
    ServiceError::Refused(reason.to_owned())
}

#[derive(Default)]
pub struct Entered<'a> {
    pub address: &'a str,
    pub key: Option<&'a str>,
    pub header: KeyHeader,
    pub ca: Option<&'a str>,
}

impl fmt::Debug for Entered<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Entered")
            .field("address", &self.address)
            .field("key", &self.key.map(|_| "set"))
            .finish_non_exhaustive()
    }
}

#[derive(Clone)]
pub struct Service {
    client: Client,
    base: Url,
    lookup: Lookup,
    key: Option<(HeaderName, HeaderValue)>,
}

impl fmt::Debug for Service {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Service")
            .field("base", &self.base.as_str())
            .field("key", &self.key.is_some())
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, Default)]
pub struct Request<'a> {
    pub method: &'a str,
    pub path: &'a str,
    pub content_type: Option<&'a str>,
    pub body: Vec<u8>,
}

type Found = Pin<Box<dyn Future<Output = std::io::Result<Vec<SocketAddr>>> + Send>>;
type Lookup = fn(String) -> Found;

fn system(name: String) -> Found {
    Box::pin(async move { Ok(tokio::net::lookup_host((name, 0)).await?.collect()) })
}

#[derive(Debug)]
struct HomeOnly(Lookup);

impl Resolve for HomeOnly {
    fn resolve(&self, name: Name) -> Resolving {
        let looking = (self.0)(name.as_str().to_owned());
        Box::pin(async move {
            let found = looking.await?;
            if found.is_empty() || !found.iter().all(|address| crate::private(address.ip())) {
                return Err("plain http is only for the home network".into());
            }
            let addresses: Addrs = Box::new(found.into_iter());
            Ok(addresses)
        })
    }
}

fn home_name(name: &str) -> bool {
    let name = name.trim_end_matches('.');
    !name.contains('.') || name.to_ascii_lowercase().ends_with(".local")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    Fine,
    OnTheInternet,
    NotFound,
}

fn base(address: &str) -> Result<Url, ServiceError> {
    let address = address.trim().trim_end_matches('/');
    let plain = [("wss://", "https://"), ("ws://", "http://")]
        .iter()
        .find_map(|(live, plain)| Some(format!("{plain}{}", address.strip_prefix(live)?)));
    let base = Url::parse(&format!("{}/", plain.as_deref().unwrap_or(address)))
        .map_err(|_| refused("The address isn't valid. Enter it like https://speech.example.com."))?;
    let host = base
        .host_str()
        .ok_or_else(|| refused("The address has no host."))?
        .trim_matches(['[', ']'])
        .to_owned();
    if !matches!(base.scheme(), "http" | "https") {
        return Err(refused("The address must start with https:// or http://."));
    }
    if !base.username().is_empty() || base.password().is_some() || base.query().is_some() || base.fragment().is_some() {
        return Err(refused("Enter the address without a name, password, ? or #."));
    }
    if base.scheme() == "http" && host.parse::<IpAddr>().is_ok_and(|ip| !crate::private(ip)) {
        return Err(refused(
            "Use https:// for an address on the internet, so the key stays private.",
        ));
    }
    Ok(base)
}

fn accepted_place(address: &str) -> Result<&str, ServiceError> {
    let address = address.trim();
    if !address.starts_with("https://") && !address.starts_with("http://") {
        return Err(refused(
            "Enter the storage address with https://, such as https://s3.example.com.",
        ));
    }
    if address.parse::<Url>().is_err() {
        return Err(refused(
            "The storage address isn't valid. Enter it like https://s3.example.com.",
        ));
    }
    base(address).map(|_| address)
}

pub fn tls(ca: Option<&str>) -> Result<rustls::ClientConfig, ServiceError> {
    let Some(pem) = ca.filter(|pem| !pem.trim().is_empty()) else {
        return Ok(crate::tls());
    };
    let unreadable = || refused("The certificate isn't readable. Paste the whole PEM file.");
    let certificates = CertificateDer::pem_slice_iter(pem.as_bytes())
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| unreadable())?;
    if certificates.is_empty() {
        return Err(unreadable());
    }
    let mut roots = rustls::RootCertStore::empty();
    for certificate in certificates {
        roots.add(certificate).map_err(|_| unreadable())?;
    }
    Ok(rustls::ClientConfig::builder_with_provider(Arc::new(crate::provider()))
        .with_safe_default_protocol_versions()
        .map_err(|_| unreadable())?
        .with_root_certificates(roots)
        .with_no_client_auth())
}

fn header(header: KeyHeader, key: &str) -> Result<(HeaderName, HeaderValue), ServiceError> {
    let (name, text) = match header {
        KeyHeader::Bearer => (
            reqwest::header::AUTHORIZATION,
            Zeroizing::new(format!("Bearer {}", key.trim())),
        ),
        KeyHeader::ApiKey => (
            HeaderName::from_static("x-api-key"),
            Zeroizing::new(key.trim().to_owned()),
        ),
    };
    let mut value = HeaderValue::from_str(&text).map_err(|_| refused("The key has characters a key can't have."))?;
    value.set_sensitive(true);
    Ok((name, value))
}

impl Service {
    pub fn new(entered: &Entered<'_>) -> Result<Self, ServiceError> {
        Self::found_by(entered, system)
    }

    fn found_by(entered: &Entered<'_>, lookup: Lookup) -> Result<Self, ServiceError> {
        Self::waiting(entered, lookup, Some(IDLE))
    }

    fn waiting(entered: &Entered<'_>, lookup: Lookup, idle: Option<Duration>) -> Result<Self, ServiceError> {
        let base = base(entered.address)?;
        let mut builder = Client::builder()
            .tls_backend_preconfigured(tls(entered.ca)?)
            .redirect(reqwest::redirect::Policy::none())
            .no_proxy()
            .http1_only()
            .user_agent("WordPerch")
            .connect_timeout(CONNECT);
        if let Some(idle) = idle {
            builder = builder.read_timeout(idle);
        }
        if base.scheme() == "http" {
            builder = builder.dns_resolver(Arc::new(HomeOnly(lookup)));
        }
        Ok(Self {
            client: builder
                .build()
                .map_err(|_| refused("The connection couldn't be set up."))?,
            key: entered
                .key
                .filter(|key| !key.trim().is_empty())
                .map(|key| header(entered.header, key))
                .transpose()?,
            base,
            lookup,
        })
    }

    pub async fn reach(&self) -> Reach {
        let name = self
            .base
            .host_str()
            .unwrap_or_default()
            .trim_matches(['[', ']'])
            .to_owned();
        if self.base.scheme() == "https" || name.parse::<IpAddr>().is_ok() {
            return Reach::Fine;
        }
        let at_home = home_name(&name);
        let found = timeout(CONNECT, (self.lookup)(name)).await;
        let found = found.ok().and_then(Result::ok).unwrap_or_default();
        if found.is_empty() {
            return if at_home { Reach::Fine } else { Reach::NotFound };
        }
        if found.iter().all(|address| crate::private(address.ip())) {
            Reach::Fine
        } else {
            Reach::OnTheInternet
        }
    }

    pub fn host(&self) -> String {
        let host = self.base.host_str().unwrap_or_default();
        self.base
            .port()
            .map_or_else(|| host.to_owned(), |port| format!("{host}:{port}"))
    }

    fn destination(&self, path: &str) -> Result<Url, ServiceError> {
        let outside = || refused("Paths stay inside the address the owner entered.");
        let route = path.split(['?', '#']).next().unwrap_or_default();
        let lower = route.to_ascii_lowercase();
        if path.len() > 4096
            || path.starts_with('/')
            || path.contains(['\\', '#'])
            || path.chars().any(char::is_control)
            || ["%2e", "%2f", "%5c", "%25"].iter().any(|escape| lower.contains(escape))
            || route.split('/').any(|part| matches!(part, "." | ".."))
            || route.split('/').next().is_some_and(|first| first.contains(':'))
        {
            return Err(outside());
        }
        let url = self.base.join(path).map_err(|_| outside())?;
        if url.origin() != self.base.origin() || !url.path().starts_with(self.base.path()) {
            return Err(outside());
        }
        Ok(url)
    }

    fn request(&self, method: Method, path: &str) -> Result<reqwest::RequestBuilder, ServiceError> {
        let request = self.client.request(method, self.destination(path)?);
        Ok(match &self.key {
            Some((name, value)) => request.header(name, value),
            None => request,
        })
    }

    pub async fn send(&self, request: Request<'_>) -> Result<Incoming, ServiceError> {
        let method = match request.method.to_ascii_uppercase().as_str() {
            "GET" => Method::GET,
            "POST" => Method::POST,
            "DELETE" => Method::DELETE,
            _ => return Err(refused("Use GET, POST or DELETE.")),
        };
        if request.body.len() > MAX_SENT {
            return Err(refused("Requests are limited to 1 MiB."));
        }
        if method == Method::GET && !request.body.is_empty() {
            return Err(refused("A GET request has no body."));
        }
        let mut outgoing = self.request(method, request.path)?;
        if let Some(kind) = request.content_type {
            outgoing = outgoing.header(reqwest::header::CONTENT_TYPE, kind);
        }
        if !request.body.is_empty() {
            outgoing = outgoing.body(request.body);
        }
        answered(outgoing, MAX_RECEIVED).await
    }

    pub async fn media(&self, path: &str, offset: u64) -> Result<Media, ServiceError> {
        let mut outgoing = self.request(Method::GET, path)?;
        if offset > 0 {
            outgoing = outgoing.header(reqwest::header::RANGE, format!("bytes={offset}-"));
        }
        let incoming = answered(outgoing, MAX_MEDIA).await?;
        let (start, length) = extent(&incoming, offset)?;
        Ok(Media {
            start,
            length,
            incoming,
        })
    }

    pub async fn connect(&self, path: &str) -> Result<Session, ServiceError> {
        let key = self.key.as_ref().and_then(|(_, value)| value.to_str().ok());
        let key = key.map(|text| Zeroizing::new(text.trim_start_matches("Bearer ").to_owned()));
        Session::open(self.request(Method::GET, path)?, key).await
    }
}

async fn answered(outgoing: reqwest::RequestBuilder, most: u64) -> Result<Incoming, ServiceError> {
    let response = timeout(ANSWER, outgoing.send())
        .await
        .map_err(|_| ServiceError::Timeout)?
        .map_err(|error| failure(&error))?;
    accepted(&response)?;
    Ok(Incoming {
        response,
        received: 0,
        most,
        rest: Vec::new(),
    })
}

fn extent(incoming: &Incoming, offset: u64) -> Result<(u64, Option<u64>), ServiceError> {
    let ranged = incoming.response.headers().get(reqwest::header::CONTENT_RANGE);
    let ranged = ranged.and_then(|value| value.to_str().ok()?.strip_prefix("bytes "));
    match incoming.status() {
        206 => {
            let (span, whole) = ranged.and_then(|range| range.split_once('/')).unwrap_or_default();
            let start = span.split_once('-').and_then(|(start, _)| start.trim().parse().ok());
            if start != Some(offset) {
                return Err(ServiceError::Failed(
                    "The service sent another part of the file than the one asked for.".into(),
                ));
            }
            Ok((offset, whole.trim().parse().ok()))
        }
        416 => {
            let whole = ranged.and_then(|range| range.strip_prefix("*/")?.trim().parse().ok());
            Ok((whole.unwrap_or(offset), whole))
        }
        _ => Ok((0, incoming.response.content_length())),
    }
}

fn accepted(response: &Response) -> Result<(), ServiceError> {
    match response.status().as_u16() {
        300..=399 => Err(ServiceError::Failed(
            "The service redirected the request, which isn't allowed. Enter its final address.".into(),
        )),
        401 | 403 => Err(ServiceError::KeyRejected),
        _ => Ok(()),
    }
}

fn failure(error: &reqwest::Error) -> ServiceError {
    if error.is_timeout() {
        return ServiceError::Timeout;
    }
    let mut source: Option<&(dyn std::error::Error + 'static)> = Some(error);
    while let Some(inner) = source {
        if inner.downcast_ref::<rustls::Error>().is_some() || inner.to_string().contains("certificate") {
            return ServiceError::Failed("The service's certificate isn't trusted.".into());
        }
        if inner.to_string().contains("home network") {
            return refused("Use https:// for an address on the internet, so the key stays private.");
        }
        source = inner.source();
    }
    ServiceError::Failed(if error.is_connect() {
        "The service couldn't be reached.".into()
    } else {
        "The connection to the service ended early.".into()
    })
}

#[derive(Debug)]
pub struct Incoming {
    response: Response,
    received: u64,
    most: u64,
    rest: Vec<u8>,
}

#[derive(Debug)]
pub struct Media {
    pub start: u64,
    pub length: Option<u64>,
    pub incoming: Incoming,
}

impl Incoming {
    pub fn status(&self) -> u16 {
        self.response.status().as_u16()
    }

    pub fn content_type(&self) -> Option<&str> {
        self.response
            .headers()
            .get(reqwest::header::CONTENT_TYPE)?
            .to_str()
            .ok()
    }

    pub fn retry_after(&self) -> Option<u32> {
        let value = self.response.headers().get(reqwest::header::RETRY_AFTER)?;
        value.to_str().ok()?.trim().parse().ok()
    }

    pub async fn read(&mut self) -> Result<Option<Vec<u8>>, ServiceError> {
        while self.rest.is_empty() {
            let Some(chunk) = self.response.chunk().await.map_err(|error| failure(&error))? else {
                return Ok(None);
            };
            self.received = self
                .received
                .saturating_add(u64::try_from(chunk.len()).unwrap_or(u64::MAX));
            if self.received > self.most {
                let most = self.most / (1024 * 1024);
                return Err(ServiceError::Failed(format!("The answer is larger than {most} MiB.")));
            }
            self.rest = chunk.into();
        }
        let later = self.rest.split_off(self.rest.len().min(PART));
        Ok(Some(std::mem::replace(&mut self.rest, later)))
    }

    pub async fn text(mut self, limit: usize) -> Result<String, ServiceError> {
        let mut body = Vec::new();
        while let Some(part) = self.read().await? {
            if body.len().saturating_add(part.len()) > limit {
                return Err(ServiceError::Failed("The answer is too large.".into()));
            }
            body.extend(part);
        }
        String::from_utf8(body).map_err(|_| ServiceError::Failed("The answer isn't text.".into()))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    fn at(addresses: &'static [&'static str]) -> Found {
        Box::pin(async move {
            Ok(addresses
                .iter()
                .map(|ip| SocketAddr::new(ip.parse().unwrap(), 0))
                .collect())
        })
    }

    #[expect(clippy::needless_pass_by_value, reason = "a lookup owns the name it looks for")]
    fn answers(name: String) -> Found {
        match name.as_str() {
            "nas" | "nas.local" | "otel.home.example" => at(&["192.168.1.20"]),
            "loop" => at(&["127.0.0.1", "::1"]),
            "link.local" => at(&["169.254.7.7", "fe80::1"]),
            "liar.local" | "liar" | "otel.example.com" => at(&["8.8.8.8"]),
            "both.example.com" => at(&["192.168.1.20", "8.8.8.8"]),
            _ => at(&[]),
        }
    }

    fn entered(address: &str, lookup: Lookup) -> Service {
        let entered = Entered {
            address,
            ..Entered::default()
        };
        Service::found_by(&entered, lookup).unwrap()
    }

    #[tokio::test]
    async fn plain_http_is_only_for_names_that_lead_to_the_home_network() {
        for (address, reach) in [
            ("http://nas:4318", Reach::Fine),
            ("http://nas.local:4318", Reach::Fine),
            ("http://otel.home.example", Reach::Fine),
            ("http://loop", Reach::Fine),
            ("http://link.local", Reach::Fine),
            ("http://asleep", Reach::Fine),
            ("http://asleep.local", Reach::Fine),
            ("http://192.168.1.20", Reach::Fine),
            ("http://[::1]:4318", Reach::Fine),
            ("https://otel.example.com", Reach::Fine),
            ("http://liar.local", Reach::OnTheInternet),
            ("http://liar", Reach::OnTheInternet),
            ("http://otel.example.com", Reach::OnTheInternet),
            ("http://both.example.com", Reach::OnTheInternet),
            ("http://nowhere.example.com", Reach::NotFound),
        ] {
            assert_eq!(entered(address, answers).reach().await, reach, "{address}");
        }
    }

    #[tokio::test]
    async fn a_name_that_moves_to_the_internet_later_is_refused_when_connecting() {
        static ASKED: AtomicUsize = AtomicUsize::new(0);
        fn moving(_: String) -> Found {
            at(match ASKED.fetch_add(1, Ordering::Relaxed) {
                0 => &["127.0.0.1"],
                _ => &["8.8.8.8"],
            })
        }
        let service = entered("http://collector.home.example:9", moving);
        assert_eq!(service.reach().await, Reach::Fine);
        let request = Request {
            method: "POST",
            path: "v1/logs",
            ..Request::default()
        };
        let refused = service.send(request).await.unwrap_err();
        assert!(matches!(refused, ServiceError::Refused(_)), "{refused:?}");
        assert_eq!(ASKED.load(Ordering::Relaxed), 2);
    }
}
