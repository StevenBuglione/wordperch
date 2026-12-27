mod inspect;
mod routes;
mod transcript;
mod wire;

use serde_json::Value;
use std::collections::BTreeMap;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

pub use transcript::{Program, Reaction, Transcript};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub method: String,
    pub target: String,
    pub body: Vec<u8>,
}

impl Request {
    pub fn line(&self) -> String {
        format!("{} {}", self.method, self.target.split('?').next().unwrap_or(""))
    }

    pub fn json(&self) -> Option<Value> {
        serde_json::from_slice(&self.body).ok()
    }
}

pub const ANY_IMAGE: &str = "*";

#[derive(Default)]
struct Programs(BTreeMap<String, Arc<dyn Program>>);

impl Programs {
    fn of(&self, image: &str) -> Option<Arc<dyn Program>> {
        self.0.get(image).or_else(|| self.0.get(ANY_IMAGE)).cloned()
    }
}

impl std::fmt::Debug for Programs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.0.keys()).finish()
    }
}

#[derive(Debug, Default)]
struct State {
    requests: Vec<Request>,
    volumes: BTreeMap<String, Value>,
    networks: BTreeMap<String, bool>,
    containers: BTreeMap<String, Value>,
    connected: BTreeMap<String, Vec<String>>,
    scripts: BTreeMap<String, Transcript>,
    images: BTreeMap<String, Value>,
    names: BTreeMap<String, String>,
    killed: Vec<String>,
    stopped: Vec<String>,
    next: u32,
    queues: BTreeMap<String, std::collections::VecDeque<Transcript>>,
    assigned: BTreeMap<String, Transcript>,
    inputs: Vec<Input>,
    files: BTreeMap<String, Vec<u8>>,
    programs: Programs,
    creating: Option<std::time::Duration>,
    holds_next: bool,
    holding: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Input {
    pub image: String,
    pub command: Vec<String>,
    pub bytes: Vec<u8>,
}

#[derive(Debug)]
pub struct FakeEngine {
    socket: PathBuf,
    state: Arc<Mutex<State>>,
}

impl FakeEngine {
    pub fn start(dir: &Path) -> std::io::Result<Self> {
        Self::listen(dir.join("podman/podman.sock"), "5.4.0")
    }

    pub fn listen(socket: PathBuf, version: &'static str) -> std::io::Result<Self> {
        std::fs::create_dir_all(socket.parent().unwrap_or(Path::new("/")))?;
        drop(std::fs::remove_file(&socket));
        let listener = UnixListener::bind(&socket)?;
        let state = Arc::new(Mutex::new(State::default()));
        let shared = Arc::clone(&state);
        std::thread::spawn(move || accept(version, &listener, &shared));
        Ok(Self { socket, state })
    }

    pub fn socket(&self) -> &Path {
        &self.socket
    }

    pub fn requests(&self) -> Vec<Request> {
        lock(&self.state).requests.clone()
    }

    pub fn created(&self) -> Vec<Value> {
        let state = lock(&self.state);
        state
            .requests
            .iter()
            .filter(|r| r.line() == "POST /containers/create")
            .filter_map(Request::json)
            .collect()
    }

    pub fn image(&self, reference: &str, labels: Value) {
        lock(&self.state).keep_image(reference, labels);
    }

    pub fn script(&self, image: &str, transcript: Transcript) {
        lock(&self.state).scripts.insert(image.to_owned(), transcript);
    }

    pub fn queue(&self, image: &str, transcript: Transcript) {
        lock(&self.state)
            .queues
            .entry(image.to_owned())
            .or_default()
            .push_back(transcript);
    }

    pub fn program(&self, image: &str, program: Arc<dyn Program>) {
        lock(&self.state).programs.0.insert(image.to_owned(), program);
    }

    pub fn inputs(&self) -> Vec<Input> {
        lock(&self.state).inputs.clone()
    }

    pub fn file(&self, path: &str, contents: &[u8]) {
        lock(&self.state).files.insert(path.to_owned(), contents.to_vec());
    }

    pub fn forget(&self, path: &str) {
        lock(&self.state).files.remove(path);
    }

    pub fn has_volume(&self, name: &str) -> bool {
        lock(&self.state).volumes.contains_key(name)
    }

    pub fn keep_volume(&self, name: &str) {
        let volume = serde_json::json!({"Name": name, "Driver": "local", "Labels": {}});
        lock(&self.state).volumes.insert(name.to_owned(), volume);
    }

    pub fn volumes(&self) -> Vec<String> {
        lock(&self.state).volumes.keys().cloned().collect()
    }

    pub fn hold_next_container(&self) {
        lock(&self.state).holds_next = true;
    }

    pub fn holding(&self) -> bool {
        lock(&self.state).holding
    }

    pub fn let_go(&self) {
        lock(&self.state).holding = false;
    }

    pub fn slow_to_create(&self, delay: std::time::Duration) {
        lock(&self.state).creating = Some(delay);
    }

    pub fn containers(&self) -> usize {
        lock(&self.state).containers.len()
    }

    pub fn container_ids(&self) -> Vec<String> {
        lock(&self.state).containers.keys().cloned().collect()
    }

    pub fn networks(&self) -> Vec<String> {
        lock(&self.state).networks.keys().cloned().collect()
    }

    pub fn image_names(&self, image: &str) -> Vec<String> {
        lock(&self.state).names_of(image)
    }

    pub fn keep_container(&self, spec: &Value) -> String {
        lock(&self.state).keep_container(spec)
    }

    pub fn stopped(&self) -> Vec<String> {
        lock(&self.state).stopped.clone()
    }

    pub fn killed(&self) -> Vec<String> {
        lock(&self.state).killed.clone()
    }
}

impl Drop for FakeEngine {
    fn drop(&mut self) {
        drop(std::fs::remove_file(&self.socket));
        drop(UnixStream::connect(&self.socket));
    }
}

impl State {
    fn keep_image(&mut self, reference: &str, labels: Value) {
        self.images.insert(reference.to_owned(), labels);
        self.names.insert(reference.to_owned(), reference.to_owned());
    }

    fn names_of(&self, image: &str) -> Vec<String> {
        let named = |reference: &String| reference == image || inspect::image_id(reference) == image;
        self.names
            .iter()
            .filter(|(_, reference)| named(reference))
            .map(|(name, _)| name.clone())
            .collect()
    }

    fn keep_container(&mut self, spec: &Value) -> String {
        self.next += 1;
        let id = format!("c{}", self.next);
        self.containers.insert(id.clone(), spec.clone());
        id
    }
}

fn accept(version: &'static str, listener: &UnixListener, shared: &Arc<Mutex<State>>) {
    for stream in listener.incoming() {
        let Ok(stream) = stream else { break };
        let state = Arc::clone(shared);
        std::thread::spawn(move || drop(wire::serve(version, stream, &state)));
    }
}

fn lock(state: &Mutex<State>) -> MutexGuard<'_, State> {
    state.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}
