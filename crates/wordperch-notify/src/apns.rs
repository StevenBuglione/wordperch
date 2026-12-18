//! Silent wake-ups to iPhones and iPads through Apple's push service (APNs), for `wordperch relay` (M10, #270): a
//! port of Kotlin's `push/Relay.kt` `Apns`.
//!
//! The relay signs with the owner's own push key (a `.p8` from their Apple developer account). A wake-up carries
//! nothing but "check now": no title, no book.
//!
//! APNs takes only HTTP/2, so the client speaks nothing else: hyper's HTTP/2 client, over TLS offering only `h2`, on
//! one connection kept open between wake-ups as Java's client keeps it. reqwest isn't used: its `http2` feature
//! would turn on hyper-util's, and with it HTTP/2 on the front door's own listener, which Kotlin never offered.

use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use http_body_util::{BodyExt as _, Full};
use hyper::body::Bytes;
use hyper::client::conn::http2::SendRequest;
use ring::rand::SystemRandom;
use ring::signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair};
use wordperch_crypto::webpush::b64;
use wordperch_domain::kotlin;

/// Apple's production service.
pub const PRODUCTION: &str = "https://api.push.apple.com/";
/// Apple's service for development builds (`WORDPERCH_RELAY_APNS_SANDBOX=true`).
pub const SANDBOX: &str = "https://api.sandbox.push.apple.com/";
/// The app's bundle ID when none is set: APNs calls it the topic.
pub const TOPIC: &str = "com.wordperch.app";
/// A provider token is made again after 40 minutes: APNs wants one at most every 20 and refuses one older than 60.
const TOKEN_SECONDS: i64 = 40 * 60;
/// A wake-up APNs couldn't deliver at once is dropped after a day.
const EXPIRES_SECONDS: i64 = 86_400;

/// What came of a wake-up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Sent,
    /// The device token ended: the server forgets the device.
    Gone,
    Retry,
}

/// The owner's key and app, and a client for APNs.
pub struct Apns {
    key: EcdsaKeyPair,
    key_id: String,
    team_id: String,
    topic: String,
    base: String,
    link: Link,
    now: Arc<dyn Fn() -> i64 + Send + Sync>,
    /// The provider token and when it was made.
    token: Mutex<Option<(String, i64)>>,
}

impl std::fmt::Debug for Apns {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Apns")
            .field("key_id", &self.key_id)
            .field("team_id", &self.team_id)
            .field("topic", &self.topic)
            .field("base", &self.base)
            .finish_non_exhaustive()
    }
}

impl Apns {
    /// A client for the service at `base`: `https://<host>/`, or `http://<host>:<port>/` for a stand-in, which is
    /// then reached without TLS. Kotlin's limits: ten seconds to connect, fifteen for a wake-up, no proxy.
    pub fn new(key: EcdsaKeyPair, key_id: &str, team_id: &str, topic: &str, base: &str) -> Result<Self, String> {
        let link = Link::new(base)?;
        Ok(Self {
            key,
            key_id: key_id.to_owned(),
            team_id: team_id.to_owned(),
            topic: topic.to_owned(),
            base: base.to_owned(),
            link,
            now: Arc::new(|| {
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
            }),
            token: Mutex::new(None),
        })
    }

    /// The same client with another clock (seconds since the epoch), for tests.
    #[must_use]
    pub fn with_clock(mut self, now: impl Fn() -> i64 + Send + Sync + 'static) -> Self {
        self.now = Arc::new(now);
        self
    }

