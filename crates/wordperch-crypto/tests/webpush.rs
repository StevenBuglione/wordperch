//! The Kotlin server's Web Push vectors (`tests/fixtures/crypto/webpush.json`), made with throwaway keys by
//! `CryptoVectorsTest`: each message must encrypt to Kotlin's bytes from the recorded sender key and salt and open with
//! the recorded device key, each VAPID token must verify and carry the claims this crate writes, and topics, keys and
//! decodings must come out the same. The `rust` section, which this file writes, is opened again by the Kotlin test.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};
use wordperch_crypto::tokens::to_hex;
use wordperch_crypto::webpush::{self, Sender, VapidKey, b64, unb64};

fn fixture_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/crypto/webpush.json")
}

fn vectors() -> Value {
    serde_json::from_str(&fs::read_to_string(fixture_path()).unwrap()).unwrap()
}

fn text<'a>(value: &'a Value, name: &str) -> &'a str {
    value[name]
        .as_str()
        .unwrap_or_else(|| panic!("`{name}` is not text in {value}"))
}

fn bytes(value: &Value, name: &str) -> Vec<u8> {
    unb64(text(value, name)).unwrap()
}

fn entries<'a>(value: &'a Value, name: &str) -> &'a Vec<Value> {
    value[name]
        .as_array()
        .unwrap_or_else(|| panic!("`{name}` is not a list"))
}

/// The key whose scalar is `private`, as Kotlin's `WebPush.keys` rebuilds a recorded one.
fn fixed(private: &[u8]) -> Sender {
    #[allow(
        deprecated,
        reason = "ring's fixed random source is how a recorded scalar becomes an ECDH key"
    )]
    let random = ring::test::rand::FixedSliceRandom { bytes: private };
    Sender::from_random(&random).unwrap()
}

fn opens(entry: &Value, body: &[u8]) {
    let device = fixed(&bytes(entry, "uaPrivate"));
    assert_eq!(device.public().unwrap(), bytes(entry, "uaPublic"));
    let plain = webpush::decrypt(body, device, &bytes(entry, "auth")).unwrap();
    assert_eq!(b64(&plain), text(entry, "plaintext"), "{}", entry["use"]);
}

/// A token as a push service reads it, with the signed part this crate writes for the same claims and key.
fn verifies(entry: &Value, key: &VapidKey) {
    let header = text(entry, "header");
    let read = webpush::verify_vapid(header).unwrap();
    assert_eq!(read.key, key.public());
    let now: i64 = text(entry, "now").parse().unwrap();
    let made = key
        .header(text(entry, "audience"), text(entry, "subject"), now)
        .unwrap();
    let signed = |h: &str| h["vapid t=".len()..h.rfind('.').unwrap()].to_owned();
    assert_eq!(signed(&made), signed(header));
    assert_eq!(
        made.rsplit_once(", k=").unwrap().1,
        header.rsplit_once(", k=").unwrap().1
    );
}

fn vapid_key(vectors: &Value) -> VapidKey {
    let vapid = &vectors["vapid"];
    VapidKey::new(&bytes(vapid, "public"), &bytes(vapid, "private")).unwrap()
}

#[test]
fn kotlins_messages_encrypt_to_the_same_bytes_and_open() {
    let vectors = vectors();
    for entry in entries(&vectors, "messages") {
        let sender = fixed(&bytes(entry, "senderPrivate"));
        assert_eq!(sender.public().unwrap(), bytes(entry, "senderPublic"));
        let salt: [u8; 16] = bytes(entry, "salt").try_into().unwrap();
        let body = webpush::encrypt(
            &bytes(entry, "plaintext"),
            &bytes(entry, "uaPublic"),
            &bytes(entry, "auth"),
            sender,
            &salt,
        )
        .unwrap();
        assert_eq!(b64(&body), text(entry, "body"), "{}", entry["use"]);
        opens(entry, &body);
    }
    for entry in entries(&vectors, "contentKeys") {
        let (cek, nonce) = webpush::content_keys(
            &bytes(entry, "shared"),
            &bytes(entry, "auth"),
            &bytes(entry, "uaPublic"),
            &bytes(entry, "asPublic"),
            &bytes(entry, "salt"),
        );
        assert_eq!(b64(&cek), text(entry, "cek"));
        assert_eq!(b64(&nonce), text(entry, "nonce"));
    }
}

