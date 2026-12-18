//! Package signatures (Kotlin `PluginSignatures`, #95): ed25519 over [`DOMAIN`] followed by the package's SHA-256 in
//! lowercase hex. A registry signs each package it lists; the host installs a package only if a key the owner added
//! for that registry signed it.
//!
//! Verification is ring's, which is stricter than the JDK's by design (R5, decided for M9). Besides everything the
//! JDK refuses, it refuses:
//!
//! - a signature that is not exactly 64 bytes (the JDK accepted 65, ignoring the extra byte);
//! - a public key of small order (the identity, and points of order 2, 4 and 8), whatever the signature. With such a
//!   key, `R = identity, S = 0` verifies for every message under the JDK.
//!
//! No real key or signature can be either: both can only be crafted. It keeps refusing what the JDK refuses, such as a
//! non-canonical `S` (`S + L`) and 63-byte signatures, and still accepts a digest written in capitals, because the
//! message is always built from the lowercase digest. `tests/fixtures/crypto/plugin-signatures.json` records each case
//! (`jdkAccepts`, `rustAccepts`) and `docs/v2.0/platform/plugin-publishing.md` tells publishers.

use base64::Engine as _;
use base64::alphabet::STANDARD;
use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};
use ring::signature::{ED25519, UnparsedPublicKey};

/// The signed message's prefix (`PluginSignatures.DOMAIN`).
pub const DOMAIN: &str = "wordperch-plugin-package-v1:";

/// The length of a raw ed25519 public key.
pub const KEY_BYTES: usize = 32;

/// Java's `Base64.getDecoder()`: the standard alphabet, padding optional but checked when present, trailing bits
/// ignored, nothing else (no whitespace, no URL-safe characters).
const JAVA_BASE64: GeneralPurpose = GeneralPurpose::new(
    &STANDARD,
    GeneralPurposeConfig::new()
        .with_decode_padding_mode(DecodePaddingMode::Indifferent)
        .with_decode_allow_trailing_bits(true),
);

/// The message a registry signs for a package with this digest: [`DOMAIN`] and the digest in lowercase.
pub fn message(sha256: &str) -> String {
    format!("{DOMAIN}{}", sha256.to_ascii_lowercase())
}

/// A key's short name: the first 16 hex characters of the SHA-256 of its raw bytes (`PluginSignatures.keyId`).
pub fn key_id(raw: &[u8]) -> String {
    wordperch_crypto::tokens::plugin_key_id(raw)
}

/// A key as the owner pastes it: 32 bytes in base64, trimmed as Kotlin trims. `None` when it isn't one
/// (`PluginSignatures.decodeKey`).
pub fn decode_key(text: &str) -> Option<[u8; KEY_BYTES]> {
    decode_base64(wordperch_domain::kotlin::trim(text))?.try_into().ok()
}

/// Base64 as Java's basic decoder reads it, or `None`.
pub fn decode_base64(text: &str) -> Option<Vec<u8>> {
    JAVA_BASE64.decode(text).ok()
}

/// Whether `signature` is `key`'s ed25519 signature of [`message`]`(sha256)`, with the stricter rules above.
pub fn verify(key: &[u8], sha256: &str, signature: &[u8]) -> bool {
    if key.len() != KEY_BYTES || signature.len() != 64 || small_order(key) {
        return false;
    }
    UnparsedPublicKey::new(&ED25519, key)
        .verify(message(sha256).as_bytes(), signature)
        .is_ok()
}

/// Whether `key` encodes a point of order 1, 2, 4 or 8, by either sign of x. These are every such encoding: the
/// y-coordinates 0, 1, -1 and the two of order 8, and the non-canonical p and p + 1 (as libsodium's list).
fn small_order(key: &[u8]) -> bool {
    const ENCODINGS: [[u8; KEY_BYTES]; 7] = [
        [0; 32],
        [
            1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        ],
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
    const fn top(first: u8) -> [u8; KEY_BYTES] {
        let mut bytes = [0xff; KEY_BYTES];
        bytes[0] = first;
        bytes[31] = 0x7f;
        bytes
    }
    ENCODINGS
        .iter()
        .any(|bad| bad[..31] == key[..31] && bad[31] == key[31] & 0x7f)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_decode_as_java_reads_them() {
        let key = "11qYAYKxCrfVS/7TyWQHOg7hcvPapiMlrwIaaPcHURo=";
        assert!(decode_key(key).is_some());
        assert!(decode_key(&format!("  {key}\n")).is_some(), "trimmed");
        assert!(decode_key(key.trim_end_matches('=')).is_some(), "padding is optional");
        assert!(
            decode_key("11qYAYKxCrfVS/7TyWQHOg7hcvPapiMlrwIaaPcHUQ==").is_none(),
            "31 bytes"
        );
        assert!(
            decode_key("11qYAYKxCrfVS_7TyWQHOg7hcvPapiMlrwIaaPcHURo=").is_none(),
            "URL-safe"
        );
        assert!(
            decode_key("11qYAYKx CrfVS/7TyWQHOg7hcvPapiMlrwIaaPcHURo=").is_none(),
            "inner space"
        );
        assert_eq!(decode_base64("QR=="), Some(b"A".to_vec()), "trailing bits are ignored");
    }

    #[test]
    fn the_message_is_the_domain_and_the_lowercase_digest() {
        assert_eq!(message("ABCdef"), "wordperch-plugin-package-v1:abcdef");
    }
}
