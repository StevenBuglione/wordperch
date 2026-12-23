use std::collections::{BTreeMap, HashMap};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::{Arc, Mutex, MutexGuard};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use ring::rand::SystemRandom;
use ring::signature::{ECDSA_P256_SHA256_ASN1_SIGNING, EcdsaKeyPair, KeyPair as _};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

const MANIFEST: &str = "application/vnd.oci.image.manifest.v1+json";
const INDEX: &str = "application/vnd.oci.image.index.v1+json";
const EMPTY: &str = "application/vnd.oci.empty.v1+json";
const BUNDLE: &str = "application/vnd.dev.sigstore.bundle.v0.3+json";
const CATALOG: &str = "application/vnd.wordperch.plugin.catalog.v1+json";
const REPOSITORY: &str = "plugins";
const TOKEN: &str = "stand-in-token";
const P256: [u8; 26] = [
    0x30, 0x59, 0x30, 0x13, 0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01, 0x06, 0x08, 0x2a, 0x86, 0x48, 0xce,
    0x3d, 0x03, 0x01, 0x07, 0x03, 0x42, 0x00,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Signing {
    Registry,
    Foreign,
    Flipped,
    Another,
    Unsigned,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Serving {
    Exact,
    Tampered,
    Redirect,
    Elsewhere,
    Missing,
    Mislabelled,
}

#[derive(Debug, Clone)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub publisher: String,
    pub api: (String, Option<String>),
    pub permissions: Vec<String>,
    pub bytes: Vec<u8>,
    pub size: Option<u64>,
    pub signing: Signing,
    pub serving: Serving,
}

impl Entry {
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

    pub fn sha256(&self) -> String {
        hex(&Sha256::digest(&self.bytes))
    }

    fn manifest(&self) -> Vec<u8> {
        let config = if self.serving == Serving::Mislabelled {
            "application/vnd.oci.image.config.v1+json"
        } else {
            "application/vnd.wasm.config.v0+json"
        };
        manifest(config, "application/wasm", &self.bytes, None)
    }

    pub fn digest(&self) -> String {
        digest(&self.manifest())
    }
}

#[derive(Debug, Clone)]
pub struct Artifact {
    pub repository: String,
    pub tag: String,
    pub media: String,
    pub bytes: Vec<u8>,
    pub signing: Signing,
    pub serving: Serving,
}

#[derive(Debug)]
pub struct Registry {
    address: SocketAddr,
    key: Arc<EcdsaKeyPair>,
    state: Arc<Mutex<State>>,
}

#[derive(Debug, Default)]
struct State {
    signer: Option<Arc<EcdsaKeyPair>>,
    serial: Option<i64>,
    objects: HashMap<String, Answer>,
    entries: Vec<Entry>,
    artifacts: Vec<Artifact>,
    files: HashMap<String, Vec<u8>>,
    held: HashMap<String, usize>,
    catalog: Option<Vec<u8>>,
    catalog_signing: Option<Signing>,
    token: bool,
    requests: Vec<String>,
    stopped: bool,
}

type Answer = (u16, Vec<u8>, Vec<(&'static str, String)>);

impl Registry {
    pub fn start(entries: Vec<Entry>) -> std::io::Result<Self> {
        let key = key_pair().ok_or_else(|| std::io::Error::other("no P-256 key"))?;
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
        registry.publish();
        let state = Arc::clone(&registry.state);
        std::thread::spawn(move || accept(&listener, address, &state));
        Ok(registry)
    }

    pub fn host(&self) -> String {
        self.address.to_string()
    }

    pub fn set_artifacts(&self, artifacts: Vec<Artifact>) {
        lock(&self.state).artifacts = artifacts;
        self.publish();
    }

    pub fn set_file(&self, path: &str, bytes: &[u8]) {
        lock(&self.state).files.insert(path.to_owned(), bytes.to_vec());
        self.publish();
    }

    pub fn hold_file(&self, path: &str, after: usize) {
        lock(&self.state).held.insert(path.to_owned(), after);
    }

    pub fn release_file(&self, path: &str) {
        lock(&self.state).held.remove(path);
    }

    pub fn address(&self) -> String {
        format!("{}/{REPOSITORY}", self.address)
    }

    pub fn public_key(&self) -> String {
        pem(self.key.public_key().as_ref())
    }

    pub fn key_id(&self) -> String {
        key_id(self.key.public_key().as_ref())
    }

    pub fn keys(&self) -> BTreeMap<String, Vec<u8>> {
        BTreeMap::from([(self.key_id(), self.key.public_key().as_ref().to_vec())])
    }

    pub fn signature(&self, bytes: &[u8]) -> Option<Vec<u8>> {
        bundle(&self.key, &digest(bytes), false)
    }

    pub fn set_entries(&self, entries: Vec<Entry>) {
        lock(&self.state).entries = entries;
        self.publish();
    }

    pub fn set_catalog(&self, raw: Option<Vec<u8>>) {
        lock(&self.state).catalog = raw;
        self.publish();
    }

    pub fn sign_as(&self, other: &Self) {
        lock(&self.state).signer = Some(Arc::clone(&other.key));
        self.publish();
    }

    pub fn number(&self, serial: i64) {
        lock(&self.state).serial = Some(serial);
        self.publish();
    }

    pub fn sign_catalog(&self, signing: Signing) {
        lock(&self.state).catalog_signing = Some(signing);
        self.publish();
    }

    pub fn require_token(&self) {
        lock(&self.state).token = true;
    }

    pub fn requests(&self) -> Vec<String> {
        lock(&self.state).requests.clone()
    }

    fn publish(&self) {
        let mut state = lock(&self.state);
        let mut objects = HashMap::new();
        let signer = Arc::clone(state.signer.as_ref().unwrap_or(&self.key));
        for (n, entry) in state.entries.iter().enumerate() {
            let repository = format!("{REPOSITORY}/{n}");
            let how = (&*signer, entry.signing, entry.serving);
            self.push_content(&mut objects, &repository, &entry.manifest(), &entry.bytes, how);
        }
        let catalog = state
            .catalog
            .clone()
            .unwrap_or_else(|| catalog(&state.entries, state.serial).to_string().into_bytes());
        let manifest = manifest(EMPTY, CATALOG, &catalog, None);
        push(&mut objects, REPOSITORY, &manifest, &catalog);
        objects.insert(
            format!("/v2/{REPOSITORY}/manifests/latest"),
            found(MANIFEST, manifest.clone()),
        );
        let signing = state.catalog_signing.unwrap_or(Signing::Registry);
        push_signature(&mut objects, REPOSITORY, &digest(&manifest), &signer, signing);
        self.push_artifacts(&mut objects, &state.artifacts, &signer);
        for (path, bytes) in &state.files {
            objects.insert(path.clone(), found("application/octet-stream", bytes.clone()));
        }
        state.objects = objects;
    }

    fn push_artifacts(&self, objects: &mut HashMap<String, Answer>, artifacts: &[Artifact], signer: &EcdsaKeyPair) {
        for artifact in artifacts {
            let how = (signer, artifact.signing, artifact.serving);
            let manifest = manifest(EMPTY, &artifact.media, &artifact.bytes, None);
            self.push_content(objects, &artifact.repository, &manifest, &artifact.bytes, how);
            let tagged = format!("/v2/{}/manifests/{}", artifact.repository, artifact.tag);
            objects.insert(tagged, found(MANIFEST, manifest));
        }
    }

    fn push_content(
        &self,
        objects: &mut HashMap<String, Answer>,
        repository: &str,
        manifest: &[u8],
        content: &[u8],
        (signer, signing, serving): (&EcdsaKeyPair, Signing, Serving),
    ) {
        push(objects, repository, manifest, content);
        let blob = format!("/v2/{repository}/blobs/{}", digest(content));
        match serving {
            Serving::Exact | Serving::Mislabelled => {}
            Serving::Tampered => {
                let mut bytes = content.to_vec();
                if let Some(last) = bytes.last_mut() {
                    *last ^= 0xff;
                }
                objects.insert(blob, found("application/octet-stream", bytes));
            }
            Serving::Redirect | Serving::Elsewhere => {
                let moved = format!("/moved/{repository}");
                let host = if serving == Serving::Redirect {
                    "127.0.0.1"
                } else {
                    "localhost"
                };
                let location = format!("http://{host}:{}{moved}", self.address.port());
                objects.insert(moved, found("application/octet-stream", content.to_vec()));
                objects.insert(blob, (307, Vec::new(), vec![("Location", location)]));
            }
            Serving::Missing => {
                objects.remove(&blob);
            }
        }
        push_signature(objects, repository, &digest(manifest), signer, signing);
    }
}

fn push_signature(
    objects: &mut HashMap<String, Answer>,
    repository: &str,
    about: &str,
    signer: &EcdsaKeyPair,
    signing: Signing,
) {
    let subject = if signing == Signing::Another {
        digest(b"another package")
    } else {
        about.to_owned()
    };
    let bundle = match signing {
        Signing::Registry | Signing::Another => bundle(signer, &subject, false),
        Signing::Flipped => bundle(signer, &subject, true),
        Signing::Foreign => key_pair().and_then(|key| bundle(&key, &subject, false)),
        Signing::Unsigned => None,
    };
    let Some(bundle) = bundle else { return };
    let manifest = manifest(EMPTY, BUNDLE, &bundle, Some(about));
    push(objects, repository, &manifest, &bundle);
    let index = json!({"schemaVersion": 2, "mediaType": INDEX, "manifests": [{
        "mediaType": MANIFEST, "size": manifest.len(), "digest": digest(&manifest), "artifactType": BUNDLE,
    }]});
    let tag = about.replace(':', "-");
    objects.insert(
        format!("/v2/{repository}/manifests/{tag}"),
        found(INDEX, index.to_string().into_bytes()),
    );
}

impl Drop for Registry {
    fn drop(&mut self) {
        lock(&self.state).stopped = true;
        drop(TcpStream::connect(self.address));
    }
}

fn found(media: &str, body: Vec<u8>) -> Answer {
    (200, body, vec![("Content-Type", media.to_owned())])
}

fn push(objects: &mut HashMap<String, Answer>, repository: &str, manifest: &[u8], layer: &[u8]) {
    objects.insert(
        format!("/v2/{repository}/manifests/{}", digest(manifest)),
        found(MANIFEST, manifest.to_vec()),
    );
    objects.insert(
        format!("/v2/{repository}/blobs/{}", digest(layer)),
        found("application/octet-stream", layer.to_vec()),
    );
}

fn manifest(config: &str, media: &str, layer: &[u8], subject: Option<&str>) -> Vec<u8> {
    let mut manifest = json!({
        "schemaVersion": 2,
        "mediaType": MANIFEST,
        "config": {"mediaType": config, "digest": digest(b"{}"), "size": 2},
        "layers": [{"mediaType": media, "digest": digest(layer), "size": layer.len()}],
    });
    if let (Some(subject), Some(fields)) = (subject, manifest.as_object_mut()) {
        fields.insert("artifactType".to_owned(), json!(BUNDLE));
        fields.insert(
            "subject".to_owned(),
            json!({"mediaType": MANIFEST, "digest": subject, "size": 2}),
        );
    }
    manifest.to_string().into_bytes()
}

fn catalog(entries: &[Entry], serial: Option<i64>) -> Value {
    let plugins: Vec<Value> = entries
        .iter()
        .enumerate()
        .map(|(n, entry)| {
            json!({
                "id": entry.id, "name": entry.name, "version": entry.version, "description": entry.description,
                "publisher": entry.publisher,
                "pluginApi": match &entry.api.1 {
                    Some(max) => json!({"min": entry.api.0, "max": max}),
                    None => json!({"min": entry.api.0}),
                },
                "permissions": entry.permissions,
                "package": {"repository": format!("{REPOSITORY}/{n}"), "digest": entry.digest(),
                    "size": entry.size.or_else(|| u64::try_from(entry.bytes.len()).ok())},
            })
        })
        .collect();
    json!({"name": "Stand-in Registry", "serial": serial, "plugins": plugins})
}

fn key_pair() -> Option<EcdsaKeyPair> {
    let rng = SystemRandom::new();
    let pkcs8 = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &rng).ok()?;
    EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, pkcs8.as_ref(), &rng).ok()
}

fn bundle(key: &EcdsaKeyPair, subject: &str, flipped: bool) -> Option<Vec<u8>> {
    let kind = "application/vnd.in-toto+json";
    let payload = json!({
        "_type": "https://in-toto.io/Statement/v1",
        "subject": [{"digest": {"sha256": subject.strip_prefix("sha256:")?}}],
        "predicateType": "https://sigstore.dev/cosign/sign/v1",
        "predicate": {},
    })
    .to_string();
    let message = format!("DSSEv1 {} {kind} {} {payload}", kind.len(), payload.len());
    let mut signature = key
        .sign(&SystemRandom::new(), message.as_bytes())
        .ok()?
        .as_ref()
        .to_vec();
    if let Some(last) = signature.last_mut().filter(|_| flipped) {
        *last ^= 1;
    }
    let bundle = json!({
        "mediaType": BUNDLE,
        "verificationMaterial": {"publicKey": {"hint": ""}},
        "dsseEnvelope": {
            "payload": STANDARD.encode(payload), "payloadType": kind, "signatures": [{"sig": STANDARD.encode(signature)}],
        },
    });
    Some(bundle.to_string().into_bytes())
}

fn accept(listener: &TcpListener, address: SocketAddr, state: &Arc<Mutex<State>>) {
    for stream in listener.incoming() {
        if lock(state).stopped {
            break;
        }
        let Ok(stream) = stream else { continue };
        let state = Arc::clone(state);
        std::thread::spawn(move || serve(stream, address, &state));
    }
}

fn lock(state: &Mutex<State>) -> MutexGuard<'_, State> {
    state.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn serve(stream: TcpStream, address: SocketAddr, state: &Mutex<State>) {
    let mut reader = BufReader::new(match stream.try_clone() {
        Ok(stream) => stream,
        Err(_) => return,
    });
    let mut line = String::new();
    if reader.read_line(&mut line).is_err() {
        return;
    }
    let mut signed_in = false;
    let mut header = String::new();
    while reader.read_line(&mut header).is_ok_and(|n| n > 2) {
        signed_in |= header
            .trim()
            .eq_ignore_ascii_case(&format!("authorization: bearer {TOKEN}"));
        header.clear();
    }
    let mut parts = line.split_whitespace();
    let (method, target) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    let path = target.split('?').next().unwrap_or("");
    let answer = {
        let mut state = lock(state);
        state.requests.push(format!("{method} {path}"));
        answer(method, path, address, signed_in, &state)
    };
    respond(stream, answer, || {
        let state = lock(state);
        state.held.get(path).copied().filter(|_| !state.stopped)
    });
}

fn answer(method: &str, path: &str, address: SocketAddr, signed_in: bool, state: &State) -> Answer {
    if method != "GET" {
        return (405, Vec::new(), Vec::new());
    }
    if path == "/token" {
        let token = json!({"token": TOKEN}).to_string();
        return found("application/json", token.into_bytes());
    }
    if state.token && !signed_in && path.starts_with("/v2/") {
        let challenge = format!("Bearer realm=\"http://{address}/token\",service=\"stand-in\"");
        return (401, b"{}".to_vec(), vec![("WWW-Authenticate", challenge)]);
    }
    if path == "/v2/" {
        return found("application/json", b"{}".to_vec());
    }
    state.objects.get(path).cloned().unwrap_or_else(|| {
        (
            404,
            b"{\"errors\":[]}".to_vec(),
            vec![("Content-Type", "application/json".into())],
        )
    })
}

#[expect(clippy::disallowed_methods, reason = "each answer is written on a thread of its own")]
fn respond(mut stream: TcpStream, (status, body, headers): Answer, stop_after: impl Fn() -> Option<usize>) {
    let reason = match status {
        200 => "OK",
        307 => "Temporary Redirect",
        401 => "Unauthorized",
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
    drop(stream.write_all(head.as_bytes()));
    let (first, rest) = body.split_at(stop_after().unwrap_or(0).min(body.len()));
    drop(stream.write_all(first));
    while stop_after().is_some() {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    drop(stream.write_all(rest));
    drop(stream.flush());
    drop(stream.shutdown(std::net::Shutdown::Write));
    drop(stream.read(&mut [0; 1]));
}

fn pem(point: &[u8]) -> String {
    let body = STANDARD.encode([&P256[..], point].concat());
    let (first, second) = body.split_at(64);
    format!("-----BEGIN PUBLIC KEY-----\n{first}\n{second}\n-----END PUBLIC KEY-----\n")
}

fn key_id(point: &[u8]) -> String {
    hex(&Sha256::digest([&P256[..], point].concat()))[..16].to_owned()
}

fn digest(bytes: &[u8]) -> String {
    format!("sha256:{}", hex(&Sha256::digest(bytes)))
}

pub(crate) fn base64(bytes: &[u8]) -> String {
    STANDARD.encode(bytes)
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::with_capacity(64), |mut out, byte| {
        let _ = write!(out, "{byte:02x}");
        out
    })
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
    fn it_serves_packages_signatures_and_each_fault() {
        let mut tampered = Entry::new("fixture.tampered", "1.0.0", b"tampered".to_vec());
        tampered.serving = Serving::Tampered;
        let mut moved = Entry::new("fixture.moved", "1.0.0", b"moved".to_vec());
        moved.serving = Serving::Redirect;
        moved.signing = Signing::Unsigned;
        let good = Entry::new("fixture.good", "1.0.0", b"good".to_vec());
        let registry = Registry::start(vec![good.clone(), tampered, moved.clone()]).expect("start");
        let blob = |n: usize, bytes: &[u8]| format!("/v2/plugins/{n}/blobs/{}", digest(bytes));
        assert_eq!(get(&registry, &blob(0, b"good")), (200, b"good".to_vec()));
        assert_ne!(get(&registry, &blob(1, b"tampered")).1, b"tampered");
        assert_eq!(get(&registry, &blob(2, b"moved")).0, 307);
        let signatures = |n: usize, entry: &Entry| {
            let tag = entry.digest().replace(':', "-");
            get(&registry, &format!("/v2/plugins/{n}/manifests/{tag}")).0
        };
        assert_eq!((signatures(0, &good), signatures(2, &moved)), (200, 404));
        let latest: Value =
            serde_json::from_slice(&get(&registry, "/v2/plugins/manifests/latest").1).expect("a manifest");
        assert_eq!(latest["layers"][0]["mediaType"], CATALOG);
        registry.require_token();
        assert_eq!(get(&registry, "/v2/").0, 401);
        assert!(registry.public_key().starts_with("-----BEGIN PUBLIC KEY-----\nMFkw"));
        assert_eq!(registry.key_id().len(), 16);
    }
}
