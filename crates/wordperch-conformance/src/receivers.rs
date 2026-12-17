//! The stand-in services a server posts to on its own (`tests/integration/receivers.py`), and reading what they got:
//! a Web Push message opened with the device's keys (RFC 8291) and its VAPID token checked (RFC 8292).
//!
//! The device's keys are fixed here, so the suite can open every message. What a server sends at random (the
//! message's salt and its own one-time key, the ECDSA signature's nonce) is checked, then left out of what is
//! compared; what depends on the clock (a test message's ID, the token's expiry) is compared against the time it
//! names.

use std::time::Duration;

use anyhow::{Context as _, bail, ensure};
use base64::Engine as _;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use ring::{aead, agreement, digest, hkdf, signature};
use serde_json::{Value, json};

use crate::Receivers;

/// The device's private key for every Web Push device the suite registers: a fixed P-256 scalar.
const DEVICE_SCALAR: [u8; 32] = [
    0x2a, 0x71, 0x0c, 0x5e, 0x93, 0x44, 0x18, 0xd7, 0x6b, 0x02, 0xf9, 0x3c, 0x81, 0x57, 0xae, 0x10, 0x46, 0xcd, 0x29,
    0x7f, 0xb8, 0x05, 0x63, 0xe4, 0x1a, 0x9d, 0x30, 0x72, 0xc6, 0x0b, 0x58, 0x21,
];
/// The device's authentication secret.
pub const DEVICE_AUTH: [u8; 16] = *b"conformance-auth";

/// One request a stand-in recorded.
#[derive(Debug, Clone)]
pub struct Received {
    pub method: String,
    pub path: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    /// When it arrived, in Unix seconds.
    pub at: f64,
}

impl Received {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

/// The stand-ins' control interface.
#[derive(Debug)]
pub struct Stand {
    pub receivers: Receivers,
    http: reqwest::blocking::Client,
}

impl Stand {
    pub fn new(receivers: &Receivers) -> anyhow::Result<Self> {
        Ok(Self {
            receivers: receivers.clone(),
            http: reqwest::blocking::Client::builder()
                .timeout(Duration::from_secs(10))
                .build()?,
        })
    }

    /// The next `count` requests to `path` are answered `status` with `body`.
    pub fn answer(&self, path: &str, status: u16, body: &str, count: u32) -> anyhow::Result<()> {
        let asked = json!({"path": path, "status": status, "body": body, "count": count});
        self.http
            .post(format!("{}/answer", self.receivers.control))
            .json(&asked)
            .send()?
            .error_for_status()?;
        Ok(())
    }

    /// Forgets what reached paths under `prefix`, and the answers waiting there.
    pub fn clear(&self, prefix: &str) -> anyhow::Result<()> {
        self.http
            .post(format!("{}/clear", self.receivers.control))
            .json(&json!({ "prefix": prefix }))
            .send()?
            .error_for_status()?;
        Ok(())
    }

    /// Every request recorded under `prefix`, oldest first.
    pub fn requests(&self, prefix: &str) -> anyhow::Result<Vec<Received>> {
        let list: Vec<Value> = self
            .http
            // Prefixes are plain paths, which a query may hold as they are.
            .get(format!("{}/requests?prefix={prefix}", self.receivers.control))
            .send()?
            .error_for_status()?
            .json()?;
        list.iter().map(received).collect()
    }

