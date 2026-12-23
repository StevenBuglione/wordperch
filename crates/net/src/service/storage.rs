use std::fmt;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use bytes::Bytes;
use reqwest::header::{CONTENT_TYPE, ETAG, RANGE, RETRY_AFTER};
use reqwest::{Method, Response, Url};
use tokio::time::timeout;

use super::signing::{Signer, Unsigned, digest_of, encoded_path, encoded_query, stamp};
use super::{Entered, KeyHeader, Service, ServiceError, accepted_place, failure, refused, system};

pub const MAX_ANSWER: usize = 4 * 1024 * 1024;
pub const MAX_CONTENT: usize = 16 * 1024 * 1024;
const MAX_REFUSAL: usize = 64 * 1024;
const LONGEST_CODE: usize = 64;
const WORTH_A_THREAD: usize = 256 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Signs {
    S3,
    Key,
}

#[derive(Clone)]
pub struct Place<'a> {
    pub address: &'a str,
    pub bucket: &'a str,
    pub region: &'a str,
    pub key_id: &'a str,
    pub secret: &'a str,
    pub ca: Option<&'a str>,
    pub signs: Signs,
}

impl fmt::Debug for Place<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Place")
            .field("address", &self.address)
            .field("bucket", &self.bucket)
            .field("region", &self.region)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Waits {
    pub answer: Duration,
    pub content: Duration,
}

