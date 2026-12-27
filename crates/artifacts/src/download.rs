use std::io::Write;
use std::time::Duration;

use reqwest::{Url, header, redirect};

use crate::checksum::Hasher;
use crate::registry::{follow, loopback};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fault {
    Address,
    NoAnswer,
    Answered(u16),
    TooLarge,
    Mismatch,
    Disk(String),
}

impl Fault {
    pub fn message(&self) -> String {
        match self {
            Self::Address => "Only https addresses are downloaded".to_owned(),
            Self::NoAnswer => "The download's server didn't answer, or stopped partway".to_owned(),
            Self::Answered(code) => format!("The download's server answered {code}"),
            Self::TooLarge => "The download is larger than this server allows".to_owned(),
            Self::Mismatch => "The download doesn't match the recipe's checksum, so it was thrown away".to_owned(),
            Self::Disk(why) => format!("The download could not be saved: {why}"),
        }
    }
}

pub type Received<'a> = &'a (dyn Fn(u64, Option<u64>) + Sync);

#[derive(Debug, Clone)]
pub struct Downloader {
    client: reqwest::Client,
    loopback_http: bool,
}

impl Downloader {
    pub fn new() -> Result<Self, Fault> {
        Self::from(reqwest::Client::builder().user_agent("WordPerch"))
    }

    pub fn nameless() -> Result<Self, Fault> {
        Self::from(reqwest::Client::builder().referer(false))
    }

    fn from(client: reqwest::ClientBuilder) -> Result<Self, Fault> {
        let client = client
            .tls_backend_preconfigured(wordperch_net::tls())
            .redirect(redirect::Policy::custom(follow))
            .no_proxy()
            .connect_timeout(Duration::from_secs(10))
            .read_timeout(Duration::from_mins(1))
            .timeout(Duration::from_hours(1))
            .build()
            .map_err(|_| Fault::NoAnswer)?;
        Ok(Self {
            client,
            loopback_http: false,
        })
    }

    #[must_use]
    pub fn allowing_loopback_http(mut self) -> Self {
        self.loopback_http = true;
        self
    }

    fn allowed(&self, url: &Url) -> bool {
        url.scheme() == "https" || (self.loopback_http && url.host_str().is_some_and(loopback))
    }

    async fn answer(&self, source: &str, limit: u64) -> Result<reqwest::Response, Fault> {
        let url = Url::parse(source)
            .ok()
            .filter(|url| self.allowed(url))
            .ok_or(Fault::Address)?;
        let response = self
            .client
            .get(url)
            .header(header::ACCEPT_ENCODING, "identity")
            .send()
            .await
            .map_err(|_| Fault::NoAnswer)?;
        if response.status() != reqwest::StatusCode::OK {
            return Err(Fault::Answered(response.status().as_u16()));
        }
        if response.content_length().is_some_and(|length| length > limit) {
            return Err(Fault::TooLarge);
        }
        Ok(response)
    }

    pub async fn read(&self, source: &str, limit: u64) -> Result<Vec<u8>, Fault> {
        let mut response = self.answer(source, limit).await?;
        let mut body = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(|_| Fault::NoAnswer)? {
            body.extend_from_slice(&chunk);
            if u64::try_from(body.len()).unwrap_or(u64::MAX) > limit {
                return Err(Fault::TooLarge);
            }
        }
        Ok(body)
    }

    pub async fn fetch(
        &self,
        source: &str,
        published: &str,
        limit: u64,
        out: &mut (dyn Write + Send),
        received: Received<'_>,
    ) -> Result<(), Fault> {
        let mut response = self.answer(source, limit).await?;
        let total = response.content_length();
        let mut digest = Hasher::like(published);
        let mut count = 0u64;
        while let Some(chunk) = response.chunk().await.map_err(|_| Fault::NoAnswer)? {
            count = count.saturating_add(u64::try_from(chunk.len()).unwrap_or(u64::MAX));
            if count > limit {
                return Err(Fault::TooLarge);
            }
            digest.update(&chunk);
            out.write_all(&chunk).map_err(|e| Fault::Disk(e.to_string()))?;
            received(count, total);
        }
        if digest.finish() == published {
            Ok(())
        } else {
            Err(Fault::Mismatch)
        }
    }
}
