//! A stand-in plugin registry on loopback HTTP (#269), for the plugin host's registry tests and the server's routes.
//!
//! It serves an index in the `wordperch-registry-1` format at `/index.json` and each package at `/packages/<n>`, as
//! the Kotlin `PluginRegistryTest`'s stand-in does. Its ed25519 key is made fresh for each stand-in and never written
//! anywhere; [`Registry::public_key`] is what an owner would paste. Each [`Entry`] can be made to fail one way: signed
//! by another key, a flipped signature, no signature, tampered bytes, a redirect, or a missing package. The index itself
//! can be replaced with any bytes for the index refusals. Only code under test reaches it: it listens on 127.0.0.1, and
//! the plugin host must be told to allow loopback HTTP, which only a test can do.
//!
//! ```no_run
//! # use wordperch_testkit::registry::{Entry, Registry};
//! let registry = Registry::start(vec![Entry::new("fixture.greeter", "1.0.0", b"\0asm...".to_vec())]).unwrap();
//! // add registry.index_url() with key registry.public_key(), list it, install from it, then:
//! let asked: Vec<String> = registry.requests();
//! ```

use ring::rand::SystemRandom;
use ring::signature::{Ed25519KeyPair, KeyPair};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::{Arc, Mutex, MutexGuard};

/// The signed message's prefix, `PluginSignatures.DOMAIN` in Kotlin.
pub const DOMAIN: &str = "wordperch-plugin-package-v1:";

/// How an entry's signature is made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Signing {
    /// By the registry's own key: what an owner who added this registry trusts.
    Registry,
    /// By a key the owner never added, named as that key.
    Foreign,
    /// By the registry's key, with one bit of the signature flipped.
    Flipped,
    /// No signature at all.
    Unsigned,
}

/// How an entry's package is served.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Serving {
    /// The bytes the index describes.
    Exact,
    /// The same length with one byte changed, so the digest no longer matches.
    Tampered,
    /// A redirect to the exact bytes, which the host must not follow.
    Redirect,
    /// 404.
    Missing,
}

/// One plugin package the registry lists.
#[derive(Debug, Clone)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub publisher: String,
    /// `pluginApi.min` and `pluginApi.max`.
    pub api: (String, Option<String>),
    pub permissions: Vec<String>,
    pub bytes: Vec<u8>,
    /// The size the index claims; the package's length when `None`.
    pub size: Option<u64>,
    pub signing: Signing,
    pub serving: Serving,
}

impl Entry {
    /// A well-formed entry for plugin API 2.0 and later, signed by the registry and served as listed.
    pub fn new(id: &str, version: &str, bytes: Vec<u8>) -> Self {
        Self {
            id: id.into(),
            name: id.into(),
            version: version.into(),
            description: String::new(),
            publisher: "Fixture Co".into(),
            api: ("2.0".into(), None),
            permissions: Vec::new(),
            bytes,
            size: None,
            signing: Signing::Registry,
            serving: Serving::Exact,
        }
    }

    /// The SHA-256 of the package bytes, lowercase hex, as the index lists it.
    pub fn sha256(&self) -> String {
        hex(&Sha256::digest(&self.bytes))
    }
}

/// The running stand-in. It stops when dropped.
#[derive(Debug)]
pub struct Registry {
    address: SocketAddr,
    key: Arc<Ed25519KeyPair>,
    state: Arc<Mutex<State>>,
}

#[derive(Debug, Default)]
struct State {
    entries: Vec<Entry>,
    /// Raw bytes served at /index.json in place of the generated index.
    index: Option<Vec<u8>>,
    requests: Vec<String>,
    stopped: bool,
}

