//! The Kotlin server's cryptography vectors (`tests/fixtures/crypto/vectors.json`), made with throwaway keys by
//! `CryptoVectorsTest`. Every ciphertext must open, every digest must match, and values Rust makes must open in Rust
//! too; the Kotlin test opens the Rust-made ones (`rust`) again.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Map, Value, json};
use wordperch_crypto::aad::{self, CursorHolder};
use wordperch_crypto::tokens::{self, to_hex};
use wordperch_crypto::vault::{self, DataKey};
use wordperch_crypto::{Aead, Error, Keyset, tink};

fn fixture_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/crypto/vectors.json")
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
    STANDARD.decode(text(value, name)).unwrap()
}

fn entries<'a>(value: &'a Value, name: &str) -> &'a Vec<Value> {
    value[name]
        .as_array()
        .unwrap_or_else(|| panic!("`{name}` is not a list"))
}

fn installation(vectors: &Value) -> Aead {
    Aead::from_keyset_bytes(&bytes(vectors, "keyset")).unwrap()
}

/// The associated data for one recorded use, built by this crate's [`aad`] functions.
fn built_aad(entry: &Value) -> Vec<u8> {
    let c = &entry["context"];
    match text(entry, "use") {
        "vault-key" => aad::vault_key(text(c, "principal")),
        "automation-secret" => aad::automation_secret(text(c, "principal"), text(c, "automation")),
        "library-member-link" => aad::library_member_link(text(c, "connection")),
        "oidc-refresh-token" => aad::oidc_refresh_token(text(c, "signIn")),
        "oidc-client-secret" => aad::OIDC_CLIENT_SECRET.to_vec(),
        "push-vapid-private-key" => aad::PUSH_VAPID_PRIVATE_KEY.to_vec(),
        "kavita-key" => aad::kavita_key(text(c, "connection"), text(c, "reader"), text(c, "upstream")),
        "catalog-cursor" => {
            let holder = match text(c, "holder") {
                "app" => CursorHolder::App,
                "display" => CursorHolder::Display,
                hex => {
                    let verifier: Vec<u8> = (0..hex.len())
                        .step_by(2)
                        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
                        .collect();
                    return aad::catalog_cursor(
                        text(c, "connection"),
                        text(c, "reader"),
                        CursorHolder::Session(&verifier),
                        text(c, "query"),
                    );
                }
            };
            aad::catalog_cursor(text(c, "connection"), text(c, "reader"), holder, text(c, "query"))
        }
        other => panic!("unknown use {other}"),
    }
}

fn check_aead(aead: &Aead, list: &[Value]) {
    assert_ne!(list.len(), 0, "no vectors");
    for entry in list {
        let recorded = text(entry, "aad").as_bytes();
        assert_eq!(built_aad(entry), recorded, "{}", text(entry, "use"));
        let plain = aead.decrypt(&bytes(entry, "ciphertext"), recorded).unwrap();
        assert_eq!(plain, bytes(entry, "plaintext"), "{}", text(entry, "use"));
        assert!(aead.decrypt(&bytes(entry, "ciphertext"), b"another use").is_err());
    }
}

fn check_vault(aead: &Aead, section: &Value) {
    let principal = text(section, "principal");
    let key = vault::unwrap_data_key(aead, principal, &bytes(section, "wrappedKey")).unwrap();
    assert_eq!(key.as_bytes().as_slice(), bytes(section, "dataKey"));
    assert!(vault::unwrap_data_key(aead, "someone-else", &bytes(section, "wrappedKey")).is_err());
    for secret in entries(section, "secrets") {
        let (handle, kind, provider) = (text(secret, "handle"), text(secret, "kind"), text(secret, "provider"));
        let sealed = bytes(secret, "ciphertext");
        assert_eq!(sealed[0], vault::VERSION);
        let opened = vault::open_secret(&key, principal, handle, kind, provider, &sealed).unwrap();
        assert_eq!(opened.as_str(), text(secret, "secret"));
        // Bound to its reader, handle and slot.
        assert!(vault::open_secret(&key, "someone-else", handle, kind, provider, &sealed).is_err());
        assert!(vault::open_secret(&key, principal, handle, kind, "another-provider", &sealed).is_err());
    }
}

