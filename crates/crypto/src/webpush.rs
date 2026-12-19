use std::fmt::Write as _;

use base64::Engine as _;
use base64::engine::general_purpose::{GeneralPurpose, GeneralPurposeConfig, URL_SAFE_NO_PAD};
use base64::engine::{DecodePaddingMode, general_purpose};
use hmac::{KeyInit as _, Mac as _};
use ring::{aead, agreement, rand, signature};
use sha2::{Digest as _, Sha256};

use crate::Error;

pub const MAX_PLAINTEXT: usize = 3993;
const RECORD_SIZE: u32 = 4096;
const POINT: usize = 65;
const HEADER: usize = 16 + 4 + 1 + POINT;
const VAPID_SECONDS: i64 = 12 * 3600;
const JWT_HEADER: &str = r#"{"typ":"JWT","alg":"ES256"}"#;

const URL_SAFE_LENIENT: GeneralPurpose = GeneralPurpose::new(
    &base64::alphabet::URL_SAFE,
    GeneralPurposeConfig::new()
        .with_decode_padding_mode(DecodePaddingMode::RequireNone)
        .with_decode_allow_trailing_bits(true),
);

pub fn b64(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

pub fn unb64(text: &str) -> Option<Vec<u8>> {
    let trimmed = wordperch_core::utf16::trim(text).trim_end_matches('=');
    URL_SAFE_LENIENT.decode(trimmed).ok()
}

pub fn topic(id: &str) -> String {
    let mut text = b64(&Sha256::digest(id.as_bytes()));
    text.truncate(32);
    text
}

pub fn valid_public_key(raw: &[u8]) -> bool {
    if raw.len() != POINT {
        return false;
    }
    let Some((&4, coordinates)) = raw.split_first() else {
        return false;
    };
    let Some((x, y)) = coordinates.split_at_checked(32) else {
        return false;
    };
    if x.iter().all(|b| *b == 0) || y.iter().all(|b| *b == 0) {
        return false;
    }
    let Ok(probe) = agreement::EphemeralPrivateKey::generate(&agreement::ECDH_P256, &rand::SystemRandom::new()) else {
        return false;
    };
    agreement::agree_ephemeral(
        probe,
        &agreement::UnparsedPublicKey::new(&agreement::ECDH_P256, raw),
        |_| (),
    )
    .is_ok()
}

#[derive(Debug)]
pub struct Sender(agreement::EphemeralPrivateKey);

impl Sender {
    pub fn new() -> Result<Self, Error> {
        Self::from_random(&rand::SystemRandom::new())
    }

    pub fn from_random(random: &dyn rand::SecureRandom) -> Result<Self, Error> {
        agreement::EphemeralPrivateKey::generate(&agreement::ECDH_P256, random)
            .map(Self)
            .map_err(|_| Error::Random)
    }

    pub fn public(&self) -> Result<Vec<u8>, Error> {
        Ok(self
            .0
            .compute_public_key()
            .map_err(|_| Error::Push("the key has no public half"))?
            .as_ref()
            .to_vec())
    }

    fn agree(self, other: &[u8]) -> Result<Vec<u8>, Error> {
        agreement::agree_ephemeral(
            self.0,
            &agreement::UnparsedPublicKey::new(&agreement::ECDH_P256, other),
            <[u8]>::to_vec,
        )
        .map_err(|_| Error::Push("point not on P-256"))
    }
}

pub fn encrypt_fresh(plaintext: &[u8], ua_public: &[u8], auth: &[u8]) -> Result<Vec<u8>, Error> {
    let mut salt = [0; 16];
    crate::random(&mut salt)?;
    encrypt(plaintext, ua_public, auth, Sender::new()?, &salt)
}

pub fn encrypt(
    plaintext: &[u8],
    ua_public: &[u8],
    auth: &[u8],
    sender: Sender,
    salt: &[u8; 16],
) -> Result<Vec<u8>, Error> {
    if plaintext.len() > MAX_PLAINTEXT {
        return Err(Error::Push("message too long"));
    }
    if auth.len() != 16 {
        return Err(Error::Push("auth secret must be 16 octets"));
    }
    if !valid_public_key(ua_public) {
        return Err(Error::Push("point not on P-256"));
    }
    let as_public = sender.public()?;
    let shared = sender.agree(ua_public)?;
    let (cek, nonce) = content_keys(&shared, auth, ua_public, &as_public, salt);
    let mut sealed = Vec::with_capacity(HEADER + plaintext.len() + 17);
    sealed.extend_from_slice(salt);
    sealed.extend_from_slice(&RECORD_SIZE.to_be_bytes());
    sealed.push(65);
    sealed.extend_from_slice(&as_public);
    let mut record = plaintext.to_vec();
    record.push(2);
    let key = aead::LessSafeKey::new(aead::UnboundKey::new(&aead::AES_128_GCM, &cek).map_err(|_| Error::Encrypt)?);
    key.seal_in_place_append_tag(
        aead::Nonce::assume_unique_for_key(nonce),
        aead::Aad::empty(),
        &mut record,
    )
    .map_err(|_| Error::Encrypt)?;
    sealed.extend_from_slice(&record);
    Ok(sealed)
}

pub fn decrypt(body: &[u8], ua: Sender, auth: &[u8]) -> Result<Vec<u8>, Error> {
    if body.len() <= 21 {
        return Err(Error::Push("too short"));
    }
    let Some((header, keyed)) = body.split_first_chunk::<21>() else {
        return Err(Error::Push("too short"));
    };
    let salt: [u8; 16] = *header.first_chunk::<16>().ok_or(Error::Push("too short"))?;
    let [.., id_length] = *header;
    let id_length = usize::from(id_length);
    if id_length != POINT || body.len() <= 21 + id_length + 16 {
        return Err(Error::Push("bad header"));
    }
    let (as_public, sealed) = keyed.split_at_checked(id_length).ok_or(Error::Push("bad header"))?;
    let ua_public = ua.public()?;
    let shared = ua.agree(as_public)?;
    let (cek, nonce) = content_keys(&shared, auth, &ua_public, as_public, &salt);
    let key = aead::LessSafeKey::new(aead::UnboundKey::new(&aead::AES_128_GCM, &cek).map_err(|_| Error::Decrypt)?);
    let mut record = sealed.to_vec();
    let padded = key
        .open_in_place(
            aead::Nonce::assume_unique_for_key(nonce),
            aead::Aad::empty(),
            &mut record,
        )
        .map_err(|_| Error::Decrypt)?;
    let end = padded.iter().rposition(|b| *b != 0).ok_or(Error::Push("bad padding"))?;
    let Some((&2, content)) = padded.get(..=end).and_then(<[u8]>::split_last) else {
        return Err(Error::Push("bad padding"));
    };
    Ok(content.to_vec())
}

pub fn content_keys(
    shared: &[u8],
    auth: &[u8],
    ua_public: &[u8],
    as_public: &[u8],
    salt: &[u8],
) -> ([u8; 16], [u8; 12]) {
    let mut key_info = b"WebPush: info\0".to_vec();
    key_info.extend_from_slice(ua_public);
    key_info.extend_from_slice(as_public);
    let ikm = expand(&hmac(auth, shared), &key_info);
    let prk = hmac(salt, &ikm);
    let cek = expand(&prk, b"Content-Encoding: aes128gcm\0");
    let nonce = expand(&prk, b"Content-Encoding: nonce\0");
    (leading(cek), leading(nonce))
}

fn leading<const N: usize>(block: [u8; 32]) -> [u8; N] {
    let mut out = [0; N];
    for (slot, byte) in out.iter_mut().zip(block) {
        *slot = byte;
    }
    out
}

fn expand(prk: &[u8], info: &[u8]) -> [u8; 32] {
    let mut data = info.to_vec();
    data.push(1);
    hmac(prk, &data)
}

fn hmac(key: &[u8], data: &[u8]) -> [u8; 32] {
    let mut mac = hmac::Hmac::<Sha256>::new_from_slice(key).unwrap_or_else(|_| unreachable!("HMAC takes any key"));
    mac.update(data);
    mac.finalize().into_bytes().into()
}

#[derive(Debug)]
pub struct VapidKey {
    public: Vec<u8>,
    pair: signature::EcdsaKeyPair,
}

const PKCS8_PREFIX: [u8; 36] = [
    0x30, 0x81, 0x87, 0x02, 0x01, 0x00, 0x30, 0x13, 0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01, 0x06, 0x08,
    0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07, 0x04, 0x6d, 0x30, 0x6b, 0x02, 0x01, 0x01, 0x04, 0x20,
];
const PKCS8_MIDDLE: [u8; 5] = [0xa1, 0x44, 0x03, 0x42, 0x00];

impl VapidKey {
    pub fn new(public: &[u8], private: &[u8]) -> Result<Self, Error> {
        let pair = signature::EcdsaKeyPair::from_private_key_and_public_key(
            &signature::ECDSA_P256_SHA256_FIXED_SIGNING,
            private,
            public,
            &rand::SystemRandom::new(),
        )
        .map_err(|_| Error::Push("not a P-256 key pair"))?;
        Ok(Self {
            public: public.to_vec(),
            pair,
        })
    }

    pub fn generate() -> Result<(Self, zeroize::Zeroizing<Vec<u8>>), Error> {
        let random = rand::SystemRandom::new();
        let document = signature::EcdsaKeyPair::generate_pkcs8(&signature::ECDSA_P256_SHA256_FIXED_SIGNING, &random)
            .map_err(|_| Error::Random)?;
        let bytes = document.as_ref();
        let (Some(prefix), Some(scalar), Some(middle), Some(point)) = (
            bytes.get(..36),
            bytes.get(36..68),
            bytes.get(68..73),
            bytes.get(73..138),
        ) else {
            return Err(Error::Push("unexpected key document"));
        };
        if bytes.len() != 138 || *prefix != PKCS8_PREFIX || *middle != PKCS8_MIDDLE {
            return Err(Error::Push("unexpected key document"));
        }
        let private = zeroize::Zeroizing::new(scalar.to_vec());
        Ok((Self::new(point, &private)?, private))
    }

    pub fn public(&self) -> &[u8] {
        &self.public
    }

    pub fn header(&self, audience: &str, subject: &str, now: i64) -> Result<String, Error> {
        let claims = format!(
            r#"{{"aud":{},"exp":{},"sub":{}}}"#,
            json_string(audience),
            now + VAPID_SECONDS,
            json_string(subject)
        );
        let signed = format!("{}.{}", b64(JWT_HEADER.as_bytes()), b64(claims.as_bytes()));
        let signature = self
            .pair
            .sign(&rand::SystemRandom::new(), signed.as_bytes())
            .map_err(|_| Error::Push("signing failed"))?;
        Ok(format!(
            "vapid t={signed}.{}, k={}",
            b64(signature.as_ref()),
            b64(&self.public)
        ))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Vapid {
    pub header: String,
    pub claims: String,
    pub key: Vec<u8>,
}

pub fn verify_vapid(header: &str) -> Result<Vapid, Error> {
    let bad = Error::Push("not a VAPID header");
    let rest = header.strip_prefix("vapid t=").ok_or(bad)?;
    let (token, key) = rest.split_once(", k=").ok_or(Error::Push("not a VAPID header"))?;
    let key = unb64(key).ok_or(Error::Push("not a VAPID key"))?;
    let mut parts = token.split('.');
    let (Some(h), Some(c), Some(s), None) = (parts.next(), parts.next(), parts.next(), parts.next()) else {
        return Err(Error::Push("not a JWT"));
    };
    let signature = unb64(s).ok_or(Error::Push("not a JWT"))?;
    signature::UnparsedPublicKey::new(&signature::ECDSA_P256_SHA256_FIXED, &key)
        .verify(format!("{h}.{c}").as_bytes(), &signature)
        .map_err(|_| Error::Push("the signature doesn't verify"))?;
    let text = |part: &str| unb64(part).and_then(|b| String::from_utf8(b).ok());
    Ok(Vapid {
        header: text(h).ok_or(Error::Push("not a JWT"))?,
        claims: text(c).ok_or(Error::Push("not a JWT"))?,
        key,
    })
}

fn json_string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\u{c}' => out.push_str("\\f"),
            '\r' => out.push_str("\\r"),
            c if u32::from(c) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

pub fn standard_b64(bytes: &[u8]) -> String {
    general_purpose::STANDARD.encode(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn b(text: &str) -> Vec<u8> {
        unb64(text).expect("base64url")
    }

    #[test]
    fn the_rfc_intermediate_keys_match() {
        let (cek, nonce) = content_keys(
            &b("kyrL1jIIOHEzg3sM2ZWRHDRB62YACZhhSlknJ672kSs"),
            &b("BTBZMqHH6r4Tts7J_aSIgg"),
            &b("BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4"),
            &b("BP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A8"),
            &b("DGv6ra1nlYgDCS1FRnbzlw"),
        );
        assert_eq!(cek.to_vec(), b("oIhVW04MRdy2XN9CiKLxTg"));
        assert_eq!(nonce.to_vec(), b("4h_95klXJ5E_qnoN"));
    }

    #[test]
    fn a_fresh_message_only_its_device_can_read() {
        let device = Sender::new().expect("key");
        let public = device.public().expect("public");
        let secret: Vec<u8> = (0..16).collect();
        let body = encrypt_fresh(br#"{"title":"Dune is in your library"}"#, &public, &secret).expect("encrypt");
        assert_eq!(
            decrypt(&body, device, &secret).expect("decrypt"),
            br#"{"title":"Dune is in your library"}"#
        );
        assert!(decrypt(&body, Sender::new().expect("key"), &secret).is_err());
        assert!(encrypt_fresh(&[0; MAX_PLAINTEXT + 1], &public, &secret).is_err());
        assert!(encrypt_fresh(&[0; 3], &public, &[0; 15]).is_err());
        let mut zero = vec![0; 65];
        zero[0] = 4;
        assert!(!valid_public_key(&zero));
        assert!(valid_public_key(&public));
    }

    #[test]
    fn the_vapid_token_verifies_with_the_key_it_names() {
        let (key, private) = VapidKey::generate().expect("key");
        assert_eq!(private.len(), 32);
        let header = key
            .header("https://fcm.googleapis.com", "mailto:owner@example.org", 1_000)
            .expect("header");
        let read = verify_vapid(&header).expect("verifies");
        assert_eq!(read.header, JWT_HEADER);
        assert_eq!(
            read.claims,
            r#"{"aud":"https://fcm.googleapis.com","exp":44200,"sub":"mailto:owner@example.org"}"#
        );
        assert_eq!(read.key, key.public());
        let again = VapidKey::new(key.public(), &private).expect("same key");
        assert!(verify_vapid(&again.header("https://a.example", "x\"\u{1}", 0).expect("header")).is_ok());
        assert!(verify_vapid(&header.replace("k=", "k=A")).is_err());
    }

    #[test]
    fn strings_and_topics_are_written_in_their_fixed_form() {
        assert_eq!(
            json_string("a\"\\\u{8}\t\n\u{c}\r\u{1}\u{1f}é/"),
            r#""a\"\\\b\t\n\f\r\u0001\u001fé/""#
        );
        assert_eq!(topic("test-1").len(), 32);
        assert_eq!(unb64(" AQ== \n"), Some(vec![1]));
        assert_eq!(unb64("AR"), Some(vec![1]));
        assert_eq!(unb64("A"), None);
        assert_eq!(unb64("A+"), None);
    }
}