impl Registry {
    /// Starts a stand-in on a free loopback port with a fresh key, listing `entries`.
    pub fn start(entries: Vec<Entry>) -> std::io::Result<Self> {
        let rng = SystemRandom::new();
        let pkcs8 = Ed25519KeyPair::generate_pkcs8(&rng).map_err(|_| std::io::Error::other("no ed25519 key"))?;
        let key = Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).map_err(|_| std::io::Error::other("no ed25519 key"))?;
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let address = listener.local_addr()?;
        let registry = Self {
            address,
            key: Arc::new(key),
            state: Arc::new(Mutex::new(State {
                entries,
                ..State::default()
            })),
        };
        let (key, state) = (registry.key.clone(), registry.state.clone());
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                if lock(&state).stopped {
                    break;
                }
                let Ok(stream) = stream else { continue };
                let (key, state) = (key.clone(), state.clone());
                std::thread::spawn(move || serve(stream, address, &key, &state));
            }
        });
        Ok(registry)
    }

    /// `http://127.0.0.1:<port>`, without a trailing slash.
    pub fn origin(&self) -> String {
        format!("http://{}", self.address)
    }

    /// The index's address, which the owner adds.
    pub fn index_url(&self) -> String {
        format!("{}/index.json", self.origin())
    }

    /// The registry's public key as the owner pastes it: 32 raw bytes in base64.
    pub fn public_key(&self) -> String {
        base64(self.key.public_key().as_ref())
    }

    /// The key's id: the first 16 hex characters of the SHA-256 of its raw bytes.
    pub fn key_id(&self) -> String {
        key_id(self.key.public_key().as_ref())
    }

    /// Replaces the listed entries.
    pub fn set_entries(&self, entries: Vec<Entry>) {
        lock(&self.state).entries = entries;
    }

    /// Serves these bytes at /index.json instead of the generated index, or the generated one again with `None`.
    pub fn set_index(&self, raw: Option<Vec<u8>>) {
        lock(&self.state).index = raw;
    }

    /// The index the registry serves now, as JSON.
    pub fn index(&self) -> Value {
        index(self.address, &self.key, &lock(&self.state).entries)
    }

    /// Every request so far, as `METHOD /path`, in order.
    pub fn requests(&self) -> Vec<String> {
        lock(&self.state).requests.clone()
    }

    /// The registry's signature of a package with this digest, base64, as its index lists it.
    #[must_use]
    pub fn signature(&self, sha256: &str) -> String {
        base64(
            self.key
                .sign(format!("{DOMAIN}{}", sha256.to_lowercase()).as_bytes())
                .as_ref(),
        )
    }
}

impl Drop for Registry {
    fn drop(&mut self) {
        lock(&self.state).stopped = true;
        // Wake the accept loop so it sees the flag.
        let _ = TcpStream::connect(self.address);
    }
}

fn lock(state: &Mutex<State>) -> MutexGuard<'_, State> {
    state.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The index for `entries`, each package at `/packages/<position>`.
fn index(address: SocketAddr, key: &Ed25519KeyPair, entries: &[Entry]) -> Value {
    let plugins: Vec<Value> = entries
        .iter()
        .enumerate()
        .map(|(n, entry)| {
            let sha256 = entry.sha256();
            let message = format!("{DOMAIN}{sha256}");
            let signature = match entry.signing {
                Signing::Registry => Some((key_id(key.public_key().as_ref()), key.sign(message.as_bytes()).as_ref().to_vec())),
                Signing::Flipped => {
                    let mut bytes = key.sign(message.as_bytes()).as_ref().to_vec();
                    bytes[10] ^= 1;
                    Some((key_id(key.public_key().as_ref()), bytes))
                }
                Signing::Foreign => foreign(&message),
                Signing::Unsigned => None,
            };
            let mut plugin = json!({
                "id": entry.id, "name": entry.name, "version": entry.version, "description": entry.description,
                "publisher": entry.publisher,
                "pluginApi": match &entry.api.1 { Some(max) => json!({"min": entry.api.0, "max": max}), None => json!({"min": entry.api.0}) },
                "permissions": entry.permissions,
                "package": {"url": format!("http://{address}/packages/{n}"), "sha256": sha256,
                    "size": entry.size.unwrap_or(entry.bytes.len() as u64)},
            });
            if let Some((key, bytes)) = signature {
                plugin["signature"] = json!({"key": key, "ed25519": base64(&bytes)});
            }
            plugin
        })
        .collect();
    json!({"format": "wordperch-registry-1", "name": "Stand-in Registry", "plugins": plugins})
}

