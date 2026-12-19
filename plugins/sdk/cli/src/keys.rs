use std::fmt::Write as _;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use ring::digest::{SHA256, digest};
use ring::rand::{SecureRandom, SystemRandom};
use ring::signature::{ED25519, Ed25519KeyPair, KeyPair as _, UnparsedPublicKey};

pub const DOMAIN: &str = "wordperch-plugin-package-v1:";

const PKCS8_V1: [u8; 16] = [
    0x30, 0x2e, 0x02, 0x01, 0x00, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x04, 0x22, 0x04, 0x20,
];

pub fn sha256_hex(bytes: &[u8]) -> String {
    hex(digest(&SHA256, bytes).as_ref())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::with_capacity(bytes.len() * 2), |mut out, b| {
        let _ = write!(out, "{b:02x}");
        out
    })
}

pub fn message(sha256_hex: &str) -> String {
    format!("{DOMAIN}{}", sha256_hex.to_lowercase())
}

pub fn key_id(public: &[u8]) -> String {
    sha256_hex(public)[..16].to_owned()
}

pub fn verify(public: &[u8], sha256_hex: &str, signature: &[u8]) -> bool {
    public.len() == 32
        && signature.len() == 64
        && !small_order(public)
        && UnparsedPublicKey::new(&ED25519, public)
            .verify(message(sha256_hex).as_bytes(), signature)
            .is_ok()
}

fn small_order(key: &[u8]) -> bool {
    const fn top(first: u8) -> [u8; 32] {
        let mut bytes = [0xff; 32];
        bytes[0] = first;
        bytes[31] = 0x7f;
        bytes
    }
    const fn first(byte: u8) -> [u8; 32] {
        let mut bytes = [0; 32];
        bytes[0] = byte;
        bytes
    }
    const ENCODINGS: [[u8; 32]; 7] = [
        first(0),
        first(1),
        [
            0x26, 0xe8, 0x95, 0x8f, 0xc2, 0xb2, 0x27, 0xb0, 0x45, 0xc3, 0xf4, 0x89, 0xf2, 0xef, 0x98, 0xf0, 0xd5, 0xdf,
            0xac, 0x05, 0xd3, 0xc6, 0x33, 0x39, 0xb1, 0x38, 0x02, 0x88, 0x6d, 0x53, 0xfc, 0x05,
        ],
        [
            0xc7, 0x17, 0x6a, 0x70, 0x3d, 0x4d, 0xd8, 0x4f, 0xba, 0x3c, 0x0b, 0x76, 0x0d, 0x10, 0x67, 0x0f, 0x2a, 0x20,
            0x53, 0xfa, 0x2c, 0x39, 0xcc, 0xc6, 0x4e, 0xc7, 0xfd, 0x77, 0x92, 0xac, 0x03, 0x7a,
        ],
        top(0xec),
        top(0xed),
        top(0xee),
    ];
    let Some((key_last, key_rest)) = key.split_last() else {
        return false;
    };
    ENCODINGS.iter().any(|bad| {
        let [bad_rest @ .., bad_last] = bad;
        bad_rest == key_rest && *bad_last == key_last & 0x7f
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Signed {
    pub sha256: String,
    pub size: usize,
    pub key: String,
    pub ed25519: String,
}

impl Signed {
    pub fn index_lines(&self, url: &str) -> String {
        format!(
            "\"package\": {{\"url\": \"{url}\", \"sha256\": \"{}\", \"size\": {}}},\n\"signature\": {{\"key\": \"{}\", \"ed25519\": \"{}\"}}",
            self.sha256, self.size, self.key, self.ed25519
        )
    }
}

pub struct SigningKey {
    seed: [u8; 32],
    pair: Ed25519KeyPair,
}

impl std::fmt::Debug for SigningKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SigningKey")
            .field("key_id", &self.key_id())
            .finish_non_exhaustive()
    }
}

impl SigningKey {
    pub fn generate() -> Result<Self, String> {
        let mut seed = [0u8; 32];
        SystemRandom::new()
            .fill(&mut seed)
            .map_err(|_| "the system has no random source".to_owned())?;
        Self::from_seed(seed)
    }

    pub fn from_seed(seed: [u8; 32]) -> Result<Self, String> {
        let pair = Ed25519KeyPair::from_seed_unchecked(&seed).map_err(|_| "not an ed25519 seed".to_owned())?;
        Ok(Self { seed, pair })
    }

    pub fn read(text: &str, name: &str) -> Result<Self, String> {
        let line = |prefix: &str| text.lines().find_map(|l| l.strip_prefix(prefix)).map(str::trim);
        let not_a_key = || format!("{name} isn't a key file made by keygen.");
        let (Some(private), Some(public)) = (line("private "), line("public ")) else {
            return Err(not_a_key());
        };
        let der = STANDARD.decode(private).map_err(|_| not_a_key())?;
        let public = STANDARD.decode(public).map_err(|_| not_a_key())?;
        let pair = Ed25519KeyPair::from_pkcs8_maybe_unchecked(&der).map_err(|_| not_a_key())?;
        let seed: [u8; 32] = der.get(16..48).and_then(|s| s.try_into().ok()).ok_or_else(not_a_key)?;
        if pair.public_key().as_ref() != public.as_slice() {
            return Err(format!("{name}'s public key doesn't match its private key."));
        }
        Ok(Self { seed, pair })
    }

    pub fn file_text(&self) -> String {
        let mut der = PKCS8_V1.to_vec();
        der.extend_from_slice(&self.seed);
        format!("private {}\npublic {}\n", STANDARD.encode(der), self.public_base64())
    }

    pub fn public(&self) -> &[u8] {
        self.pair.public_key().as_ref()
    }

    pub fn public_base64(&self) -> String {
        STANDARD.encode(self.public())
    }

    pub fn key_id(&self) -> String {
        key_id(self.public())
    }

    pub fn sign(&self, package: &[u8]) -> Signed {
        let sha256 = sha256_hex(package);
        let signature = self.pair.sign(message(&sha256).as_bytes());
        Signed {
            size: package.len(),
            key: self.key_id(),
            ed25519: STANDARD.encode(signature.as_ref()),
            sha256,
        }
    }
}
