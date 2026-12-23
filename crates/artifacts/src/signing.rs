use std::collections::BTreeMap;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use ring::signature::{ECDSA_P256_SHA256_ASN1, UnparsedPublicKey};
use serde::Deserialize;

pub const BUNDLE: &str = "application/vnd.dev.sigstore.bundle.v0.3+json";
pub const KEY_BYTES: usize = 65;
pub const WORDPERCH_KEYS: &[&str] = &[];
const _: () = assert!(WORDPERCH_KEYS.len() <= 2, "one key in use and one ready to take over");

const PAYLOAD: &str = "application/vnd.in-toto+json";
const STATEMENT: &str = "https://in-toto.io/Statement/v1";
const SIGNED: &str = "https://sigstore.dev/cosign/sign/v1";
const PEM_HEAD: &str = "-----BEGIN PUBLIC KEY-----";
const PEM_TAIL: &str = "-----END PUBLIC KEY-----";
const P256: [u8; 26] = [
    0x30, 0x59, 0x30, 0x13, 0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01, 0x06, 0x08, 0x2a, 0x86, 0x48, 0xce,
    0x3d, 0x03, 0x01, 0x07, 0x03, 0x42, 0x00,
];
const UNCOMPRESSED: u8 = 4;

pub type Keys = BTreeMap<String, Vec<u8>>;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Bundle {
    dsse_envelope: Envelope,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Envelope {
    payload: String,
    payload_type: String,
    signatures: Vec<Signature>,
}

#[derive(Deserialize)]
struct Signature {
    sig: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Statement {
    #[serde(rename = "_type")]
    kind: String,
    predicate_type: String,
    subject: Vec<Subject>,
}

#[derive(Deserialize)]
struct Subject {
    digest: BTreeMap<String, String>,
}

pub fn decode_key(text: &str) -> Option<[u8; KEY_BYTES]> {
    let text = text.trim();
    let body = text
        .strip_prefix(PEM_HEAD)
        .map_or(Some(text), |rest| rest.trim_end().strip_suffix(PEM_TAIL))?;
    let body: String = body.split_whitespace().collect();
    let der = STANDARD.decode(body).ok()?;
    let point: [u8; KEY_BYTES] = der.strip_prefix(&P256)?.try_into().ok()?;
    (point.first() == Some(&UNCOMPRESSED)).then_some(point)
}

pub fn key_id(point: &[u8; KEY_BYTES]) -> String {
    wordperch_crypto::tokens::plugin_key_id(&[&P256[..], point].concat())
}

pub fn wordperch_keys() -> Keys {
    WORDPERCH_KEYS
        .iter()
        .filter_map(|text| decode_key(text))
        .map(|raw| (key_id(&raw), raw.to_vec()))
        .collect()
}

pub fn message(kind: &str, payload: &[u8]) -> Vec<u8> {
    let head = format!("DSSEv1 {} {kind} {} ", kind.len(), payload.len());
    [head.as_bytes(), payload].concat()
}

pub fn signer(bundle: &[u8], digest: &str, keys: &Keys) -> Option<String> {
    let Envelope {
        payload,
        payload_type,
        signatures,
    } = serde_json::from_slice::<Bundle>(bundle).ok()?.dsse_envelope;
    let [signature] = signatures.as_slice() else {
        return None;
    };
    let payload = STANDARD.decode(payload).ok()?;
    let signature = STANDARD.decode(&signature.sig).ok()?;
    let message = message(&payload_type, &payload);
    let key = keys.iter().find(|(_, key)| {
        UnparsedPublicKey::new(&ECDSA_P256_SHA256_ASN1, key.as_slice())
            .verify(&message, &signature)
            .is_ok()
    })?;
    let statement: Statement = serde_json::from_slice(&payload).ok()?;
    let [subject] = statement.subject.as_slice() else {
        return None;
    };
    let about = payload_type == PAYLOAD
        && statement.kind == STATEMENT
        && statement.predicate_type == SIGNED
        && subject.digest.get("sha256").map(String::as_str) == digest.strip_prefix("sha256:");
    about.then(|| key.0.clone())
}
