mod service;

use std::time::Duration;

use wordperch_core::utf16;
use wordperch_crypto::webpush::{self, VapidKey};

use crate::push::{Device, Message, collapse_spaces, endpoint_form};
use wordperch_net::{self as guard, Policy};
pub use wordperch_notify_api::sender::{Options, Outcome};

pub fn round_every(var: &impl Fn(&str) -> Option<String>) -> Result<Duration, &'static str> {
    match var("WORDPERCH_PUSH_ROUND_SECONDS") {
        None => Ok(Duration::from_secs(60)),
        Some(seconds) => match seconds.trim().parse::<u64>() {
            Ok(seconds @ 1..=60) => Ok(Duration::from_secs(seconds)),
            _ => Err("WORDPERCH_PUSH_ROUND_SECONDS must be 1 to 60."),
        },
    }
}

const CONNECT: Duration = Duration::from_secs(10);
const REQUEST: Duration = Duration::from_secs(15);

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
    let why = utf16::take(&collapse_spaces(&String::from_utf8_lossy(&text)), 160).into_owned();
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
    .map_err(|e| {
        if let wordperch_crypto::Error::Push(reason) = e {
            reason.to_owned()
        } else {
            e.to_string()
        }
    })
}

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