impl Default for Waits {
    fn default() -> Self {
        Self {
            answer: Duration::from_secs(60),
            content: Duration::from_mins(10),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verb {
    Get,
    Head,
    Put,
    Post,
    Delete,
}

impl Verb {
    const fn method(self) -> Method {
        match self {
            Self::Get => Method::GET,
            Self::Head => Method::HEAD,
            Self::Put => Method::PUT,
            Self::Post => Method::POST,
            Self::Delete => Method::DELETE,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Asked<'a> {
    pub verb: Verb,
    pub name: &'a str,
    pub query: &'a [(String, String)],
    pub content_type: Option<&'a str>,
    pub range: Option<(u64, u64)>,
    pub body: Bytes,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Told {
    pub status: u16,
    pub tag: Option<String>,
    pub code: Option<String>,
    pub retry_after: Option<u32>,
    pub body: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct Storage {
    service: Service,
    bucket: String,
    signer: Option<Arc<Signer>>,
    waits: Waits,
}

fn bucket(name: &str) -> Result<String, ServiceError> {
    let name = name.trim();
    let allowed = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_');
    if name.is_empty() || name.len() > 255 || !name.bytes().all(allowed) || matches!(name, "." | "..") {
        return Err(refused(
            "The bucket's name isn't valid. Enter only its name, such as my-backups.",
        ));
    }
    Ok(name.to_owned())
}

fn region(name: &str) -> Result<String, ServiceError> {
    let name = name.trim();
    if name.is_empty() || name.len() > 64 || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
        return Err(refused(
            "The region isn't valid. Enter it as your storage service shows it, such as eu-west-1.",
        ));
    }
    Ok(name.to_owned())
}

fn key(place: &Place<'_>) -> Result<Signer, ServiceError> {
    let (id, secret) = (place.key_id.trim(), place.secret.trim());
    let printed = |text: &str| !text.is_empty() && text.len() <= 1024 && text.bytes().all(|b| b.is_ascii_graphic());
    if !printed(id) || !printed(secret) || id.contains(['/', ',', '=']) {
        return Err(refused(
            "The key isn't valid. Copy the key ID and the secret key again.",
        ));
    }
    Ok(Signer::new(id, secret, &region(place.region)?))
}

pub fn valid_name(name: &str) -> bool {
    name.len() <= 512
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'/'))
        && name.split('/').all(|part| !matches!(part, "" | "." | ".."))
}

fn reserved(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    name.starts_with("x-amz-") || matches!(name.as_str(), "awsaccesskeyid" | "signature" | "expires")
}

impl Storage {
    pub fn new(place: &Place<'_>, waits: Waits) -> Result<Self, ServiceError> {
        let signed = place.signs == Signs::S3;
        let entered = Entered {
            address: accepted_place(place.address)?,
            key: (!signed).then_some(place.secret),
            header: KeyHeader::Bearer,
            ca: place.ca,
        };
        let service = Service::waiting(&entered, system, None)?;
        Ok(Self {
            service,
            bucket: if signed { bucket(place.bucket)? } else { String::new() },
            signer: signed.then(|| key(place).map(Arc::new)).transpose()?,
            waits,
        })
    }

    pub fn host(&self) -> String {
        self.service.host()
    }

    fn path(&self, name: &str) -> String {
        let base = self.service.base.path().trim_end_matches('/');
        let mut path = base.to_owned();
        for part in [self.bucket.as_str(), name] {
            if !part.is_empty() {
                path.push('/');
                path.push_str(part);
            }
        }
        if path.is_empty() { "/".to_owned() } else { path }
    }

    fn request(&self, asked: &Asked<'_>, payload: &str, now: i64) -> Result<reqwest::RequestBuilder, ServiceError> {
        if !asked.name.is_empty() && !valid_name(asked.name) {
            return Err(refused("That isn't a name a backup file can have."));
        }
        if asked.query.iter().any(|(name, _)| reserved(name)) {
            return Err(refused("WordPerch signs requests itself."));
        }
        let path = self.path(asked.name);
        let mut url: Url = self.service.base.clone();
        url.set_path(&encoded_path(&path));
        let query = encoded_query(asked.query);
        url.set_query((!query.is_empty()).then_some(query.as_str()));
        let mut headers: Vec<(String, String)> = Vec::new();
        if let Some(kind) = asked.content_type {
            headers.push((CONTENT_TYPE.to_string(), kind.to_owned()));
        }
        if let Some((from, length)) = asked.range.filter(|(_, length)| *length > 0) {
            let last = from.saturating_add(length - 1);
            headers.push((RANGE.to_string(), format!("bytes={from}-{last}")));
        }
        let mut outgoing = self.service.client.request(asked.verb.method(), url);
        if let Some((name, value)) = &self.service.key {
            outgoing = outgoing.header(name, value);
        }
        if let Some(signer) = &self.signer {
            let stamp = stamp(now);
            headers.push(("x-amz-content-sha256".to_owned(), payload.to_owned()));
            headers.push(("x-amz-date".to_owned(), stamp.clone()));
            let mut signed = headers.clone();
            signed.push(("host".to_owned(), self.host()));
            let authorization = signer.authorization(
                Unsigned {
                    method: asked.verb.method().as_str(),
                    path: &path,
                    query: asked.query,
                    headers: &signed,
                    payload,
                },
                &stamp,
            );
            let mut value = reqwest::header::HeaderValue::from_str(&authorization)
                .map_err(|_| refused("The key has characters a key can't have."))?;
            value.set_sensitive(true);
            outgoing = outgoing.header(reqwest::header::AUTHORIZATION, value);
        }
        for (name, value) in headers {
            outgoing = outgoing.header(name, value);
        }
        Ok(outgoing)
    }

    pub async fn send(&self, asked: Asked<'_>) -> Result<Told, ServiceError> {
        self.exchange(asked, MAX_ANSWER).await
    }

    pub async fn fetch(&self, asked: Asked<'_>, most: usize) -> Result<Told, ServiceError> {
        self.exchange(asked, most.min(MAX_CONTENT)).await
    }

    async fn exchange(&self, asked: Asked<'_>, most: usize) -> Result<Told, ServiceError> {
        if asked.body.len() > MAX_CONTENT {
            return Err(refused("A part of a backup is limited to 16 MiB."));
        }
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| i64::try_from(elapsed.as_secs()).unwrap_or(i64::MAX));
        let payload = if self.signer.is_some() {
            digest(asked.body.clone()).await?
        } else {
            String::new()
        };
        let outgoing = self.request(&asked, &payload, now)?;
        let sends = !asked.body.is_empty();
        let outgoing = if sends || matches!(asked.verb, Verb::Put | Verb::Post) {
            outgoing.body(asked.body)
        } else {
            outgoing
        };
        let wait = if sends || most > MAX_ANSWER {
            self.waits.content
        } else {
            self.waits.answer
        };
        timeout(wait, async {
            let response = outgoing.send().await.map_err(|error| failure(&error))?;
            told(response, most).await
        })
        .await
        .map_err(|_| ServiceError::Timeout)?
    }
}

async fn digest(body: Bytes) -> Result<String, ServiceError> {
    if body.len() < WORTH_A_THREAD {
        return Ok(digest_of(&body));
    }
    tokio::task::spawn_blocking(move || digest_of(&body))
        .await
        .map_err(|_| ServiceError::Failed("The server is stopping.".into()))
}

async fn told(mut response: Response, most: usize) -> Result<Told, ServiceError> {
    let status = response.status().as_u16();
    if (300..=399).contains(&status) {
        return Err(ServiceError::Failed(
            "The storage service redirected the request. Check the address and the region.".into(),
        ));
    }
    let header = |name| Some(response.headers().get(name)?.to_str().ok()?.trim().to_owned());
    let (tag, retry_after) = (header(ETAG), header(RETRY_AFTER).and_then(|text| text.parse().ok()));
    let accepted = (200..=299).contains(&status);
    let most = if accepted { most } else { MAX_REFUSAL };
    let length = usize::try_from(response.content_length().unwrap_or(0)).unwrap_or(usize::MAX);
    let mut body = Vec::with_capacity(length.min(most));
    while let Some(chunk) = response.chunk().await.map_err(|error| failure(&error))? {
        if body.len().saturating_add(chunk.len()) > most {
            if accepted {
                return Err(ServiceError::Failed("The storage service sent too much.".into()));
            }
            break;
        }
        body.extend_from_slice(&chunk);
    }
    Ok(Told {
        status,
        tag,
        code: if accepted { None } else { code(&body) },
        retry_after,
        body: if accepted { body } else { Vec::new() },
    })
}

fn code(body: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(body).ok()?;
    let (code, _) = text.split_once("<Code>")?.1.split_once("</Code>")?;
    let plain = !code.is_empty() && code.len() <= LONGEST_CODE && code.bytes().all(|b| b.is_ascii_alphanumeric());
    plain.then(|| code.to_owned())
}