fn check_rotation(keyset: &[u8], list: &[Value]) {
    let aead = Aead::from_keyset_bytes(keyset).unwrap();
    for entry in list {
        let result = aead.decrypt(&bytes(entry, "ciphertext"), text(entry, "aad").as_bytes());
        if entry["opens"].as_bool().unwrap() {
            assert_eq!(result.unwrap(), bytes(entry, "plaintext"), "{}", text(entry, "key"));
        } else {
            assert!(matches!(result, Err(Error::Decrypt)), "{}", text(entry, "key"));
        }
    }
}

#[test]
fn kotlin_keyset_parses_and_serializes_byte_for_byte() {
    let vectors = vectors();
    let original = bytes(&vectors, "keyset");
    let keyset = Keyset::parse(&original).unwrap();
    assert_eq!(keyset.to_bytes().as_slice(), original.as_slice());
    let aead = keyset.aead().unwrap();
    assert_eq!(aead.primary_key_id(), keyset.primary_key_id());
    assert_eq!(
        format!("{aead:?}"),
        format!(
            "Aead {{ primary_key_id: {0}, key_ids: [{0}], .. }}",
            aead.primary_key_id()
        )
    );
}

#[test]
fn kotlin_ciphertexts_open() {
    let vectors = vectors();
    check_aead(&installation(&vectors), entries(&vectors, "aead"));
}

#[test]
fn kotlin_vault_opens() {
    let vectors = vectors();
    check_vault(&installation(&vectors), &vectors["vault"]);
}

#[test]
fn rotated_keyset_opens_tink_raw_and_crunchy_but_not_disabled_keys() {
    let vectors = vectors();
    let rotation = &vectors["rotation"];
    let keyset = bytes(rotation, "keyset");
    check_rotation(&keyset, entries(rotation, "ciphertexts"));
    let primary = &entries(rotation, "ciphertexts")[0];
    assert_eq!(text(primary, "key"), "tink-primary");
    assert_eq!(
        u64::from(Aead::from_keyset_bytes(&keyset).unwrap().primary_key_id()),
        primary["keyId"].as_u64().unwrap()
    );
    // A ciphertext under the TINK primary starts with 0x01 and its key ID.
    let sealed = bytes(primary, "ciphertext");
    assert_eq!(sealed[0], 1);
    assert_eq!(
        u64::from(u32::from_be_bytes(sealed[1..5].try_into().unwrap())),
        primary["keyId"].as_u64().unwrap()
    );
    // The CRUNCHY key's starts with 0x00.
    assert_eq!(bytes(&entries(rotation, "ciphertexts")[2], "ciphertext")[0], 0);
}

#[test]
fn legacy_prefix_reads_as_crunchy() {
    let vectors = vectors();
    let legacy = &vectors["legacy"];
    let aead = Aead::from_keyset_bytes(&bytes(legacy, "keyset")).unwrap();
    assert_eq!(
        aead.decrypt(&bytes(legacy, "ciphertext"), text(legacy, "aad").as_bytes())
            .unwrap(),
        bytes(legacy, "plaintext")
    );
}

#[test]
fn kotlin_digests_and_signatures_match() {
    let vectors = vectors();
    for entry in entries(&vectors, "verifiers") {
        let token = text(entry, "token");
        assert_eq!(
            to_hex(&tokens::verifier(token)),
            text(entry, "sha256"),
            "{}",
            text(entry, "use")
        );
        assert!(tokens::verifier_matches(token, &tokens::verifier(token)));
        assert!(!tokens::verifier_matches(
            &format!("{token}x"),
            &tokens::verifier(token)
        ));
    }
    for entry in entries(&vectors, "turnTokenDigests") {
        assert_eq!(tokens::turn_token_digest(text(entry, "token")), text(entry, "digest"));
    }
    for entry in entries(&vectors, "webhookSignatures") {
        let signature = tokens::webhook_signature(
            text(entry, "secret").as_bytes(),
            text(entry, "timestamp"),
            text(entry, "body"),
        );
        assert_eq!(signature, text(entry, "signature"));
    }
    for entry in entries(&vectors, "pkceChallenges") {
        assert_eq!(
            tokens::pkce_challenge(text(entry, "verifier")),
            text(entry, "challenge")
        );
    }
    // RFC 7636 appendix B.
    assert_eq!(
        tokens::pkce_challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
        "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
    );
    for entry in entries(&vectors, "pluginKeyIds") {
        assert_eq!(tokens::plugin_key_id(&bytes(entry, "publicKey")), text(entry, "keyId"));
    }
    for entry in entries(&vectors, "automationFolders") {
        assert_eq!(
            tokens::automation_folder(text(entry, "principal")),
            text(entry, "folder")
        );
    }
}

