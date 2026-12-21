#![expect(clippy::expect_used, reason = "tests fail by panicking")]

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use wordperch_artifacts::signing::{self, Keys};

const KEY: &str = include_str!("../../../tests/fixtures/plugins/cosign/cosign.pub");
const OTHER: &str = include_str!("../../../tests/fixtures/plugins/cosign/other.pub");
const BUNDLE: &str = include_str!("../../../tests/fixtures/plugins/cosign/bundle.json");
const MANIFEST: &[u8] = include_bytes!("../../../tests/fixtures/plugins/cosign/manifest.json");

fn keys(texts: &[&str]) -> Keys {
    texts
        .iter()
        .map(|text| {
            let key = signing::decode_key(text).expect("a key");
            (signing::key_id(&key), key.to_vec())
        })
        .collect()
}

fn digest() -> String {
    format!("sha256:{}", wordperch_crypto::tokens::to_hex(&Sha256::digest(MANIFEST)))
}

#[test]
fn what_cosign_signed_verifies_with_its_public_key_alone() {
    let signer = signing::signer(BUNDLE.as_bytes(), &digest(), &keys(&[OTHER, KEY]));
    assert_eq!(signer.as_deref(), Some("45fd1a91b53601f6"));
}

#[test]
fn another_key_or_package_is_refused() {
    let refused = |digest: &str, keys: &Keys| signing::signer(BUNDLE.as_bytes(), digest, keys).is_none();
    assert!(refused(&digest(), &keys(&[OTHER])), "another key");
    assert!(refused(&digest(), &Keys::new()), "no keys");
    assert!(
        refused(&format!("sha256:{}", "0".repeat(64)), &keys(&[KEY])),
        "another package"
    );
    let before = Keys::from([("0123456789abcdef".to_owned(), vec![7; 32])]);
    assert!(refused(&digest(), &before), "a key from before OCI");
}

#[test]
fn a_changed_bundle_is_refused() {
    let whole: Value = serde_json::from_str(BUNDLE).expect("JSON");
    let payload = whole["dsseEnvelope"]["payload"].as_str().expect("a payload");
    let statement = String::from_utf8(STANDARD.decode(payload).expect("base64")).expect("text");
    let zeros = "0".repeat(64);
    let hex = digest().replace("sha256:", "");
    let changes = [
        ("payload", json!(STANDARD.encode(statement.replace(&hex, &zeros)))),
        ("payloadType", json!("application/json")),
        ("signatures", json!([])),
        ("signatures", json!([{"sig": "AAAA"}])),
    ];
    for (field, value) in changes {
        let mut bundle = whole.clone();
        bundle["dsseEnvelope"][field] = value;
        let bundle = bundle.to_string();
        for digest in [digest(), format!("sha256:{zeros}")] {
            assert!(
                signing::signer(bundle.as_bytes(), &digest, &keys(&[KEY])).is_none(),
                "{field}"
            );
        }
    }
    assert!(signing::signer(b"not json", &digest(), &keys(&[KEY])).is_none());
}

#[test]
fn a_key_is_read_however_it_was_pasted() {
    let whole = signing::decode_key(KEY);
    assert!(whole.is_some());
    assert_eq!(signing::decode_key(&KEY.replace('\n', " ")), whole, "on one line");
    assert_eq!(
        signing::decode_key(&KEY.replace('\n', "")),
        whole,
        "in a one-line field"
    );
    let bare: String = KEY.lines().filter(|line| !line.starts_with('-')).collect();
    assert_eq!(signing::decode_key(&bare), whole, "without its PEM lines");
    for bad in [
        "",
        "AAAA",
        "11qYAYKxCrfVS/7TyWQHOg7hcvPapiMlrwIaaPcHURo=",
        "-----BEGIN ENCRYPTED SIGSTORE PRIVATE KEY-----\nAAAA\n-----END ENCRYPTED SIGSTORE PRIVATE KEY-----",
    ] {
        assert!(signing::decode_key(bad).is_none(), "{bad}");
    }
}
