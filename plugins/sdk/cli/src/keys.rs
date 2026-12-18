//! Registry signing (#95, unchanged by #269): ed25519 over `wordperch-plugin-package-v1:` and the package's SHA-256 in
//! lowercase hex. Key files keep the format of the retired JDK tool, `SignPluginPackage.java`, so keys it made still
//! sign: `private <base64 PKCS#8>` and `public <base64 raw key>` lines. The tool is archived at
//! <https://github.com/StevenBuglione/wordperch/blob/337dcb69a751f28594397e3bdcaa7b81f43d4de7/tools/plugins/SignPluginPackage.java>.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use ring::digest::{SHA256, digest};
use ring::rand::{SecureRandom, SystemRandom};
use ring::signature::{ED25519, Ed25519KeyPair, KeyPair as _, UnparsedPublicKey};

/// What every package signature signs before the digest.
pub const DOMAIN: &str = "wordperch-plugin-package-v1:";

/// PKCS#8 v1 for an Ed25519 private key (RFC 8410) up to the 32-byte seed, as the JDK writes it.
const PKCS8_V1: [u8; 16] = [
    0x30, 0x2e, 0x02, 0x01, 0x00, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x04, 0x22, 0x04, 0x20,
];

/// The SHA-256 of `bytes` in lowercase hex.
pub fn sha256_hex(bytes: &[u8]) -> String {
    hex(digest(&SHA256, bytes).as_ref())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// The message a package's signature signs.
pub fn message(sha256_hex: &str) -> String {
    format!("{DOMAIN}{}", sha256_hex.to_lowercase())
}

/// A key's id, as registries and Admin show it: the first 16 hex digits of the SHA-256 of the 32 raw key bytes.
pub fn key_id(public: &[u8]) -> String {
    sha256_hex(public)[..16].to_owned()
}

/// Whether `signature` is `public`'s signature of the package with this digest, under the server's rules: a mirror of
/// `wordperch_plugins::signing::verify` (the server's workspace isn't this one), which is ring's ed25519, refusing
/// any signature not exactly 64 bytes and any key of small order. Only for checking this tool's own output.
pub fn verify(public: &[u8], sha256_hex: &str, signature: &[u8]) -> bool {
    public.len() == 32
        && signature.len() == 64
        && !small_order(public)
        && UnparsedPublicKey::new(&ED25519, public)
            .verify(message(sha256_hex).as_bytes(), signature)
            .is_ok()
}

/// Whether `key` encodes a point of order 1, 2, 4 or 8, as `wordperch_plugins::signing` lists them.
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
    ENCODINGS
        .iter()
        .any(|bad| bad[..31] == key[..31] && bad[31] == key[31] & 0x7f)
}

/// A package's index entry fields, as a registry lists them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Signed {
    pub sha256: String,
    pub size: usize,
    /// The signing key's id.
    pub key: String,
    /// The signature, base64.
    pub ed25519: String,
}

impl Signed {
    /// The `package` and `signature` lines for a registry's index, as the retired JDK tool printed them.
    pub fn index_lines(&self, url: &str) -> String {
        format!(
            "\"package\": {{\"url\": \"{url}\", \"sha256\": \"{}\", \"size\": {}}},\n\"signature\": {{\"key\": \"{}\", \"ed25519\": \"{}\"}}",
            self.sha256, self.size, self.key, self.ed25519
        )
    }
}

/// A publisher's ed25519 key pair.
pub struct SigningKey {
    seed: [u8; 32],
    pair: Ed25519KeyPair,
}

impl SigningKey {
    /// A new key from the system's random source.
    pub fn generate() -> Result<Self, String> {
        let mut seed = [0u8; 32];
        SystemRandom::new()
            .fill(&mut seed)
            .map_err(|_| "the system has no random source".to_owned())?;
        Self::from_seed(seed)
    }

    /// The key with this 32-byte seed (RFC 8032's private key).
    pub fn from_seed(seed: [u8; 32]) -> Result<Self, String> {
        let pair = Ed25519KeyPair::from_seed_unchecked(&seed).map_err(|_| "not an ed25519 seed".to_owned())?;
        Ok(Self { seed, pair })
    }

    /// Reads a key file. `name` names it in errors.
    pub fn read(text: &str, name: &str) -> Result<Self, String> {
        let line = |prefix: &str| text.lines().find_map(|l| l.strip_prefix(prefix)).map(str::trim);
        let not_a_key = || format!("{name} isn't a key file made by keygen.");
        let (Some(private), Some(public)) = (line("private "), line("public ")) else {
            return Err(not_a_key());
        };
        let der = STANDARD.decode(private).map_err(|_| not_a_key())?;
        let public = STANDARD.decode(public).map_err(|_| not_a_key())?;
        let pair = Ed25519KeyPair::from_pkcs8_maybe_unchecked(&der).map_err(|_| not_a_key())?;
        // Both PKCS#8 forms carry the seed right after the v1 prefix (v2 adds the public key after it).
        let seed: [u8; 32] = der.get(16..48).and_then(|s| s.try_into().ok()).ok_or_else(not_a_key)?;
        if pair.public_key().as_ref() != public.as_slice() {
            return Err(format!("{name}'s public key doesn't match its private key."));
        }
        Ok(Self { seed, pair })
    }

    /// The key file's text: the private key as PKCS#8 v1, which the JDK reads too, and the raw public key.
    pub fn file_text(&self) -> String {
        let mut der = PKCS8_V1.to_vec();
        der.extend_from_slice(&self.seed);
        format!("private {}\npublic {}\n", STANDARD.encode(der), self.public_base64())
    }

    pub fn public(&self) -> &[u8] {
        self.pair.public_key().as_ref()
    }

    /// The public key owners add in Admin → Plugins → Registries.
    pub fn public_base64(&self) -> String {
        STANDARD.encode(self.public())
    }

    pub fn key_id(&self) -> String {
        key_id(self.public())
    }

    /// Signs a package's bytes.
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