#[test]
fn rust_vectors_open_in_rust() {
    let vectors = vectors();
    let rust = vectors
        .get("rust")
        .expect("vectors.json has no `rust` section: make it again (docs/contributing/rust.md)");
    let aead = installation(&vectors);
    check_aead(&aead, entries(rust, "aead"));
    check_vault(&aead, &rust["vault"]);
    check_rotation(
        &bytes(&vectors["rotation"], "keyset"),
        entries(&rust["rotation"], "ciphertexts"),
    );
}

#[test]
fn encryption_round_trips_and_refuses_tampering() {
    let vectors = vectors();
    let aead = installation(&vectors);
    for plain in [&b""[..], b"x", &[7; 1000]] {
        let sealed = aead.encrypt(plain, b"context").unwrap();
        assert_eq!(sealed.len(), 5 + 12 + plain.len() + 16);
        assert_eq!(sealed[0], 1);
        assert_eq!(
            u32::from_be_bytes(sealed[1..5].try_into().unwrap()),
            aead.primary_key_id()
        );
        assert_eq!(aead.decrypt(&sealed, b"context").unwrap(), plain);
        assert!(aead.decrypt(&sealed, b"contexts").is_err());
        for index in [0, 4, 5, 16, 17, sealed.len() - 1] {
            let mut damaged = sealed.clone();
            damaged[index] ^= 1;
            assert!(aead.decrypt(&damaged, b"context").is_err(), "byte {index}");
        }
        assert!(aead.decrypt(&sealed[..sealed.len() - 1], b"context").is_err());
    }
    assert!(aead.decrypt(&[], b"").is_err());
    assert!(aead.decrypt(&[1, 0, 0, 0, 0, 9], b"").is_err());
    // Two encryptions of the same text differ: the nonce is random.
    assert_ne!(aead.encrypt(b"same", b"").unwrap(), aead.encrypt(b"same", b"").unwrap());
}

#[test]
fn vault_round_trips() {
    let vectors = vectors();
    let aead = installation(&vectors);
    let key = DataKey::generate().unwrap();
    let wrapped = vault::wrap_data_key(&aead, "reader-z", &key).unwrap();
    assert_eq!(
        vault::unwrap_data_key(&aead, "reader-z", &wrapped).unwrap().as_bytes(),
        key.as_bytes()
    );
    let sealed = vault::seal_secret(&key, "reader-z", "h", "intelligence", "openai", "sk-synthetic").unwrap();
    assert_eq!(sealed.len(), 1 + 12 + 12 + 16);
    assert_eq!(
        vault::open_secret(&key, "reader-z", "h", "intelligence", "openai", &sealed)
            .unwrap()
            .as_str(),
        "sk-synthetic"
    );
    let mut other = sealed.clone();
    other[0] = 2;
    assert!(vault::open_secret(&key, "reader-z", "h", "intelligence", "openai", &other).is_err());
    assert!(vault::open(&key, &sealed[..13], b"").is_err());
    assert_eq!(format!("{key:?}"), "DataKey(redacted)");
    // A wrapped value that is not 32 bytes is not a data key.
    let short = aead.encrypt(&[0; 16], &aad::vault_key("reader-z")).unwrap();
    assert!(matches!(
        vault::unwrap_data_key(&aead, "reader-z", &short),
        Err(Error::Decrypt)
    ));
}