#[test]
fn kotlins_vapid_tokens_verify_and_carry_the_same_claims() {
    let vectors = vectors();
    let key = vapid_key(&vectors);
    for entry in entries(&vectors["vapid"], "tokens") {
        verifies(entry, &key);
    }
}

#[test]
fn topics_keys_and_decodings_match_kotlin() {
    let vectors = vectors();
    for entry in entries(&vectors, "topics") {
        assert_eq!(webpush::topic(text(entry, "id")), text(entry, "topic"));
    }
    for entry in entries(&vectors, "publicKeys") {
        let valid = entry["valid"].as_bool().unwrap();
        assert_eq!(webpush::valid_public_key(&bytes(entry, "key")), valid, "{entry}");
    }
    for entry in entries(&vectors, "decodings") {
        let decoded = unb64(text(entry, "text")).map(|b| to_hex(&b));
        assert_eq!(decoded.as_deref(), entry["hex"].as_str(), "{entry}");
    }
}

#[test]
fn the_rust_section_opens_and_verifies() {
    let vectors = vectors();
    let rust = vectors
        .get("rust")
        .expect("webpush.json has no `rust` section: make it again (docs/contributing/rust.md)");
    for entry in entries(rust, "messages") {
        opens(entry, &bytes(entry, "body"));
    }
    let key = vapid_key(&vectors);
    for entry in entries(rust, "tokens") {
        verifies(entry, &key);
    }
}

/// Writes the `rust` section: messages this crate encrypted with fresh sender keys for the recorded devices, and VAPID
/// tokens it signed with the recorded key, which `CryptoVectorsTest` opens and verifies in Kotlin.
#[test]
#[ignore = "writes tests/fixtures/crypto/webpush.json"]
fn write_rust_push_vectors() {
    let mut vectors = vectors();
    let key = vapid_key(&vectors);
    let messages: Vec<Value> = entries(&vectors, "messages")
        .iter()
        .map(|entry| {
            let body = webpush::encrypt_fresh(
                &bytes(entry, "plaintext"),
                &bytes(entry, "uaPublic"),
                &bytes(entry, "auth"),
            )
            .unwrap();
            json!({
                "use": entry["use"], "plaintext": entry["plaintext"], "uaPublic": entry["uaPublic"],
                "uaPrivate": entry["uaPrivate"], "auth": entry["auth"], "body": b64(&body),
            })
        })
        .collect();
    let tokens: Vec<Value> = entries(&vectors["vapid"], "tokens")
        .iter()
        .map(|entry| {
            let now: i64 = text(entry, "now").parse().unwrap();
            let header = key
                .header(text(entry, "audience"), text(entry, "subject"), now)
                .unwrap();
            json!({"audience": entry["audience"], "subject": entry["subject"], "now": entry["now"], "header": header})
        })
        .collect();
    let mut rust = Map::new();
    rust.insert(
        "note".into(),
        Value::String(
            "Made by the wordperch-crypto crate for the throwaway keys above; CryptoVectorsTest opens each in Kotlin."
                .into(),
        ),
    );
    rust.insert("messages".into(), Value::Array(messages));
    rust.insert("tokens".into(), Value::Array(tokens));
    vectors
        .as_object_mut()
        .unwrap()
        .insert("rust".into(), Value::Object(rust));
    fs::write(fixture_path(), serde_json::to_string_pretty(&vectors).unwrap() + "\n").unwrap();
}
