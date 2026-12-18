//! Signing against the recorded vectors (`tests/fixtures/crypto/plugin-signatures.json`, RFC 8032's published test
//! key): `sign` makes the recorded signature byte for byte, and key files have the recorded layout.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use ring::rand::SystemRandom;
use ring::signature::Ed25519KeyPair;
use serde_json::Value;
use wordperch_plugin_cli::keys::{DOMAIN, Signed, SigningKey, key_id, message, sha256_hex, verify};

fn vectors() -> Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../tests/fixtures/crypto/plugin-signatures.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).expect("plugin-signatures.json")).expect("JSON")
}

fn text(value: &Value) -> &str {
    value.as_str().expect("a string")
}

fn seed(vectors: &Value) -> [u8; 32] {
    let hex = text(&vectors["privateSeed"]);
    let bytes: Vec<u8> = (0..32)
        .map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap())
        .collect();
    bytes.try_into().unwrap()
}

#[test]
fn signing_makes_the_recorded_signature() {
    let vectors = vectors();
    let key = SigningKey::from_seed(seed(&vectors)).unwrap();
    assert_eq!(DOMAIN, text(&vectors["domain"]));
    assert_eq!(key.public_base64(), text(&vectors["publicKey"]));
    assert_eq!(key.key_id(), text(&vectors["keyId"]));
    let package = STANDARD.decode(text(&vectors["package"])).unwrap();
    let signed = key.sign(&package);
    let valid = &vectors["cases"][0];
    assert_eq!(text(&valid["name"]), "valid");
    assert_eq!(
        signed,
        Signed {
            sha256: text(&vectors["sha256"]).into(),
            size: package.len(),
            key: text(&vectors["keyId"]).into(),
            ed25519: text(&valid["signature"]).into(),
        }
    );
    assert_eq!(message(&signed.sha256), text(&vectors["message"]));
    // What `sign` prints for the vector package. crates/wordperch-plugins/tests/signing.rs checks these very lines
    // with the server's `signing::verify`, so this tool's output and the host's check can't drift apart.
    let printed = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../tests/fixtures/crypto/plugin-sign-output.txt"
    );
    let printed = std::fs::read_to_string(printed).expect("plugin-sign-output.txt");
    assert_eq!(format!("{}\n", signed.index_lines("vector-package.wasm")), printed);
}

/// The tool's check of its own signatures decides every case as the server's does (`rustAccepts`).
#[test]
fn verification_is_the_servers() {
    let vectors = vectors();
    for case in vectors["cases"].as_array().unwrap() {
        let name = text(&case["name"]);
        let expected = case["rustAccepts"].as_bool().unwrap();
        let public = STANDARD.decode(text(&case["publicKey"])).unwrap();
        let signature = STANDARD.decode(text(&case["signature"])).unwrap();
        assert_eq!(verify(&public, text(&case["sha256"]), &signature), expected, "{name}");
    }
}

#[test]
fn key_files_are_the_java_tools() {
    let vectors = vectors();
    let seed = seed(&vectors);
    let key = SigningKey::from_seed(seed).unwrap();
    let file = key.file_text();
    // PKCS#8 for an Ed25519 key: the RFC 8410 v1 prefix and the seed, 48 bytes.
    let mut pkcs8 = vec![
        0x30, 0x2e, 0x02, 0x01, 0x00, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x04, 0x22, 0x04, 0x20,
    ];
    pkcs8.extend_from_slice(&seed);
    assert_eq!(
        file,
        format!(
            "private {}\npublic {}\n",
            STANDARD.encode(&pkcs8),
            text(&vectors["publicKey"])
        )
    );
    let read = SigningKey::read(&file, "publisher.key").unwrap();
    assert_eq!(read.public(), key.public());
    assert_eq!(read.file_text(), file);

    // PKCS#8 v2 (with the public key), as ring and newer tools write it, reads too.
    let v2 = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap();
    let pair = Ed25519KeyPair::from_pkcs8(v2.as_ref()).unwrap();
    use ring::signature::KeyPair;
    let public = STANDARD.encode(pair.public_key().as_ref());
    let v2_file = format!("private {}\npublic {public}\n", STANDARD.encode(v2.as_ref()));
    assert_eq!(SigningKey::read(&v2_file, "v2.key").unwrap().public_base64(), public);

    let mismatched = format!("private {}\npublic {public}\n", STANDARD.encode(&pkcs8));
    assert_eq!(
        SigningKey::read(&mismatched, "publisher.key").err().unwrap(),
        "publisher.key's public key doesn't match its private key."
    );
    assert_eq!(
        SigningKey::read("nothing", "x.key").err().unwrap(),
        "x.key isn't a key file made by keygen."
    );
}

#[test]
fn a_new_key_signs_what_it_verifies() {
    let key = SigningKey::generate().unwrap();
    let signed = key.sign(b"a package");
    assert_eq!(signed.sha256, sha256_hex(b"a package"));
    assert_eq!(signed.key, key_id(key.public()));
    let signature = STANDARD.decode(&signed.ed25519).unwrap();
    assert!(verify(key.public(), &signed.sha256, &signature));
    assert!(verify(key.public(), &signed.sha256.to_uppercase(), &signature));
    assert!(!verify(key.public(), &sha256_hex(b"another package"), &signature));
}
