use std::io::Write;
use std::time::Duration;

use reqwest::{Url, header, redirect};
use sha2::Digest as _;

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
            Self::Mismatch => "The download doesn't match the recipe's SHA-256, so it was thrown away".to_owned(),
            Self::Disk(why) => format!("The download could not be saved: {why}"),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Downloader {
    client: reqwest::Client,
    loopback_http: bool,
}

impl Downloader {
    pub fn new() -> Result<Self, Fault> {
        let client = reqwest::Client::builder()
            .tls_backend_preconfigured(wordperch_net::tls())
            .redirect(redirect::Policy::custom(follow))
            .no_proxy()
            .user_agent("WordPerch")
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

    #[doc(hidden)]
    #[must_use]
    pub fn allowing_loopback_http_for_tests(mut self) -> Self {
        self.loopback_http = true;
        self
    }

    fn allowed(&self, url: &Url) -> bool {
        url.scheme() == "https" || (self.loopback_http && url.host_str().is_some_and(loopback))
    }

    pub async fn fetch(
        &self,
        source: &str,
        sha256: &str,
        limit: u64,
        out: &mut (dyn Write + Send),
    ) -> Result<(), Fault> {
        let url = Url::parse(source)
            .ok()
            .filter(|url| self.allowed(url))
            .ok_or(Fault::Address)?;
        let mut response = self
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
        let mut digest = sha2::Sha256::new();
        let mut received = 0u64;
        while let Some(chunk) = response.chunk().await.map_err(|_| Fault::NoAnswer)? {
            received = received.saturating_add(u64::try_from(chunk.len()).unwrap_or(u64::MAX));
            if received > limit {
                return Err(Fault::TooLarge);
            }
            digest.update(&chunk);
            out.write_all(&chunk).map_err(|e| Fault::Disk(e.to_string()))?;
        }
        if wordperch_crypto::tokens::to_hex(&digest.finalize()) == sha256 {
            Ok(())
        } else {
            Err(Fault::Mismatch)
        }
    }
}