    /// The ES256 provider token (`providerToken`): `{"alg":"ES256","kid":…}` and `{"iss":…,"iat":…}`, written as
    /// Kotlin writes them, kept for 40 minutes.
    pub fn provider_token(&self) -> Result<String, String> {
        let mut cached = self.token.lock().unwrap_or_else(PoisonError::into_inner);
        let now = (self.now)();
        if let Some((token, issued)) = cached.as_ref()
            && now - issued < TOKEN_SECONDS
        {
            return Ok(token.clone());
        }
        let header = b64(format!(r#"{{"alg":"ES256","kid":"{}"}}"#, self.key_id).as_bytes());
        let claims = b64(format!(r#"{{"iss":"{}","iat":{now}}}"#, self.team_id).as_bytes());
        let signed = format!("{header}.{claims}");
        let signature = self
            .key
            .sign(&SystemRandom::new(), signed.as_bytes())
            .map_err(|_| "signing failed".to_owned())?;
        let token = format!("{signed}.{}", b64(signature.as_ref()));
        *cached = Some((token.clone(), now));
        Ok(token)
    }

    /// Wakes `device` (a hex APNs token) with a silent background push. Whatever fails before APNs answers is
    /// [`Outcome::Retry`], as the relay's route makes of Kotlin's exceptions.
    pub async fn wake(&self, device: &str, collapse: &str) -> Outcome {
        if !device_token(device) {
            return Outcome::Retry;
        }
        let Ok(token) = self.provider_token() else {
            return Outcome::Retry;
        };
        let now = (self.now)();
        let request = hyper::Request::post(format!("{}3/device/{device}", self.base))
            .header("authorization", format!("bearer {token}"))
            .header("apns-push-type", "background")
            .header("apns-priority", "5")
            .header("apns-topic", &self.topic)
            .header("apns-collapse-id", kotlin::take(collapse, 64).as_ref())
            .header("apns-expiration", (now + EXPIRES_SECONDS).to_string())
            .body(Full::new(Bytes::from_static(br#"{"aps":{"content-available":1}}"#)));
        let Ok(request) = request else {
            return Outcome::Retry;
        };
        let Some((status, body)) = self.link.send(request).await else {
            return Outcome::Retry;
        };
        outcome(status, &body)
    }
}

/// One HTTP/2 connection to APNs, made when first needed and again once it closes.
struct Link {
    host: String,
    port: u16,
    /// TLS settings offering only `h2`; `None` for a stand-in reached over plain HTTP/2.
    tls: Option<Arc<rustls::ClientConfig>>,
    sender: tokio::sync::Mutex<Option<SendRequest<Full<Bytes>>>>,
}

/// Kotlin's limits: `connectTimeout(10 s)`, and `timeout(15 s)` for each wake-up.
const CONNECT: Duration = Duration::from_secs(10);
const REQUEST: Duration = Duration::from_secs(15);

impl Link {
    fn new(base: &str) -> Result<Self, String> {
        let (tls, rest) = match base.split_once("://") {
            Some(("https", rest)) => (true, rest),
            Some(("http", rest)) => (false, rest),
            _ => return Err(format!("not an APNs address: {base}")),
        };
        let authority = rest.split('/').next().unwrap_or_default();
        let (host, port) = match authority.rsplit_once(':') {
            Some((host, port)) => (host, port.parse().map_err(|_| format!("not an APNs address: {base}"))?),
            None => (authority, if tls { 443 } else { 80 }),
        };
        let tls = tls.then(|| {
            let mut config = crate::guard::tls();
            config.alpn_protocols = vec![b"h2".to_vec()];
            Arc::new(config)
        });
        Ok(Self {
            host: host.to_owned(),
            port,
            tls,
            sender: tokio::sync::Mutex::new(None),
        })
    }

    /// Sends `request` and reads the whole reply: its status and body. `None` when anything fails first.
    async fn send(&self, request: hyper::Request<Full<Bytes>>) -> Option<(u16, String)> {
        let mut sender = self.sender().await?;
        let exchange = async {
            sender.ready().await.ok()?;
            let response = sender.send_request(request).await.ok()?;
            let status = response.status().as_u16();
            let body = response.into_body().collect().await.ok()?.to_bytes();
            Some((status, String::from_utf8_lossy(&body).into_owned()))
        };
        tokio::time::timeout(REQUEST, exchange).await.ok().flatten()
    }

    /// The open connection, or a new one.
    async fn sender(&self) -> Option<SendRequest<Full<Bytes>>> {
        let mut held = self.sender.lock().await;
        if let Some(sender) = held.as_ref().filter(|s| !s.is_closed()) {
            return Some(sender.clone());
        }
        let sender = tokio::time::timeout(CONNECT, self.connect()).await.ok().flatten()?;
        *held = Some(sender.clone());
        Some(sender)
    }

    async fn connect(&self) -> Option<SendRequest<Full<Bytes>>> {
        let stream = tokio::net::TcpStream::connect((self.host.as_str(), self.port))
            .await
            .ok()?;
        let Some(tls) = &self.tls else {
            return handshake(stream).await;
        };
        let name = rustls::pki_types::ServerName::try_from(self.host.clone()).ok()?;
        let stream = tokio_rustls::TlsConnector::from(Arc::clone(tls))
            .connect(name, stream)
            .await
            .ok()?;
        handshake(stream).await
    }
}

/// HTTP/2 over `io`, its connection driven on a task of its own until it closes.
async fn handshake<I>(io: I) -> Option<SendRequest<Full<Bytes>>>
where
    I: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
{
    let io = hyper_util::rt::TokioIo::new(io);
    let (sender, connection) = hyper::client::conn::http2::handshake(hyper_util::rt::TokioExecutor::new(), io)
        .await
        .ok()?;
    tokio::spawn(connection);
    Some(sender)
}

/// `200` is sent; `410`, or a reason saying the token is bad or for another app, means the device is gone.
fn outcome(status: u16, body: &str) -> Outcome {
    let reason = serde_json::from_str::<serde_json::Value>(body)
        .ok()
        .and_then(|v| v.get("reason").and_then(|r| r.as_str().map(str::to_owned)));
    match (status, reason.as_deref()) {
        (200, _) => Outcome::Sent,
        (410, _) | (_, Some("BadDeviceToken" | "DeviceTokenNotForTopic")) => Outcome::Gone,
        _ => Outcome::Retry,
    }
}

/// `[0-9a-f]{64,200}`: the form of an APNs device token the relay accepts.
pub fn device_token(text: &str) -> bool {
    (64..=200).contains(&text.len()) && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Reads an Apple `.p8` key (`Apns.key`): PEM armour around PKCS#8. The errors are the texts Kotlin's start-up
/// prints. *ring* needs the public key inside the document, as Apple's files have it; a key without it, or on
/// another curve, is refused with the JDK's "invalid key format".
pub fn read_key(file: &Path) -> Result<EcdsaKeyPair, String> {
    let bytes = std::fs::read(file).map_err(|e| read_error(file, &e))?;
    let text = std::str::from_utf8(&bytes).map_err(|e| {
        let length = e.error_len().unwrap_or(bytes.len() - e.valid_up_to());
        format!("Input length = {length}")
    })?;
    let body: String = kotlin::lines(text)
        .into_iter()
        .filter(|line| !line.starts_with("-----"))
        .collect();
    let der = java_base64(kotlin::trim(&body))?;
    EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &der, &SystemRandom::new())
        .map_err(|_| "java.security.InvalidKeyException: invalid key format".to_owned())
}

/// The JDK's messages for a file it can't read: the path for a missing or forbidden file, the system's text else.
fn read_error(file: &Path, error: &std::io::Error) -> String {
    match error.kind() {
        std::io::ErrorKind::NotFound | std::io::ErrorKind::PermissionDenied => java_path(file),
        _ => system_text(error),
    }
}

/// The system's text for an error, without Rust's ` (os error N)`, as Java's exceptions carry it.
pub fn system_text(error: &std::io::Error) -> String {
    let text = error.to_string();
    match text.rfind(" (os error ") {
        Some(at) if text.ends_with(')') => text[..at].to_owned(),
        _ => text,
    }
}

/// `Path.of(text).toString()`: repeated slashes made one and a trailing slash dropped.
fn java_path(file: &Path) -> String {
    let text = file.to_string_lossy();
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if !(c == '/' && out.ends_with('/')) {
            out.push(c);
        }
    }
    if out.len() > 1 && out.ends_with('/') {
        out.pop();
    }
    out
}

/// `Base64.getDecoder().decode(String)`, with its exceptions' messages: the text as ISO-8859-1 octets (`?` for a
/// character outside it), the standard alphabet, padding optional but checked where present.
fn java_base64(text: &str) -> Result<Vec<u8>, String> {
    let src: Vec<u8> = text
        .chars()
        .map(|c| u8::try_from(u32::from(c)).unwrap_or(b'?'))
        .collect();
    if src.is_empty() {
        return Ok(Vec::new());
    }
    if src.len() < 2 {
        return Err("Input byte[] should at least have 2 bytes for base64 bytes".into());
    }
    let mut out = Vec::with_capacity(src.len() / 4 * 3 + 2);
    let (mut bits, mut shift, mut at) = (0u32, 18i32, 0usize);
    while at < src.len() {
        let byte = src[at];
        at += 1;
        let Some(value) = sextet(byte) else {
            if byte == b'=' {
                if (shift == 6 && (at == src.len() || src[at] != b'=')) || shift == 18 {
                    return Err("Input byte array has wrong 4-byte ending unit".into());
                }
                if shift == 6 {
                    at += 1;
                }
                break;
            }
            return Err(format!("Illegal base64 character {}", java_hex(byte)));
        };
        bits |= value << shift;
        shift -= 6;
        if shift < 0 {
            out.extend_from_slice(&bits.to_be_bytes()[1..]);
            (bits, shift) = (0, 18);
        }
    }
    let unit = bits.to_be_bytes();
    match shift {
        6 => out.push(unit[1]),
        0 => out.extend_from_slice(&unit[1..3]),
        12 => return Err("Last unit does not have enough valid bits".into()),
        _ => {}
    }
    if at < src.len() {
        return Err(format!("Input byte array has incorrect ending byte at {at}"));
    }
    Ok(out)
}

fn sextet(byte: u8) -> Option<u32> {
    let value = match byte {
        b'A'..=b'Z' => byte - b'A',
        b'a'..=b'z' => byte - b'a' + 26,
        b'0'..=b'9' => byte - b'0' + 52,
        b'+' => 62,
        b'/' => 63,
        _ => return None,
    };
    Some(u32::from(value))
}

/// `Integer.toString(byte, 16)` of a signed Java byte.
fn java_hex(byte: u8) -> String {
    if byte < 0x80 {
        format!("{byte:x}")
    } else {
        format!("-{:x}", 256 - u16::from(byte))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::signature::{ECDSA_P256_SHA256_FIXED, UnparsedPublicKey};
    use std::sync::atomic::{AtomicI64, Ordering};
    use wordperch_testkit::apns::{Apple, key};

    fn client(apple: &Apple, clock: &Arc<AtomicI64>) -> (Apns, Vec<u8>) {
        let key = key().unwrap();
        let folder = std::env::temp_dir().join(format!("apns-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join(format!("AuthKey_{}.p8", clock.load(Ordering::SeqCst)));
        std::fs::write(&file, &key.pem).unwrap();
        let pair = read_key(&file).unwrap();
        let clock = Arc::clone(clock);
        let apns = Apns::new(pair, "KEY123", "TEAM456", TOPIC, &apple.base())
            .unwrap()
            .with_clock(move || clock.load(Ordering::SeqCst));
        (apns, key.public)
    }

    /// Kotlin's `RelayTest.aWakeUpIsSilentSignedAndCarriesNoNews`, over HTTP/2.
    #[tokio::test]
    async fn a_wake_up_is_silent_signed_and_carries_no_news() {
        let apple = Apple::start().unwrap();
        let clock = Arc::new(AtomicI64::new(1_000));
        let (apns, public) = client(&apple, &clock);
        let device = "ab".repeat(32);
        assert_eq!(apns.wake(&device, "topic-1").await, Outcome::Sent);
        let seen = apple.seen();
        let [wake] = seen.as_slice() else { panic!("{seen:?}") };
        assert_eq!(wake.version, "HTTP/2.0");
        assert_eq!(
            (wake.method.as_str(), wake.path.as_str()),
            ("POST", format!("/3/device/{device}").as_str())
        );
        assert_eq!(wake.header("apns-push-type"), Some("background"));
        assert_eq!(wake.header("apns-priority"), Some("5"));
        assert_eq!(wake.header("apns-topic"), Some("com.wordperch.app"));
        assert_eq!(wake.header("apns-collapse-id"), Some("topic-1"));
        assert_eq!(wake.header("apns-expiration"), Some("87400"));
        assert_eq!(wake.body, r#"{"aps":{"content-available":1}}"#);

        // The provider token verifies with the owner's key and names their key and team.
        let jwt = wake.header("authorization").unwrap().strip_prefix("bearer ").unwrap();
        let parts: Vec<&str> = jwt.split('.').collect();
        let decode = |part: &str| String::from_utf8(wordperch_crypto::webpush::unb64(part).unwrap()).unwrap();
        assert_eq!(decode(parts[0]), r#"{"alg":"ES256","kid":"KEY123"}"#);
        assert_eq!(decode(parts[1]), r#"{"iss":"TEAM456","iat":1000}"#);
        let signature = wordperch_crypto::webpush::unb64(parts[2]).unwrap();
        let signed = format!("{}.{}", parts[0], parts[1]);
        UnparsedPublicKey::new(&ECDSA_P256_SHA256_FIXED, &public)
            .verify(signed.as_bytes(), &signature)
            .unwrap();
        // The same token is used for a while, then made again.
        assert_eq!(apns.provider_token().unwrap(), jwt);
        clock.fetch_add(41 * 60, Ordering::SeqCst);
        assert_ne!(apns.provider_token().unwrap(), jwt);

        for (status, body, outcome) in [
            (410, "", Outcome::Gone),
            (400, r#"{"reason":"BadDeviceToken"}"#, Outcome::Gone),
            (400, r#"{"reason":"DeviceTokenNotForTopic"}"#, Outcome::Gone),
            (403, r#"{"reason":"ExpiredProviderToken"}"#, Outcome::Retry),
            (503, "", Outcome::Retry),
            (201, "", Outcome::Retry),
        ] {
            apple.reply(status, body);
            assert_eq!(apns.wake(&device, "x").await, outcome, "{status} {body}");
        }
        // A token of another form never reaches APNs.
        assert_eq!(apns.wake("AB", "x").await, Outcome::Retry);
        assert_eq!(apple.seen().len(), 7);
    }

    #[tokio::test]
    async fn an_unreachable_service_is_a_retry() {
        let apple = Apple::start().unwrap();
        let base = apple.base();
        drop(apple);
        let pair = EcdsaKeyPair::from_pkcs8(
            &ECDSA_P256_SHA256_FIXED_SIGNING,
            EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &SystemRandom::new())
                .unwrap()
                .as_ref(),
            &SystemRandom::new(),
        )
        .unwrap();
        let apns = Apns::new(pair, "K", "T", TOPIC, &base).unwrap();
        assert_eq!(apns.wake(&"0".repeat(64), "x").await, Outcome::Retry);
    }

    #[test]
    fn device_tokens_are_lower_case_hex_of_64_to_200() {
        assert!(device_token(&"0".repeat(64)) && device_token(&"f".repeat(200)));
        assert!(!device_token(&"0".repeat(63)) && !device_token(&"0".repeat(201)));
        assert!(!device_token(&"AB".repeat(32)) && !device_token(&"é".repeat(64)));
    }

    /// The messages `Base64.getDecoder().decode` throws, recorded from JDK 17.
    #[test]
    fn keys_decode_as_the_jdk_decodes_them() {
        for (text, decoded) in [
            ("not base64!", Err("Illegal base64 character 20")),
            ("AAAA", Ok(vec![0, 0, 0])),
            ("QQ", Ok(vec![65])),
            ("QQ=", Err("Input byte array has wrong 4-byte ending unit")),
            ("QQ==", Ok(vec![65])),
            ("Q", Err("Input byte[] should at least have 2 bytes for base64 bytes")),
            ("QUJD=", Err("Input byte array has wrong 4-byte ending unit")),
            ("QQ==QQ", Err("Input byte array has incorrect ending byte at 4")),
            ("QUJDR", Err("Last unit does not have enough valid bits")),
            ("éééé", Err("Illegal base64 character -17")),
            ("😀AAA", Err("Illegal base64 character 3f")),
            ("", Ok(vec![])),
            ("QUJD====", Err("Input byte array has wrong 4-byte ending unit")),
            ("QR==", Ok(vec![65])),
            ("QUI=", Ok(vec![65, 66])),
            ("QUI", Ok(vec![65, 66])),
            ("QUI==", Err("Input byte array has incorrect ending byte at 4")),
            ("Q===", Err("Last unit does not have enough valid bits")),
            ("QUJDRA=", Err("Input byte array has wrong 4-byte ending unit")),
            ("QUJDRA=x", Err("Input byte array has wrong 4-byte ending unit")),
        ] {
            assert_eq!(java_base64(text), decoded.map_err(str::to_owned), "{text}");
        }
    }

    #[test]
    fn unreadable_keys_fail_with_kotlins_messages() {
        let folder = std::env::temp_dir().join(format!("keys-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let error = |name: &str, bytes: &[u8]| {
            let file = folder.join(name);
            std::fs::write(&file, bytes).unwrap();
            read_key(&file).unwrap_err()
        };
        let armoured = |body: &str| format!("-----BEGIN PRIVATE KEY-----\n{body}\n-----END PRIVATE KEY-----\n");
        assert_eq!(
            error("garbage.p8", armoured("not base64!").as_bytes()),
            "Illegal base64 character 20"
        );
        assert_eq!(
            error("short.p8", armoured("AAAA").as_bytes()),
            "java.security.InvalidKeyException: invalid key format"
        );
        assert_eq!(error("latin.p8", b"\xff\xfe\n"), "Input length = 1");
        assert_eq!(read_key(&folder).unwrap_err(), "Is a directory");
        let missing = folder.join("none").join("AuthKey.p8");
        assert_eq!(read_key(&missing).unwrap_err(), missing.display().to_string());
        assert_eq!(java_path(Path::new("/a//b/")), "/a/b");
        // Apple's layout, with CRLF line ends, reads.
        let apple = key().unwrap().pem.replace('\n', "\r\n");
        let file = folder.join("AuthKey.p8");
        std::fs::write(&file, apple).unwrap();
        assert!(read_key(&file).is_ok());
    }
}