/// A signature by a throwaway key the owner never added, named as that key.
fn foreign(message: &str) -> Option<(String, Vec<u8>)> {
    let pkcs8 = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).ok()?;
    let other = Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).ok()?;
    Some((
        key_id(other.public_key().as_ref()),
        other.sign(message.as_bytes()).as_ref().to_vec(),
    ))
}

fn serve(stream: TcpStream, address: SocketAddr, key: &Ed25519KeyPair, state: &Mutex<State>) {
    let mut reader = BufReader::new(match stream.try_clone() {
        Ok(stream) => stream,
        Err(_) => return,
    });
    let mut line = String::new();
    if reader.read_line(&mut line).is_err() {
        return;
    }
    // Read and drop the headers; the stand-in answers GETs, which carry no body.
    let mut header = String::new();
    while reader.read_line(&mut header).is_ok_and(|n| n > 2) {
        header.clear();
    }
    let mut parts = line.split_whitespace();
    let (method, target) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    let path = target.split('?').next().unwrap_or("");
    let answer = {
        let mut state = lock(state);
        state.requests.push(format!("{method} {path}"));
        answer(method, path, address, key, &state)
    };
    respond(stream, answer);
}

type Answer = (u16, Vec<u8>, Vec<(&'static str, String)>);

fn answer(method: &str, path: &str, address: SocketAddr, key: &Ed25519KeyPair, state: &State) -> Answer {
    let not_found = (404, b"{}".to_vec(), vec![("Content-Type", "application/json".into())]);
    if method != "GET" {
        return (405, Vec::new(), Vec::new());
    }
    if path == "/index.json" {
        let body = state
            .index
            .clone()
            .unwrap_or_else(|| index(address, key, &state.entries).to_string().into_bytes());
        return (200, body, vec![("Content-Type", "application/json".into())]);
    }
    let exact = path.strip_prefix("/exact/");
    let Some(entry) = path
        .strip_prefix("/packages/")
        .or(exact)
        .and_then(|n| n.parse::<usize>().ok())
        .and_then(|n| state.entries.get(n).map(|entry| (n, entry)))
    else {
        return not_found;
    };
    let (n, entry) = entry;
    let package = vec![("Content-Type", "application/wasm".into())];
    match (exact.is_some(), entry.serving) {
        (true, _) | (false, Serving::Exact) => (200, entry.bytes.clone(), package),
        (false, Serving::Tampered) => {
            let mut bytes = entry.bytes.clone();
            if let Some(last) = bytes.last_mut() {
                *last ^= 0xff;
            }
            (200, bytes, package)
        }
        (false, Serving::Redirect) => (
            302,
            Vec::new(),
            vec![("Location", format!("http://{address}/exact/{n}"))],
        ),
        (false, Serving::Missing) => not_found,
    }
}

fn respond(mut stream: TcpStream, (status, body, headers): Answer) {
    let reason = match status {
        200 => "OK",
        302 => "Found",
        404 => "Not Found",
        _ => "Method Not Allowed",
    };
    let mut head = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Length: {}\r\nConnection: close\r\n",
        body.len()
    );
    for (name, value) in headers {
        head.push_str(name);
        head.push_str(": ");
        head.push_str(&value);
        head.push_str("\r\n");
    }
    head.push_str("\r\n");
    let _ = stream.write_all(head.as_bytes()).and_then(|()| stream.write_all(&body));
    let _ = stream.flush();
    // Let the client read everything before the socket closes.
    let _ = stream.shutdown(std::net::Shutdown::Write);
    let _ = stream.read(&mut [0; 1]);
}

/// The id of a raw ed25519 public key: the first 16 hex characters of its SHA-256.
pub fn key_id(raw: &[u8]) -> String {
    hex(&Sha256::digest(raw))[..16].to_owned()
}

fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    bytes
        .iter()
        .flat_map(|b| [DIGITS[usize::from(b >> 4)], DIGITS[usize::from(b & 15)]])
        .map(char::from)
        .collect()
}