/// A scratch folder for one test, removed when dropped.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("wordperch-crypto-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn key_files_are_written_and_read_as_kotlin_requires() {
    let scratch = Scratch::new("key-file");
    let path = scratch.0.join("throwaway.tink");
    tink::initialize_key(&path).unwrap();
    assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
    // Never replaces an existing key.
    assert!(matches!(tink::initialize_key(&path), Err(Error::Io(_))));
    let keyset = Keyset::read(&path).unwrap();
    assert!(keyset.primary_key_id() != 0 && keyset.primary_key_id() < 1 << 31);
    let aead = tink::read_key(&path).unwrap();
    assert_eq!(
        aead.decrypt(&aead.encrypt(b"plain", b"aad").unwrap(), b"aad").unwrap(),
        b"plain"
    );
    // TINK prefix: 0x01 and the key ID.
    assert_eq!(
        aead.encrypt(b"", b"").unwrap()[..5],
        [&[1][..], &keyset.primary_key_id().to_be_bytes()].concat()[..]
    );

    fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
    assert!(matches!(Keyset::read(&path), Err(Error::KeyFile)));
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    let link = scratch.0.join("link.tink");
    std::os::unix::fs::symlink(&path, &link).unwrap();
    assert!(matches!(Keyset::read(&link), Err(Error::KeyFile)));
    let empty = scratch.0.join("empty.tink");
    fs::write(&empty, b"").unwrap();
    fs::set_permissions(&empty, fs::Permissions::from_mode(0o600)).unwrap();
    assert!(matches!(Keyset::read(&empty), Err(Error::KeyFile)));
    assert!(matches!(
        Keyset::read(&scratch.0.join("missing.tink")),
        Err(Error::KeyFile)
    ));
}

/// Encodes a protobuf varint.
fn varint(mut value: u64, out: &mut Vec<u8>) {
    while value >= 0x80 {
        out.push(u8::try_from(value & 0x7f).unwrap() | 0x80);
        value >>= 7;
    }
    out.push(u8::try_from(value).unwrap());
}

fn field(tag: u64, payload: &[u8], out: &mut Vec<u8>) {
    varint(tag << 3 | 2, out);
    varint(payload.len() as u64, out);
    out.extend_from_slice(payload);
}

fn number(tag: u64, value: u64, out: &mut Vec<u8>) {
    varint(tag << 3, out);
    varint(value, out);
}

/// A keyset written by hand: each key is (type URL, key bytes, status, key ID, prefix type).
fn keyset(primary: u32, keys: &[(&str, &[u8], u64, u32, u64)]) -> Vec<u8> {
    let mut out = Vec::new();
    number(1, u64::from(primary), &mut out);
    for &(type_url, key, status, id, prefix) in keys {
        let mut gcm = Vec::new();
        field(3, key, &mut gcm);
        let mut data = Vec::new();
        field(1, type_url.as_bytes(), &mut data);
        field(2, &gcm, &mut data);
        number(3, 1, &mut data);
        let mut entry = Vec::new();
        field(1, &data, &mut entry);
        number(2, status, &mut entry);
        number(3, u64::from(id), &mut entry);
        number(4, prefix, &mut entry);
        field(2, &entry, &mut out);
    }
    out
}

