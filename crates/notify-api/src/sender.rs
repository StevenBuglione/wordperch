use crate::push::Device;
use crate::push::Message;
use wordperch_core::db::Db;
use wordperch_core::utf16;
use wordperch_crypto::webpush::VapidKey;

#[derive(Debug, Clone)]
pub struct Options {
    pub relay: Option<String>,
    pub relay_secret: Option<String>,
    pub allow_private: bool,
    pub subject: String,
}

impl Options {
    pub fn read(var: &impl Fn(&str) -> Option<String>, public_origin: &str) -> Result<Self, &'static str> {
        let set = |name: &str| var(name).filter(|v| !utf16::is_blank(v));
        let relay = match set("WORDPERCH_PUSH_RELAY") {
            Some(relay) => {
                let trimmed = utf16::trim(&relay);
                let base = format!("{}/", trimmed.strip_suffix('/').unwrap_or(trimmed));
                let uri = wordperch_accounts_api::identity::java_server_uri(&base)
                    .ok_or("WORDPERCH_PUSH_RELAY must be https.")?;
                if uri.scheme != "https" && !matches!(uri.host, "127.0.0.1" | "localhost") {
                    return Err("WORDPERCH_PUSH_RELAY must be https.");
                }
                Some(base)
            }
            None => None,
        };
        let relay_secret = set("WORDPERCH_PUSH_RELAY_SECRET");
        if relay.is_some() && relay_secret.is_none() {
            return Err("Set WORDPERCH_PUSH_RELAY_SECRET, the secret the relay was started with.");
        }
        let subject = set("WORDPERCH_PUSH_CONTACT")
            .or_else(|| public_origin.starts_with("https://").then(|| public_origin.to_owned()))
            .unwrap_or_else(|| "mailto:wordperch@localhost".into());
        Ok(Self {
            relay,
            relay_secret,
            allow_private: var("WORDPERCH_PUSH_ALLOW_PRIVATE").as_deref() == Some("true"),
            subject,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Sent,
    Gone,
    Retry,
}

pub trait Sender<D: Db> {
    fn send(
        options: &Options,
        device: &Device,
        message: &Message,
        vapid: &VapidKey,
        now: i64,
    ) -> impl ::core::future::Future<Output = (Outcome, Option<String>)> + Send;
}