/// Standard base64 with padding.
pub(crate) fn base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, b)| n | u32::from(*b) << (16 - 8 * i));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(char::from(TABLE[(n >> (18 - 6 * i) & 63) as usize]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn get(registry: &Registry, path: &str) -> (u16, Vec<u8>) {
        let mut stream = TcpStream::connect(registry.address).expect("connect");
        stream
            .write_all(format!("GET {path} HTTP/1.1\r\nHost: x\r\n\r\n").as_bytes())
            .expect("write");
        let mut raw = Vec::new();
        stream.read_to_end(&mut raw).expect("read");
        let split = raw.windows(4).position(|w| w == b"\r\n\r\n").expect("a head");
        let status = String::from_utf8_lossy(&raw[9..12]).parse().expect("a status");
        (status, raw[split + 4..].to_vec())
    }

    #[test]
    fn it_lists_and_serves_signed_packages_and_each_fault() {
        let mut tampered = Entry::new("fixture.tampered", "1.0.0", b"tampered".to_vec());
        tampered.serving = Serving::Tampered;
        let mut unsigned = Entry::new("fixture.unsigned", "1.0.0", b"unsigned".to_vec());
        unsigned.signing = Signing::Unsigned;
        let mut moved = Entry::new("fixture.moved", "1.0.0", b"moved".to_vec());
        moved.serving = Serving::Redirect;
        let registry = Registry::start(vec![
            Entry::new("fixture.good", "1.0.0", b"good".to_vec()),
            tampered,
            unsigned,
            moved,
        ])
        .expect("start");
        let index: Value = serde_json::from_slice(&get(&registry, "/index.json").1).expect("an index");
        assert_eq!(index["format"], "wordperch-registry-1");
        let good = &index["plugins"][0];
        assert_eq!(good["signature"]["key"], registry.key_id());
        assert_eq!(
            good["signature"]["ed25519"],
            registry.signature(&Entry::new("x", "1", b"good".to_vec()).sha256())
        );
        assert_eq!(good["package"]["size"], 4);
        assert!(index["plugins"][2].get("signature").is_none());
        assert_eq!(get(&registry, "/packages/0"), (200, b"good".to_vec()));
        assert_ne!(get(&registry, "/packages/1").1, b"tampered");
        assert_eq!(get(&registry, "/packages/3").0, 302);
        assert_eq!(get(&registry, "/packages/9").0, 404);
        registry.set_index(Some(b"not json".to_vec()));
        assert_eq!(get(&registry, "/index.json").1, b"not json");
        assert_eq!(registry.requests().len(), 6);
        assert_eq!(registry.public_key().len(), 44);
    }

    #[test]
    fn base64_and_key_ids_match_the_known_answers() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
        // RFC 8032's first test key, whose id Kotlin wrote in tests/fixtures/crypto/plugin-signatures.json.
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/crypto/plugin-signatures.json"
        );
        let vectors: Value = serde_json::from_str(&std::fs::read_to_string(path).expect("the vectors")).expect("JSON");
        let seed = vectors["privateSeed"].as_str().expect("a seed");
        let raw: Vec<u8> = (0..32)
            .map(|i| u8::from_str_radix(&seed[2 * i..2 * i + 2], 16))
            .collect::<Result<_, _>>()
            .expect("hex");
        let key = Ed25519KeyPair::from_seed_unchecked(&raw).expect("a key");
        assert_eq!(base64(key.public_key().as_ref()), vectors["publicKey"]);
        assert_eq!(key_id(key.public_key().as_ref()), vectors["keyId"]);
        let message = vectors["message"].as_str().expect("a message");
        assert_eq!(
            base64(key.sign(message.as_bytes()).as_ref()),
            vectors["cases"][0]["signature"],
            "ed25519 is deterministic"
        );
    }
}
