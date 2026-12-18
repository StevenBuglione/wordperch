//! Sending one message to one device (Kotlin `PushSender`): Web Push to the device's push service, or a wake request to
//! the owner's relay for an iPhone or iPad. This is only the relay's client; the relay is `wordperch relay`, whose
//! APNs half is [`crate::apns`].

use std::time::Duration;

use wordperch_crypto::webpush::{self, VapidKey};
use wordperch_domain::kotlin;

use crate::guard::{self, Policy};
use crate::push::{Device, Message, collapse_spaces, endpoint_form};

/// How the server delivers push (`PushOptions`): the relay's base address (ending in `/`) and its secret when the
/// owner runs one, whether push services on the home network are allowed, and how push services reach the owner.
#[derive(Debug, Clone)]
pub struct Options {
    pub relay: Option<String>,
    pub relay_secret: Option<String>,
    pub allow_private: bool,
    pub subject: String,
}

impl Options {
    /// `PushOptions` as Kotlin's `Main.kt` reads `WORDPERCH_PUSH_*`: the relay must be https (or on this machine) and
    /// needs its secret; push services reach the owner at `WORDPERCH_PUSH_CONTACT`, else the https public origin.
    pub fn read(var: &impl Fn(&str) -> Option<String>, public_origin: &str) -> Result<Self, &'static str> {
        let set = |name: &str| var(name).filter(|v| !kotlin::is_blank(v));
        let relay = match set("WORDPERCH_PUSH_RELAY") {
            Some(relay) => {
                let trimmed = kotlin::trim(&relay);
                let base = format!("{}/", trimmed.strip_suffix('/').unwrap_or(trimmed));
                let uri = wordperch_accounts::identity::java_server_uri(&base)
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

/// How often the push round runs: every minute, or `WORDPERCH_PUSH_ROUND_SECONDS` (1 to 60) so tests need not wait.
pub fn round_every(var: &impl Fn(&str) -> Option<String>) -> Result<Duration, &'static str> {
    match var("WORDPERCH_PUSH_ROUND_SECONDS") {
        None => Ok(Duration::from_secs(60)),
        Some(seconds) => match seconds.trim().parse::<u64>() {
            Ok(seconds @ 1..=60) => Ok(Duration::from_secs(seconds)),
            _ => Err("WORDPERCH_PUSH_ROUND_SECONDS must be 1 to 60."),
        },
    }
}

/// The outcome of one send: delivered, the subscription is gone, or try again later.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Sent,
    Gone,
    Retry,
}

const CONNECT: Duration = Duration::from_secs(10);
const REQUEST: Duration = Duration::from_secs(15);

/// `PushSender.send`: the outcome and, when it isn't sent, why (for the device's `last_error`).
pub async fn send(
    options: &Options,
    device: &Device,
    message: &Message,
    vapid: &VapidKey,
    now: i64,
) -> (Outcome, Option<String>) {
    if device.transport == "relay" {
        relay(options, device, message).await
    } else {
        web_push(options, device, message, vapid, now).await
    }
}

async fn web_push(
    options: &Options,
    device: &Device,
    message: &Message,
    vapid: &VapidKey,
    now: i64,
) -> (Outcome, Option<String>) {
    // Checked again before every send, so a name that later points inside is refused and the device dropped.
    let gone = || (Outcome::Gone, Some("invalid_push_endpoint".to_owned()));
    let Ok(endpoint) = endpoint_form(&device.endpoint, options.allow_private) else {
        return gone();
    };
    let port = endpoint
        .port
        .unwrap_or(if endpoint.scheme == "https" { 443 } else { 80 });
    let policy = Policy::Push {
        allow_private: options.allow_private,
    };
    let Some(checked) = guard::check(&endpoint.host, port, policy).await else {
        return gone();
    };
    let body = match encrypted(device, message) {
        Ok(body) => body,
        Err(why) => return (Outcome::Retry, Some(why)),
    };
    let authorization = match vapid.header(&endpoint.audience(), &options.subject, now) {
        Ok(header) => header,
        Err(error) => return (Outcome::Retry, Some(error.to_string())),
    };
    let Some(client) = guard::pinned(&checked, CONNECT, REQUEST) else {
        return (Outcome::Retry, Some("the HTTP client could not be made".into()));
    };
    let sent = client
        .post(&device.endpoint)
        .header("Content-Encoding", "aes128gcm")
        .header("Content-Type", "application/octet-stream")
        .header("TTL", "86400")
        .header("Urgency", "normal")
        // A topic replaces an undelivered message about the same news rather than piling up.
        .header("Topic", webpush::topic(&message.id))
        .header("Authorization", authorization)
        .body(body)
        .send()
        .await;
    let response = match sent {
        Ok(response) => response,
        Err(error) => return (Outcome::Retry, Some(error.to_string())),
    };
    let status = response.status().as_u16();
    let text = response.bytes().await.unwrap_or_default();
    // Push services explain a refusal in a line of text; kept short for the log, never shown to readers.
    let why = kotlin::take(&collapse_spaces(&String::from_utf8_lossy(&text)), 160).into_owned();
    match status {
        200..=299 => (Outcome::Sent, None),
        404 | 410 => (
            Outcome::Gone,
            Some(format!("push service says the subscription ended ({status}: {why})")),
        ),
        400 | 403 | 413 => (
            Outcome::Retry,
            Some(format!("push service refused the message ({status}: {why})")),
        ),
        _ => (Outcome::Retry, Some(format!("push service answered {status}: {why}"))),
    }
}

/// The message as Kotlin's `Json { encodeDefaults = false }` writes it, encrypted for the device.
fn encrypted(device: &Device, message: &Message) -> Result<Vec<u8>, String> {
    let null = || "Required value was null.".to_owned();
    let p256dh = device.p256dh.as_deref().ok_or_else(null)?;
    let auth = device.auth.as_deref().ok_or_else(null)?;
    let bad = || "Illegal base64 character".to_owned();
    let json = serde_json::to_vec(message).map_err(|e| e.to_string())?;
    webpush::encrypt_fresh(
        &json,
        &webpush::unb64(p256dh).ok_or_else(bad)?,
        &webpush::unb64(auth).ok_or_else(bad)?,
    )
    .map_err(|e| match e {
        wordperch_crypto::Error::Push(reason) => reason.to_owned(),
        other => other.to_string(),
    })
}

/// The relay is told only which device to wake: no title, no book, nothing the reader wrote.
async fn relay(options: &Options, device: &Device, message: &Message) -> (Outcome, Option<String>) {
    let Some(base) = &options.relay else {
        return (Outcome::Gone, Some("relay is off".into()));
    };
    let payload = serde_json::json!({ "token": device.endpoint, "collapse": webpush::topic(&message.id) }).to_string();
    let Some(client) = guard::client(CONNECT, REQUEST) else {
        return (Outcome::Retry, Some("the HTTP client could not be made".into()));
    };
    let sent = client
        .post(format!("{base}v1/wake"))
        .header("Content-Type", "application/json")
        .header(
            "Authorization",
            format!("Bearer {}", options.relay_secret.as_deref().unwrap_or_default()),
        )
        .body(payload)
        .send()
        .await;
    match sent.map(|r| r.status().as_u16()) {
        Ok(200..=299) => (Outcome::Sent, None),
        Ok(410) => (Outcome::Gone, Some("relay says the device token ended".into())),
        Ok(status) => (Outcome::Retry, Some(format!("relay answered {status}"))),
        Err(error) => (Outcome::Retry, Some(error.to_string())),
    }
}
