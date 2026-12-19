use std::time::Duration;

use anyhow::{Context as _, bail, ensure};
use base64::Engine as _;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use ring::{aead, agreement, digest, hkdf, signature};
use serde_json::{Value, json};

use crate::Receivers;
use crate::json::Lookup as _;

const DEVICE_SCALAR: [u8; 32] = [
    0x2a, 0x71, 0x0c, 0x5e, 0x93, 0x44, 0x18, 0xd7, 0x6b, 0x02, 0xf9, 0x3c, 0x81, 0x57, 0xae, 0x10, 0x46, 0xcd, 0x29,
    0x7f, 0xb8, 0x05, 0x63, 0xe4, 0x1a, 0x9d, 0x30, 0x72, 0xc6, 0x0b, 0x58, 0x21,
];
pub const DEVICE_AUTH: [u8; 16] = *b"conformance-auth";

#[derive(Debug, Clone)]
pub struct Received {
    pub method: String,
    pub path: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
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

    pub fn answer(&self, path: &str, status: u16, body: &str, count: u32) -> anyhow::Result<()> {
        let asked = json!({"path": path, "status": status, "body": body, "count": count});
        self.http
            .post(format!("{}/answer", self.receivers.control))
            .json(&asked)
            .send()?
            .error_for_status()?;
        Ok(())
    }

    pub fn clear(&self, prefix: &str) -> anyhow::Result<()> {
        self.http
            .post(format!("{}/clear", self.receivers.control))
            .json(&json!({ "prefix": prefix }))
            .send()?
            .error_for_status()?;
        Ok(())
    }

    pub fn requests(&self, prefix: &str) -> anyhow::Result<Vec<Received>> {
        let list: Vec<Value> = self
            .http
            .get(format!("{}/requests?prefix={prefix}", self.receivers.control))
            .send()?
            .error_for_status()?
            .json()?;
        list.iter().map(received).collect()
    }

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
            crate::clock::pause(Duration::from_millis(100));
        }
    }
}

fn received(value: &Value) -> anyhow::Result<Received> {
    let text = |key: &str| value.at(key).as_str().map(str::to_owned).context("a recorded request");
    let headers = value
        .at("headers")
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|h| Some((h.at(0).as_str()?.to_owned(), h.at(1).as_str()?.to_owned())))
        .collect();
    Ok(Received {
        method: text("method")?,
        path: text("path")?,
        headers,
        body: STANDARD.decode(text("body")?)?,
        at: value.at("at").as_f64().unwrap_or_default(),
    })
}

pub fn b64(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

fn unb64(text: &str) -> anyhow::Result<Vec<u8>> {
    Ok(URL_SAFE_NO_PAD.decode(text.trim_end_matches('='))?)
}

pub fn topic(id: &str) -> String {
    b64(digest::digest(&digest::SHA256, id.as_bytes()).as_ref())[..32].to_owned()
}

#[expect(
    deprecated,
    reason = "ring's fixed-bytes source is the only way to give it a known ECDH key"
)]
fn device_key() -> anyhow::Result<agreement::EphemeralPrivateKey> {
    let fixed = ring::test::rand::FixedSliceRandom { bytes: &DEVICE_SCALAR };
    agreement::EphemeralPrivateKey::generate(&agreement::ECDH_P256, &fixed).map_err(|_| anyhow::anyhow!("device key"))
}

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

pub fn open(body: &[u8]) -> anyhow::Result<(u32, Vec<u8>)> {
    ensure!(body.len() > 21, "a Web Push body of {} bytes", body.len());
    let (salt, rest) = body.split_first_chunk::<16>().context("no salt")?;
    let (rs, rest) = rest.split_first_chunk::<4>().context("no record size")?;
    let rs = u32::from_be_bytes(*rs);
    let (&id_len, rest) = rest.split_first().context("no key ID length")?;
    let id_len = usize::from(id_len);
    ensure!(
        id_len == 65,
        "the key ID is {id_len} bytes, not the sender's 65-byte key"
    );
    let (sender, sealed) = rest.split_at_checked(id_len).context("the sender's key is cut short")?;
    let mut sealed = sealed.to_vec();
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
    let unpadded = plain
        .iter()
        .rposition(|b| *b != 0)
        .and_then(|end| plain.get(..=end))
        .context("a record of padding only")?;
    let (&delimiter, record) = unpadded.split_last().context("a record of padding only")?;
    ensure!(delimiter == 2, "the last record's delimiter is {delimiter}, not 2");
    Ok((rs, record.to_vec()))
}

pub fn vapid(header: &str) -> anyhow::Result<(String, Value)> {
    let rest = header.strip_prefix("vapid t=").context("not a VAPID header")?;
    let (token, key) = rest.split_once(", k=").context("no k=")?;
    let parts: Vec<&str> = token.split('.').collect();
    let [header, claims, signed] = parts.as_slice() else {
        bail!("the token has {} parts", parts.len());
    };
    let head: Value = serde_json::from_slice(&unb64(header)?)?;
    ensure!(head == json!({"typ": "JWT", "alg": "ES256"}), "token header {head}");
    let public = unb64(key)?;
    signature::UnparsedPublicKey::new(&signature::ECDSA_P256_SHA256_FIXED, &public)
        .verify(format!("{header}.{claims}").as_bytes(), &unb64(signed)?)
        .map_err(|_| anyhow::anyhow!("the VAPID signature doesn't verify with its key"))?;
    Ok((key.to_owned(), serde_json::from_slice(&unb64(claims)?)?))
}
