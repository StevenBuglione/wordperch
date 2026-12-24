use std::fmt;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use reqwest::header::{HeaderMap, HeaderName, HeaderValue, LOCATION, RETRY_AFTER};
use reqwest::{Client, Method, Url};
use tokio::sync::Mutex;
use tokio::time::Instant;
use zeroize::Zeroizing;

const CONTACT: Option<&str> = None;
const CONNECT: Duration = Duration::from_secs(10);
const WHOLE: Duration = Duration::from_secs(30);
const MOST_STEPS: u32 = 4;
const LONGEST_ADDRESS: usize = 8192;
const RESERVED: &[&str] = &[
    "authorization",
    "connection",
    "content-length",
    "cookie",
    "expect",
    "host",
    "proxy-authorization",
    "transfer-encoding",
    "upgrade",
    "user-agent",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyPlace {
    Header { name: String, before: String },
    Query { name: String },
}

#[derive(Clone)]
pub struct Key {
    pub host: String,
    pub place: KeyPlace,
    pub secret: Zeroizing<String>,
}

impl fmt::Debug for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Key")
            .field("host", &self.host)
            .field("place", &self.place)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Asked {
    pub address: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<(String, String)>,
}

#[derive(Debug, Clone)]
pub struct Reply {
    pub status: u16,
    pub headers: HeaderMap,
    pub body: Vec<u8>,
}

impl Reply {
    pub fn wait_seconds(&self) -> Option<u32> {
        self.headers.get(RETRY_AFTER)?.to_str().ok()?.trim().parse().ok()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    Refused(String),
    Unreachable,
    TooLarge,
    Spent,
}

#[derive(Debug)]
pub struct Courier {
    client: Client,
    hosts: Vec<String>,
    key: Option<Key>,
    apart: Duration,
    next: Mutex<Instant>,
    loopback: bool,
}

#[derive(Debug)]
pub struct Budget {
    left: u32,
    used: u32,
}

impl Budget {
    pub const fn of(left: u32) -> Self {
        Self { left, used: 0 }
    }

    pub const fn used(&self) -> u32 {
        self.used
    }

    const fn take(&mut self) -> Result<(), Failure> {
        if self.left == 0 {
            return Err(Failure::Spent);
        }
        self.left -= 1;
        self.used += 1;
        Ok(())
    }
}

#[derive(Debug)]
struct PublicOnly {
    loopback: bool,
}

fn reachable(ip: IpAddr, loopback: bool) -> bool {
    !crate::private(ip) || (loopback && ip.is_loopback())
}

impl Resolve for PublicOnly {
    fn resolve(&self, name: Name) -> Resolving {
        let loopback = self.loopback;
        let name = name.as_str().to_owned();
        Box::pin(async move {
            let found: Vec<SocketAddr> = tokio::net::lookup_host((name, 0)).await?.collect();
            if found.is_empty() || !found.iter().all(|address| reachable(address.ip(), loopback)) {
                return Err("an outside source is never on the home network".into());
            }
            let addresses: Addrs = Box::new(found.into_iter());
            Ok(addresses)
        })
    }
}

fn agent(plugin: &str, contact: Option<&str>) -> String {
    let contact = contact.map_or_else(String::new, |contact| format!(" (+{contact})"));
    format!("WordPerch-plugin/{plugin}{contact}")
}

fn refused(reason: &str) -> Failure {
    Failure::Refused(reason.to_owned())
}

fn covers(pattern: &str, host: &str) -> bool {
    match pattern.strip_prefix('*') {
        Some(suffix) => host.ends_with(suffix),
        None => host == pattern,
    }
}

impl Courier {
    pub fn new(
        plugin: &str,
        hosts: Vec<String>,
        key: Option<Key>,
        apart: Duration,
        loopback: bool,
    ) -> Result<Self, Failure> {
        let client = crate::builder(CONNECT, WHOLE)
            .user_agent(agent(plugin, CONTACT))
            .dns_resolver(Arc::new(PublicOnly { loopback }))
            .build()
            .map_err(|_| refused("The connection couldn't be set up."))?;
        Ok(Self {
            client,
            hosts,
            key,
            apart,
            next: Mutex::new(Instant::now()),
            loopback,
        })
    }

    pub fn allowed(&self, address: &str) -> Result<Url, Failure> {
        if address.len() > LONGEST_ADDRESS {
            return Err(refused("The address is too long."));
        }
        let url = Url::parse(address).map_err(|_| refused("The address isn't valid."))?;
        let host = url
            .host_str()
            .ok_or_else(|| refused("The address has no host."))?
            .to_ascii_lowercase();
        if !url.username().is_empty() || url.password().is_some() {
            return Err(refused("An address can't carry a name or password."));
        }
        let number = host.trim_matches(['[', ']']).parse::<IpAddr>().ok();
        let here = self.loopback && number.is_some_and(|ip| ip.is_loopback());
        if url.scheme() != "https" && !(here && url.scheme() == "http") {
            return Err(refused("An outside source is only asked over https."));
        }
        if number.is_some_and(|ip| !reachable(ip, self.loopback)) {
            return Err(refused("An outside source is never on the home network."));
        }
        if !here && url.port().is_some() {
            return Err(refused("An outside source is only asked on its usual port."));
        }
        if !self.hosts.iter().any(|pattern| covers(pattern, &host)) {
            return Err(Failure::Refused(format!("{host} isn't one of this plugin's hosts.")));
        }
        Ok(url)
    }

    pub async fn send(&self, asked: &Asked, most: usize, budget: &mut Budget) -> Result<Reply, Failure> {
        let headers = headers(&asked.headers)?;
        let mut url = self.allowed(&asked.address)?;
        for _ in 0..MOST_STEPS {
            budget.take()?;
            self.wait().await;
            let mut request = if let Some((text, kind)) = &asked.body {
                self.client
                    .request(Method::POST, self.keyed_address(&url))
                    .header(reqwest::header::CONTENT_TYPE, kind)
                    .body(text.clone())
            } else {
                self.client.request(Method::GET, self.keyed_address(&url))
            };
            request = request.headers(headers.clone());
            if let Some((name, value)) = self.keyed_header(&url)? {
                request = request.header(name, value);
            }
            let reply = request.send().await.map_err(|_| Failure::Unreachable)?;
            let Some(next) = moved(&reply) else {
                return read(reply, most).await;
            };
            if asked.body.is_some() {
                return Err(refused("A sent form was answered with another address."));
            }
            let next = url.join(&next).map_err(|_| refused("The address isn't valid."))?;
            url = self.allowed(next.as_str())?;
        }
        Err(refused("The source sent WordPerch from address to address."))
    }

    async fn wait(&self) {
        let mut next = self.next.lock().await;
        tokio::time::sleep_until(*next).await;
        *next = Instant::now() + self.apart;
    }

    fn key_for(&self, url: &Url) -> Option<&Key> {
        self.key
            .as_ref()
            .filter(|key| url.host_str().is_some_and(|host| host.eq_ignore_ascii_case(&key.host)))
    }

    fn keyed_address(&self, url: &Url) -> Url {
        let mut url = url.clone();
        if let Some(Key {
            place: KeyPlace::Query { name },
            secret,
            ..
        }) = self.key_for(&url)
        {
            url.query_pairs_mut().append_pair(name, secret);
        }
        url
    }

    fn keyed_header(&self, url: &Url) -> Result<Option<(HeaderName, HeaderValue)>, Failure> {
        let Some(Key {
            place: KeyPlace::Header { name, before },
            secret,
            ..
        }) = self.key_for(url)
        else {
            return Ok(None);
        };
        let unusable = || refused("The key has characters a key can't have.");
        let text = Zeroizing::new(format!("{before}{}", secret.trim()));
        let mut value = HeaderValue::from_str(&text).map_err(|_| unusable())?;
        value.set_sensitive(true);
        let name = HeaderName::from_bytes(name.as_bytes()).map_err(|_| unusable())?;
        Ok(Some((name, value)))
    }
}

fn headers(asked: &[(String, String)]) -> Result<HeaderMap, Failure> {
    let mut out = HeaderMap::new();
    for (name, value) in asked {
        if RESERVED.contains(&name.to_ascii_lowercase().as_str()) {
            return Err(Failure::Refused(format!("WordPerch sets {name} itself.")));
        }
        let invalid = || refused("A header isn't valid.");
        out.append(
            HeaderName::from_bytes(name.as_bytes()).map_err(|_| invalid())?,
            HeaderValue::from_str(value).map_err(|_| invalid())?,
        );
    }
    Ok(out)
}

fn moved(reply: &reqwest::Response) -> Option<String> {
    if !matches!(reply.status().as_u16(), 301 | 302 | 303 | 307 | 308) {
        return None;
    }
    reply.headers().get(LOCATION)?.to_str().ok().map(str::to_owned)
}

async fn read(mut reply: reqwest::Response, most: usize) -> Result<Reply, Failure> {
    let (status, headers) = (reply.status().as_u16(), reply.headers().clone());
    let mut body = Vec::new();
    while let Some(chunk) = reply.chunk().await.map_err(|_| Failure::Unreachable)? {
        if body.len() + chunk.len() > most {
            return Err(Failure::TooLarge);
        }
        body.extend_from_slice(&chunk);
    }
    Ok(Reply { status, headers, body })
}

#[cfg(test)]
mod tests;