#[test]
fn hand_written_keysets_follow_tinks_rules() {
    let url = tink::AES_GCM_TYPE_URL;
    let key = [9; 32];
    // A RAW primary writes no prefix.
    let raw = Aead::from_keyset_bytes(&keyset(5, &[(url, &key, 1, 5, 3)])).unwrap();
    let sealed = raw.encrypt(b"plain", b"").unwrap();
    assert_eq!(sealed.len(), 12 + 5 + 16);
    assert_eq!(raw.decrypt(&sealed, b"").unwrap(), b"plain");
    // A LEGACY primary writes 0x00 and the key ID; an AES-192 key works.
    let legacy = Aead::from_keyset_bytes(&keyset(0x0102_0304, &[(url, &[3; 24], 1, 0x0102_0304, 2)])).unwrap();
    assert_eq!(legacy.encrypt(b"", b"").unwrap()[..5], [0, 1, 2, 3, 4]);
    // The same key under two IDs: the prefix picks the key, and a RAW copy opens the prefixless form.
    let both = Aead::from_keyset_bytes(&keyset(7, &[(url, &key, 1, 7, 1), (url, &key, 1, 5, 3)])).unwrap();
    assert_eq!(both.decrypt(&sealed, b"").unwrap(), b"plain");

    for (bytes, why) in [
        (keyset(8, &[(url, &key, 1, 7, 1)]), "no primary"),
        (keyset(7, &[(url, &key, 2, 7, 1)]), "disabled primary"),
        (
            keyset(7, &[(url, &key, 1, 7, 1), (url, &key, 1, 7, 3)]),
            "two primaries",
        ),
        (
            keyset(
                7,
                &[("type.googleapis.com/google.crypto.tink.AesSivKey", &key, 1, 7, 1)],
            ),
            "another key type",
        ),
        (keyset(7, &[(url, &[1; 20], 1, 7, 1)]), "a 20-byte key"),
        (keyset(7, &[(url, &key, 1, 7, 0)]), "unknown prefix"),
        (keyset(7, &[(url, &key, 0, 7, 1)]), "unknown status"),
        (keyset(7, &[]), "no keys"),
        (vec![0xff, 0xff], "not a keyset"),
    ] {
        assert!(matches!(Keyset::parse(&bytes), Err(Error::Keyset(_))), "{why}");
    }
    // A disabled key of another type is ignored, as Tink ignores it.
    let mixed = keyset(
        7,
        &[
            (url, &key, 1, 7, 1),
            ("type.googleapis.com/google.crypto.tink.AesSivKey", &key, 2, 8, 1),
        ],
    );
    assert!(Keyset::parse(&mixed).is_ok());
}

#[test]
fn random_tokens_have_kotlins_shapes() {
    let token = tokens::secret_token().unwrap();
    assert_eq!(token.len(), 43);
    assert!(
        token
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    );
    assert!(
        tokens::prefixed_secret(tokens::API_KEY_PREFIX)
            .unwrap()
            .starts_with("wpk_")
    );
    let code = tokens::pairing_code().unwrap();
    assert_eq!(code.len(), tokens::PAIRING_CODE_LENGTH);
    assert!(code.bytes().all(|b| tokens::PAIRING_ALPHABET.contains(&b)));
}

/// Writes the `rust` section of the fixture: values this crate makes under the fixture's throwaway keys, which
/// `CryptoVectorsTest` then opens in Kotlin. Run it after the Kotlin vectors change; see `docs/contributing/rust.md`.
#[test]
#[ignore = "writes tests/fixtures/crypto/vectors.json"]
fn write_rust_vectors() {
    let mut vectors = vectors();
    let aead = installation(&vectors);
    let mut rust = Map::new();
    rust.insert(
        "note".into(),
        Value::String("Made by the wordperch-crypto crate under the throwaway keysets above; CryptoVectorsTest opens each in Kotlin.".into()),
    );
    rust.insert("aead".into(), Value::Array(rust_ciphertexts(&aead)));
    rust.insert("vault".into(), rust_vault(&aead));
    rust.insert("rotation".into(), rust_rotation(&vectors));
    vectors
        .as_object_mut()
        .unwrap()
        .insert("rust".into(), Value::Object(rust));
    fs::write(fixture_path(), serde_json::to_string_pretty(&vectors).unwrap() + "\n").unwrap();
}

