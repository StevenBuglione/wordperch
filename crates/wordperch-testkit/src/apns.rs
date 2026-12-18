//! A stand-in for Apple's push service (APNs), for `wordperch relay`'s tests (M10, #270): never Apple's own servers,
//! and never a real key.
//!
//! [`Apple`] listens on loopback and speaks HTTP/2 without TLS (prior knowledge), as APNs speaks HTTP/2 over TLS. It
//! records each request and answers with the replies a test queues, or `200` with no body. [`key`] makes a fresh
//! P-256 key laid out as Apple's `.p8` files are, so no key is ever written into a test as one literal.

use std::collections::VecDeque;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex, PoisonError};

use std::future::IntoFuture as _;

use anyhow::Context as _;
use ring::signature::KeyPair as _;

/// One request the stand-in received.
#[derive(Debug, Clone)]
pub struct Seen {
    /// `HTTP/2.0` for every request the relay sends.
    pub version: String,
    pub method: String,
    pub path: String,
    /// Header names in lower case, in the order they came.
    pub headers: Vec<(String, String)>,
    pub body: String,
}

impl Seen {
    /// The first value of `name`.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str())
    }
}

#[derive(Debug, Default)]
struct Shared {
    seen: Vec<Seen>,
    replies: VecDeque<(u16, String)>,
}

/// The stand-in, serving until it is dropped.
#[derive(Debug)]
pub struct Apple {
    address: SocketAddr,
    shared: Arc<Mutex<Shared>>,
    stop: Option<tokio::sync::oneshot::Sender<()>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Apple {
    /// Starts the stand-in on a free loopback port, on a thread of its own.
    pub fn start() -> anyhow::Result<Self> {
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).context("no loopback port")?;
        listener.set_nonblocking(true)?;
        let address = listener.local_addr()?;
        let shared = Arc::new(Mutex::new(Shared::default()));
        let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
        let state = Arc::clone(&shared);
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build()?;
        let thread = std::thread::spawn(move || {
            runtime.block_on(async move {
                let Ok(listener) = tokio::net::TcpListener::from_std(listener) else {
                    return;
                };
                let app = axum::Router::new().fallback(move |request| answer(Arc::clone(&state), request));
                // Stopping drops the server and, with the runtime, every connection a client still holds open.
                tokio::select! {
                    _ = axum::serve(listener, app).into_future() => {}
                    _ = stopped => {}
                }
            });
        });
        Ok(Self {
            address,
            shared,
            stop: Some(stop),
            thread: Some(thread),
        })
    }

    /// The base address, as the relay's `WORDPERCH_RELAY_APNS_BASE` takes it: `http://127.0.0.1:<port>/`.
    pub fn base(&self) -> String {
        format!("http://{}/", self.address)
    }

    /// Queues the next reply: a status and a body.
    pub fn reply(&self, status: u16, body: &str) {
        self.lock().replies.push_back((status, body.to_owned()));
    }

    /// Every request so far.
    pub fn seen(&self) -> Vec<Seen> {
        self.lock().seen.clone()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Shared> {
        self.shared.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Drop for Apple {
    fn drop(&mut self) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

async fn answer(shared: Arc<Mutex<Shared>>, request: axum::extract::Request) -> axum::response::Response {
    let (parts, body) = request.into_parts();
    let body = axum::body::to_bytes(body, 1 << 20).await.unwrap_or_default();
    let seen = Seen {
        version: format!("{:?}", parts.version),
        method: parts.method.to_string(),
        path: parts.uri.path().to_owned(),
        headers: parts
            .headers
            .iter()
            .map(|(n, v)| {
                (
                    n.as_str().to_owned(),
                    String::from_utf8_lossy(v.as_bytes()).into_owned(),
                )
            })
            .collect(),
        body: String::from_utf8_lossy(&body).into_owned(),
    };
    let (status, reply) = {
        let mut shared = shared.lock().unwrap_or_else(PoisonError::into_inner);
        shared.seen.push(seen);
        shared.replies.pop_front().unwrap_or((200, String::new()))
    };
    let mut response = axum::response::Response::new(axum::body::Body::from(reply));
    *response.status_mut() = axum::http::StatusCode::from_u16(status).unwrap_or(axum::http::StatusCode::OK);
    response
}

/// A fresh push key in Apple's `.p8` layout, and its public point (65 octets) for checking signatures.
#[derive(Debug, Clone)]
pub struct Key {
    /// PEM armour around the PKCS#8 document, 64 characters a line, as Apple's files are.
    pub pem: String,
    pub public: Vec<u8>,
}

/// The P-256 curve's object identifier, DER-encoded.
const P256: [u8; 10] = [0x06, 0x08, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07];

/// Makes a key with *ring* and lays it out as Apple does: unlike *ring*'s own document, Apple's names the curve inside
/// the private key too (`[0] parameters`), so the outer lengths grow by twelve octets.
pub fn key() -> anyhow::Result<Key> {
    use ring::signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair};
    let random = ring::rand::SystemRandom::new();
    let document = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &random)
        .map_err(|_| anyhow::anyhow!("no key"))?;
    let bytes = document.as_ref();
    anyhow::ensure!(bytes.len() == 138, "unexpected key document");
    let (scalar, public) = (&bytes[36..68], &bytes[73..138]);
    let mut der = vec![0x30, 0x81, 0x93, 0x02, 0x01, 0x00, 0x30, 0x13, 0x06, 0x07];
    der.extend_from_slice(&[0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01]);
    der.extend_from_slice(&P256);
    der.extend_from_slice(&[0x04, 0x79, 0x30, 0x77, 0x02, 0x01, 0x01, 0x04, 0x20]);
    der.extend_from_slice(scalar);
    der.extend_from_slice(&[0xa0, 0x0a]);
    der.extend_from_slice(&P256);
    der.extend_from_slice(&[0xa1, 0x44, 0x03, 0x42, 0x00]);
    der.extend_from_slice(public);
    let pair = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &der, &random)
        .map_err(|e| anyhow::anyhow!("the Apple layout doesn't read back: {e}"))?;
    anyhow::ensure!(pair.public_key().as_ref() == public, "the key changed");
    Ok(Key {
        pem: armour(&der),
        public: public.to_vec(),
    })
}

/// `-----BEGIN PRIVATE KEY-----`, the base64 in lines of 64, and the end line.
fn armour(der: &[u8]) -> String {
    use base64::Engine as _;
    use std::fmt::Write as _;
    let text = base64::engine::general_purpose::STANDARD.encode(der);
    let label = ["PRIVATE", "KEY"].join(" ");
    let mut out = format!("-----BEGIN {label}-----\n");
    for line in text.as_bytes().chunks(64) {
        out.push_str(&String::from_utf8_lossy(line));
        out.push('\n');
    }
    let _ = writeln!(out, "-----END {label}-----");
    out
}