    /// The requests under `prefix` once there are at least `count`, waiting up to `seconds`.
    pub fn wait(&self, prefix: &str, count: usize, seconds: u64) -> anyhow::Result<Vec<Received>> {
        let deadline = std::time::Instant::now() + Duration::from_secs(seconds);
        loop {
            let seen = self.requests(prefix)?;
            if seen.len() >= count {
                return Ok(seen);
            }
            if std::time::Instant::now() > deadline {
                bail!("{prefix} received {} of {count} requests in {seconds} s", seen.len());
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

fn received(value: &Value) -> anyhow::Result<Received> {
    let text = |key: &str| value[key].as_str().map(str::to_owned).context("a recorded request");
    let headers = value["headers"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|h| Some((h[0].as_str()?.to_owned(), h[1].as_str()?.to_owned())))
        .collect();
    Ok(Received {
        method: text("method")?,
        path: text("path")?,
        headers,
        body: STANDARD.decode(text("body")?)?,
        at: value["at"].as_f64().unwrap_or_default(),
    })
}

pub fn b64(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

fn unb64(text: &str) -> anyhow::Result<Vec<u8>> {
    Ok(URL_SAFE_NO_PAD.decode(text.trim_end_matches('='))?)
}

/// A push Topic: the first 32 characters of the message ID's SHA-256 in base64url.
pub fn topic(id: &str) -> String {
    b64(digest::digest(&digest::SHA256, id.as_bytes()).as_ref())[..32].to_owned()
}

/// A fresh copy of the device's private key (ring uses each one once).
#[allow(
    deprecated,
    reason = "ring's fixed-bytes source is the only way to give it a known ECDH key"
)]
fn device_key() -> anyhow::Result<agreement::EphemeralPrivateKey> {
    let fixed = ring::test::rand::FixedSliceRandom { bytes: &DEVICE_SCALAR };
    agreement::EphemeralPrivateKey::generate(&agreement::ECDH_P256, &fixed).map_err(|_| anyhow::anyhow!("device key"))
}

/// The device's public key, as it registers it (`p256dh`).
pub fn device_public() -> anyhow::Result<Vec<u8>> {
    Ok(device_key()?
        .compute_public_key()
        .map_err(|_| anyhow::anyhow!("device key"))?
        .as_ref()
        .to_vec())
}

struct Len(usize);

impl hkdf::KeyType for Len {
    fn len(&self) -> usize {
        self.0
    }
}

fn expand(prk: &hkdf::Prk, info: &[&[u8]], len: usize) -> anyhow::Result<Vec<u8>> {
    let mut out = vec![0; len];
    prk.expand(info, Len(len))
        .and_then(|okm| okm.fill(&mut out))
        .map_err(|_| anyhow::anyhow!("HKDF"))?;
    Ok(out)
}

/// An `aes128gcm` message opened with the device's keys: its record size, and its text with the padding taken off.
pub fn open(body: &[u8]) -> anyhow::Result<(u32, Vec<u8>)> {
    ensure!(body.len() > 21, "a Web Push body of {} bytes", body.len());
    let salt = &body[..16];
    let rs = u32::from_be_bytes(body[16..20].try_into()?);
    let id_len = usize::from(body[20]);
    ensure!(
        id_len == 65,
        "the key ID is {id_len} bytes, not the sender's 65-byte key"
    );
    let sender = &body[21..21 + id_len];
    let mut sealed = body[21 + id_len..].to_vec();
    let ua_public = device_public()?;
    let peer = agreement::UnparsedPublicKey::new(&agreement::ECDH_P256, sender);
    let secret = agreement::agree_ephemeral(device_key()?, &peer, <[u8]>::to_vec)
        .map_err(|_| anyhow::anyhow!("the sender's key isn't a P-256 point"))?;
    let auth = hkdf::Salt::new(hkdf::HKDF_SHA256, &DEVICE_AUTH).extract(&secret);
    let ikm = expand(&auth, &[b"WebPush: info\0", &ua_public, sender], 32)?;
    let prk = hkdf::Salt::new(hkdf::HKDF_SHA256, salt).extract(&ikm);
    let cek = expand(&prk, &[b"Content-Encoding: aes128gcm\0"], 16)?;
    let nonce: [u8; 12] = expand(&prk, &[b"Content-Encoding: nonce\0"], 12)?
        .try_into()
        .map_err(|_| anyhow::anyhow!("nonce"))?;
    let key =
        aead::LessSafeKey::new(aead::UnboundKey::new(&aead::AES_128_GCM, &cek).map_err(|_| anyhow::anyhow!("key"))?);
    let plain = key
        .open_in_place(
            aead::Nonce::assume_unique_for_key(nonce),
            aead::Aad::empty(),
            &mut sealed,
        )
        .map_err(|_| anyhow::anyhow!("the message doesn't open with the device's keys"))?;
    let end = plain
        .iter()
        .rposition(|b| *b != 0)
        .context("a record of padding only")?;
    ensure!(plain[end] == 2, "the last record's delimiter is {}, not 2", plain[end]);
    Ok((rs, plain[..end].to_vec()))
}

/// A VAPID `Authorization` header (`vapid t=<JWT>, k=<key>`) checked: the key signs the token, ES256. Gives the key
/// and the claims.
pub fn vapid(header: &str) -> anyhow::Result<(String, Value)> {
    let rest = header.strip_prefix("vapid t=").context("not a VAPID header")?;
    let (token, key) = rest.split_once(", k=").context("no k=")?;
    let parts: Vec<&str> = token.split('.').collect();
    ensure!(parts.len() == 3, "the token has {} parts", parts.len());
    let head: Value = serde_json::from_slice(&unb64(parts[0])?)?;
    ensure!(head == json!({"typ": "JWT", "alg": "ES256"}), "token header {head}");
    let public = unb64(key)?;
    signature::UnparsedPublicKey::new(&signature::ECDSA_P256_SHA256_FIXED, &public)
        .verify(format!("{}.{}", parts[0], parts[1]).as_bytes(), &unb64(parts[2])?)
        .map_err(|_| anyhow::anyhow!("the VAPID signature doesn't verify with its key"))?;
    Ok((key.to_owned(), serde_json::from_slice(&unb64(parts[1])?)?))
}
