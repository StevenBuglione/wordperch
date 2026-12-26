use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use ring::rand::SystemRandom;
use ring::signature::{ECDSA_P256_SHA256_ASN1_SIGNING, EcdsaKeyPair, KeyPair as _};
use serde_json::json;
use sha2::{Digest, Sha256};

use super::{BUNDLE, hex};

const P256: [u8; 26] = [
    0x30, 0x59, 0x30, 0x13, 0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01, 0x06, 0x08, 0x2a, 0x86, 0x48, 0xce,
    0x3d, 0x03, 0x01, 0x07, 0x03, 0x42, 0x00,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Curator,
    Verifier,
    Rival,
}

#[derive(Debug)]
pub(super) struct Staff {
    curator: EcdsaKeyPair,
    verifier: EcdsaKeyPair,
    rival: EcdsaKeyPair,
}

impl Staff {
    pub(super) fn hired() -> Option<Self> {
        Some(Self {
            curator: key_pair()?,
            verifier: key_pair()?,
            rival: key_pair()?,
        })
    }

    pub(super) const fn key(&self, role: Role) -> &EcdsaKeyPair {
        match role {
            Role::Curator => &self.curator,
            Role::Verifier => &self.verifier,
            Role::Rival => &self.rival,
        }
    }

    pub(super) fn public_key(&self, role: Role) -> String {
        pem(self.key(role).public_key().as_ref())
    }
}

pub(super) fn key_pair() -> Option<EcdsaKeyPair> {
    let rng = SystemRandom::new();
    let pkcs8 = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &rng).ok()?;
    EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, pkcs8.as_ref(), &rng).ok()
}

pub(super) fn bundle(key: &EcdsaKeyPair, subject: &str, flipped: bool) -> Option<Vec<u8>> {
    let kind = "application/vnd.in-toto+json";
    let payload = json!({
        "_type": "https://in-toto.io/Statement/v1",
        "subject": [{"digest": {"sha256": subject.strip_prefix("sha256:")?}}],
        "predicateType": "https://sigstore.dev/cosign/sign/v1",
        "predicate": {},
    })
    .to_string();
    let message = format!("DSSEv1 {} {kind} {} {payload}", kind.len(), payload.len());
    let mut signature = key
        .sign(&SystemRandom::new(), message.as_bytes())
        .ok()?
        .as_ref()
        .to_vec();
    if let Some(last) = signature.last_mut().filter(|_| flipped) {
        *last ^= 1;
    }
    let bundle = json!({
        "mediaType": BUNDLE,
        "verificationMaterial": {"publicKey": {"hint": ""}},
        "dsseEnvelope": {
            "payload": STANDARD.encode(payload), "payloadType": kind, "signatures": [{"sig": STANDARD.encode(signature)}],
        },
    });
    Some(bundle.to_string().into_bytes())
}

pub(super) fn pem(point: &[u8]) -> String {
    let body = STANDARD.encode([&P256[..], point].concat());
    let (first, second) = body.split_at(64);
    format!("-----BEGIN PUBLIC KEY-----\n{first}\n{second}\n-----END PUBLIC KEY-----\n")
}

pub(super) fn key_id(point: &[u8]) -> String {
    hex(&Sha256::digest([&P256[..], point].concat()))[..16].to_owned()
}