/// A ciphertext under the installation key for each use.
fn rust_ciphertexts(aead: &Aead) -> Vec<Value> {
    let connection = "5d0c7a31-2b4e-4f6a-8c9d-0e1f2a3b4c5d";
    let session = tokens::verifier(&tokens::secret_token().unwrap());
    let uses: Vec<(&str, Value, Vec<u8>)> = vec![
        (
            "vault-key",
            json!({"principal": "reader-r"}),
            DataKey::generate().unwrap().as_bytes().to_vec(),
        ),
        (
            "automation-secret",
            json!({"principal": "reader-r", "automation": "0b9c4f7e-8a21-4d3c-b5e6-7f8091a2b3c4"}),
            tokens::prefixed_secret(tokens::WEBHOOK_SECRET_PREFIX)
                .unwrap()
                .into_bytes(),
        ),
        (
            "library-member-link",
            json!({"connection": "member-r7"}),
            b"{\"key\":\"rust\"}".to_vec(),
        ),
        (
            "oidc-refresh-token",
            json!({"signIn": "sign-in-r"}),
            b"rust-refresh-token".to_vec(),
        ),
        (
            "oidc-client-secret",
            json!({}),
            "rust client secret \u{2713}".as_bytes().to_vec(),
        ),
        (
            "push-vapid-private-key",
            json!({}),
            DataKey::generate().unwrap().as_bytes().to_vec(),
        ),
        (
            "kavita-key",
            json!({"connection": connection, "reader": "reader-r", "upstream": "31"}),
            b"rust-kavita-key".to_vec(),
        ),
        (
            "catalog-cursor",
            json!({"connection": connection, "reader": "reader-r", "holder": to_hex(&session), "query": "q=lantern"}),
            b"3:1700000900".to_vec(),
        ),
        (
            "catalog-cursor",
            json!({"connection": connection, "reader": "reader-r", "holder": "display", "query": ""}),
            b"2:1".to_vec(),
        ),
    ];
    uses.into_iter()
        .map(|(name, context, plain)| {
            let mut entry = json!({"use": name, "context": context});
            let associated = built_aad(&entry);
            let object = entry.as_object_mut().unwrap();
            object.insert(
                "aad".into(),
                Value::String(String::from_utf8(associated.clone()).unwrap()),
            );
            object.insert("plaintext".into(), Value::String(STANDARD.encode(&plain)));
            object.insert(
                "ciphertext".into(),
                Value::String(STANDARD.encode(aead.encrypt(&plain, &associated).unwrap())),
            );
            entry
        })
        .collect()
}

/// A data key wrapped for a reader and two secrets sealed under it.
fn rust_vault(aead: &Aead) -> Value {
    let principal = "reader-r";
    let key = DataKey::generate().unwrap();
    let secrets: Vec<Value> = [
        ("4f1e2d3c-5b6a-4798-8a9b-0c1d2e3f4a5b", "intelligence", "openai", "sk-synthetic-rust-0123456789"),
        ("9a8b7c6d-5e4f-4a3b-9c2d-1e0f9a8b7c6d", "library", "kavita", "rust-kavita-auth-key"),
    ]
    .into_iter()
    .map(|(handle, kind, provider, secret)| {
        let sealed = vault::seal_secret(&key, principal, handle, kind, provider, secret).unwrap();
        json!({"handle": handle, "kind": kind, "provider": provider, "secret": secret, "ciphertext": STANDARD.encode(sealed)})
    })
    .collect();
    json!({
        "principal": principal,
        "wrappedKey": STANDARD.encode(vault::wrap_data_key(aead, principal, &key).unwrap()),
        "dataKey": STANDARD.encode(key.as_bytes()),
        "secrets": secrets,
    })
}

/// A ciphertext under the rotated keyset's primary key.
fn rust_rotation(vectors: &Value) -> Value {
    let rotated = Aead::from_keyset_bytes(&bytes(&vectors["rotation"], "keyset")).unwrap();
    let plain = b"made by rust under the rotated keyset";
    json!({"ciphertexts": [{
        "key": "rust-primary",
        "keyId": rotated.primary_key_id(),
        "aad": "rotation/rust",
        "plaintext": STANDARD.encode(plain),
        "ciphertext": STANDARD.encode(rotated.encrypt(plain, b"rotation/rust").unwrap()),
        "opens": true,
    }]})
}

#[test]
fn study_seals_match_kotlins() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/crypto/agents.json");
    let vectors: Value = serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
    let hex = text(&vectors, "sealKey");
    let key: Vec<u8> = (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
        .collect();
    let seals = entries(&vectors, "seals");
    assert_ne!(seals.len(), 0, "the vectors seal something");
    for case in seals {
        let fields: Vec<String> = serde_json::from_value(case["fields"].clone()).unwrap();
        let signed = serde_json::to_string(&fields).unwrap();
        assert_eq!(signed, text(case, "signed"));
        assert_eq!(tokens::study_seal(&key, &signed), text(case, "seal"));
    }
    assert!(tokens::same(b"token", b"token") && !tokens::same(b"token", b"toke"));
}
