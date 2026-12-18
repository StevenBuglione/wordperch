//! Package signatures against the recorded vectors (`tests/fixtures/crypto/plugin-signatures.json`, R5): every case
//! is decided as `rustAccepts` records, and Rust differs from the JDK only where M9 decided it would be stricter.
#![allow(clippy::expect_used)]

use serde_json::Value;
use sha2::{Digest, Sha256};
use wordperch_plugins::signing;

fn vectors() -> Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/crypto/plugin-signatures.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).expect("the vectors")).expect("JSON")
}

fn text<'a>(value: &'a Value, name: &str) -> &'a str {
    value[name].as_str().unwrap_or_else(|| panic!("{name} is text"))
}

#[test]
fn every_case_is_decided_as_the_vectors_record() {
    let vectors = vectors();
    let cases = vectors["cases"].as_array().expect("cases");
    assert_eq!(cases.len(), 11);
    let mut stricter = Vec::new();
    for case in cases {
        let name = text(case, "name");
        let key = signing::decode_base64(text(case, "publicKey")).expect("a key in base64");
        let signature = signing::decode_base64(text(case, "signature")).expect("a signature in base64");
        let accepts = signing::verify(&key, text(case, "sha256"), &signature);
        assert_eq!(Some(accepts), case["rustAccepts"].as_bool(), "{name}");
        let jdk = case["jdkAccepts"].as_bool().expect("jdkAccepts");
        assert!(accepts <= jdk, "{name}: Rust may only be stricter than the JDK");
        if accepts != jdk {
            stricter.push(name);
        }
    }
    assert_eq!(
        stricter,
        ["a 65-byte signature", "the identity as key, R = identity, S = 0"],
        "only the cases M9 decided"
    );
}

#[test]
fn the_message_key_id_and_digest_match_the_vectors() {
    let vectors = vectors();
    let package = signing::decode_base64(text(&vectors, "package")).expect("the package");
    let sha256 = wordperch_crypto::tokens::to_hex(&Sha256::digest(&package));
    assert_eq!(sha256, text(&vectors, "sha256"));
    assert_eq!(signing::DOMAIN, text(&vectors, "domain"));
    assert_eq!(signing::message(&sha256), text(&vectors, "message"));
    assert_eq!(signing::message(&sha256.to_uppercase()), text(&vectors, "message"));
    let key = signing::decode_key(text(&vectors, "publicKey")).expect("a key");
    assert_eq!(signing::key_id(&key), text(&vectors, "keyId"));
}

#[test]
fn every_small_order_key_is_refused_with_either_sign() {
    // R = identity and S = 0 verifies for any message under a key of order 1, 2, 4 or 8 when nothing checks the key.
    let identity_r: Vec<u8> = [&[1u8][..], &[0; 63]].concat();
    let sha256 = "c2e83a7409e813d23c8b877e4accbf50b5f639af6afcd228be88e70f2226c02a";
    let mut small = vec![[0u8; 32]];
    let mut one = [0u8; 32];
    one[0] = 1;
    small.push(one);
    for first in [0xec, 0xed, 0xee] {
        let mut key = [0xff; 32];
        key[0] = first;
        key[31] = 0x7f;
        small.push(key);
    }
    for key in small {
        let mut negative = key;
        negative[31] |= 0x80;
        assert!(!signing::verify(&key, sha256, &identity_r), "{key:02x?}");
        assert!(!signing::verify(&negative, sha256, &identity_r), "{negative:02x?}");
    }
}

/// The `wordperch-plugin sign` command (plugins/sdk/cli, the guests' workspace) printed these lines for the vector
/// package; its own test checks it still does. They must pass the host's check as a registry's index would carry them.
#[test]
fn what_the_sign_command_prints_verifies_here() {
    let vectors = vectors();
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/crypto/plugin-sign-output.txt"
    );
    let printed = std::fs::read_to_string(path).expect("plugin-sign-output.txt");
    let entry: Value = serde_json::from_str(&format!("{{{printed}}}")).expect("index entry fields");
    let package = signing::decode_base64(text(&vectors, "package")).expect("the package");
    let sha256 = wordperch_crypto::tokens::to_hex(&Sha256::digest(&package));
    assert_eq!(text(&entry["package"], "sha256"), sha256);
    assert_eq!(entry["package"]["size"].as_u64(), Some(package.len() as u64));
    let key = signing::decode_key(text(&vectors, "publicKey")).expect("a key");
    assert_eq!(text(&entry["signature"], "key"), signing::key_id(&key));
    let signature = signing::decode_base64(text(&entry["signature"], "ed25519")).expect("base64");
    assert!(signing::verify(&key, text(&entry["package"], "sha256"), &signature));
}
