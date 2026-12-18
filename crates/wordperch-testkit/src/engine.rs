//! A fake container engine on a Unix socket (#268): it answers the Engine API calls WordPerch's agent runtime makes
//! and executes nothing.
//!
//! It plays a rootless Podman (or Docker) the way [`FakeEngine.kt`] played one for the retired Kotlin tests: it keeps
//! volumes, networks and containers, echoes a created container's settings back on inspection (Podman calls a user
//! network "bridge" and lists its default capabilities, as the real one does), and replays a recorded [`Transcript`]
//! as the attach stream of each container started from an image. No program runs and no
//! image is pulled: an unknown image's container prints nothing and exits 0. An image build records the tag and the
//! Containerfile's labels, so the built image can be inspected, listed and removed. A test that can't script each
//! container ahead gives an image a [`Program`], which picks each container's transcript and reacts to what it reads.
//!
//! ```no_run
//! # use wordperch_testkit::engine::{FakeEngine, Kind, Transcript};
//! let engine = FakeEngine::start(Kind::Podman, &std::env::temp_dir().join("engine")).unwrap();
//! engine.script("localhost/agent:1", Transcript::new(0).stdout("hello\n"));
//! // point the code under test at engine.socket(), then:
//! let asked: Vec<String> = engine.requests().iter().map(|r| r.line()).collect();
//! ```
//!
//! [`FakeEngine.kt`]: https://github.com/StevenBuglione/wordperch/blob/337dcb69a751f28594397e3bdcaa7b81f43d4de7/shared/intelligence/src/testFixtures/kotlin/wordperch/intelligence/sandbox/FakeEngine.kt

use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

/// Which engine the fake plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Podman,
    Docker,
}

/// A request the engine received, with any API version prefix (`/v1.41`) taken off the path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub method: String,
    /// The path and query, such as `/containers/create?name=x`.
    pub target: String,
    pub body: Vec<u8>,
}

impl Request {
    /// `METHOD /path` without the query, for comparing what two runtimes asked.
    pub fn line(&self) -> String {
        format!("{} {}", self.method, self.target.split('?').next().unwrap_or(""))
    }

    /// The body as JSON, when it is JSON.
    pub fn json(&self) -> Option<Value> {
        serde_json::from_slice(&self.body).ok()
    }
}

/// What a container "prints" and how it ends: the frames of its attach stream, in order, and its exit code.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Transcript {
    /// Each frame: stream 1 is standard output, 2 standard error.
    pub frames: Vec<(u8, Vec<u8>)>,
    pub exit: i64,
    /// Keeps the attach stream open after the frames until the container is killed or removed, as a long-running
    /// program such as the egress proxy does.
    pub held: bool,
    /// Where the program reads a line of its standard input: before the frame at each index (the length of
    /// `frames` for after the last). What it reads is kept ([`FakeEngine::inputs`]).
    pub reads: Vec<usize>,
    /// Keeps the attach stream open this long after the frames, unless killed first, as a program that takes a
    /// moment to finish does.
    pub ends_after: Option<std::time::Duration>,
    /// What the program prints when the engine stops it (`POST /containers/{id}/stop`, its SIGTERM) before it exits
    /// with `exit`. Without it the program ignores the signal and is killed: the fake doesn't wait out the grace.
    pub stops: Option<Vec<(u8, Vec<u8>)>>,
}

impl Transcript {
    pub fn new(exit: i64) -> Self {
        Self {
            frames: Vec::new(),
            exit,
            held: false,
            reads: Vec::new(),
            ends_after: None,
            stops: None,
        }
    }

    /// Ends on the engine's stop by printing `text` on standard output; call it again to print more.
    #[must_use]
    pub fn on_stop(mut self, text: &str) -> Self {
        self.stops
            .get_or_insert_with(Vec::new)
            .push((1, text.as_bytes().to_vec()));
        self
    }

    /// Ends `after` its last frame, unless it is killed first.
    #[must_use]
    pub const fn ends_after(mut self, after: std::time::Duration) -> Self {
        self.ends_after = Some(after);
        self
    }

    /// Reads one line of standard input here (up to a newline or its end), before the frames that follow.
    #[must_use]
    pub fn input(mut self) -> Self {
        self.reads.push(self.frames.len());
        self
    }

    /// Runs until killed: the attach stream stays open after the frames.
    #[must_use]
    pub fn held(mut self) -> Self {
        self.held = true;
        self
    }

    #[must_use]
    pub fn stdout(mut self, text: &str) -> Self {
        self.frames.push((1, text.as_bytes().to_vec()));
        self
    }

    #[must_use]
    pub fn stderr(mut self, text: &str) -> Self {
        self.frames.push((2, text.as_bytes().to_vec()));
        self
    }

    /// A recorded transcript: `{"exit": 0, "frames": [{"stream": 1, "text": "…"}]}`, as under
    /// `tests/fixtures/intelligence/engine/`.
    pub fn from_json(value: &Value) -> anyhow::Result<Self> {
        let exit = value["exit"]
            .as_i64()
            .ok_or_else(|| anyhow::anyhow!("a transcript needs an exit code"))?;
        let mut out = Self::new(exit);
        for frame in value["frames"].as_array().into_iter().flatten() {
            let stream = frame["stream"]
                .as_u64()
                .and_then(|s| u8::try_from(s).ok())
                .filter(|s| *s == 1 || *s == 2);
            let text = frame["text"].as_str();
            match (stream, text) {
                (Some(stream), Some(text)) => out.frames.push((stream, text.as_bytes().to_vec())),
                _ => anyhow::bail!("a frame needs a stream of 1 or 2 and a text: {frame}"),
            }
        }
        Ok(out)
    }

    /// The attach stream's bytes: each frame as the engine multiplexes it (stream, three zeros, big-endian size).
    pub fn multiplexed(&self) -> Vec<u8> {
        self.multiplexed_range(0, self.frames.len())
    }

    /// The frames from `from` up to `to`, multiplexed.
    pub fn multiplexed_range(&self, from: usize, to: usize) -> Vec<u8> {
        multiplex(self.frames.get(from..to).unwrap_or_default())
    }
}

fn multiplex(frames: &[(u8, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::new();
    for (stream, payload) in frames {
        out.extend_from_slice(&[*stream, 0, 0, 0]);
        let size = u32::try_from(payload.len()).unwrap_or(u32::MAX);
        out.extend_from_slice(&size.to_be_bytes());
        out.extend_from_slice(payload);
    }
    out
}

/// What a [`Program`] does with a line it read: frames it prints at once, and the exit code it will end with.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reaction {
    pub frames: Vec<(u8, Vec<u8>)>,
    pub exit: Option<i64>,
}

impl Reaction {
    /// Prints `text` on standard output.
    #[must_use]
    pub fn stdout(mut self, text: &str) -> Self {
        self.frames.push((1, text.as_bytes().to_vec()));
        self
    }

    /// Ends with `code`.
    #[must_use]
    pub const fn exit(mut self, code: i64) -> Self {
        self.exit = Some(code);
        self
    }
}

/// A stand-in program for an image that answers as it runs, for a test that can't script each container ahead:
/// what a container plays, chosen from its settings when it is created, and what it does with each line it reads.
pub trait Program: Send + Sync {
    /// What a container created with `spec` (its create body) plays; `None` leaves it to the image's script.
    fn start(&self, spec: &Value) -> Option<Transcript>;

    /// What the container created with `spec` does after reading `line` at one of its transcript's read points.
    fn read(&self, spec: &Value, line: &[u8]) -> Reaction {
        let _ = (spec, line);
        Reaction::default()
    }
}

/// The programs by image; `Debug` shows only their images.
#[derive(Default)]
struct Programs(BTreeMap<String, Arc<dyn Program>>);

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
    killed: Vec<String>,
    /// Containers the engine was asked to stop, in order.
    stopped: Vec<String>,
    next: u32,
    /// Transcripts each played once, in order, by the next containers of an image; then its script.
    queues: BTreeMap<String, std::collections::VecDeque<Transcript>>,
    /// The transcript each container was given when it was created.
    assigned: BTreeMap<String, Transcript>,
    inputs: Vec<Input>,
    /// Files a container's archive answers with, by their path inside it.
    files: BTreeMap<String, Vec<u8>>,
    /// Stand-in programs, by image: after the queue, before the script.
    programs: Programs,
}

/// A line a container read from its standard input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Input {
    pub image: String,
    /// The container's command, its arguments.
    pub command: Vec<String>,
    pub bytes: Vec<u8>,
}

/// The fake engine. It stops listening, and removes its socket, when dropped.
#[derive(Debug)]
pub struct FakeEngine {
    kind: Kind,
    socket: PathBuf,
    state: Arc<Mutex<State>>,
}

impl FakeEngine {
    /// Listens on `{dir}/podman/podman.sock` (or `{dir}/docker.sock`), where the runtime looks under
    /// `XDG_RUNTIME_DIR`. `dir` is created if needed.
    pub fn start(kind: Kind, dir: &Path) -> std::io::Result<Self> {
        let socket = match kind {
            Kind::Podman => dir.join("podman/podman.sock"),
            Kind::Docker => dir.join("docker.sock"),
        };
        std::fs::create_dir_all(socket.parent().unwrap_or(dir))?;
        let _ = std::fs::remove_file(&socket);
        let listener = UnixListener::bind(&socket)?;
        let state = Arc::new(Mutex::new(State::default()));
        let shared = Arc::clone(&state);
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else { break };
                let state = Arc::clone(&shared);
                std::thread::spawn(move || {
                    let _ = serve(kind, stream, &state);
                });
            }
        });
        Ok(Self { kind, socket, state })
    }

    pub fn kind(&self) -> Kind {
        self.kind
    }

    /// The socket's path.
    pub fn socket(&self) -> &Path {
        &self.socket
    }

    /// Every request so far, oldest first.
    pub fn requests(&self) -> Vec<Request> {
        lock(&self.state).requests.clone()
    }

    /// Each container create body, in order, as the runtime sent it.
    pub fn created(&self) -> Vec<Value> {
        let state = lock(&self.state);
        state
            .requests
            .iter()
            .filter(|r| r.line() == "POST /containers/create")
            .filter_map(Request::json)
            .collect()
    }

    /// Makes an image known, with its labels, so inspecting it answers 200.
    pub fn image(&self, reference: &str, labels: Value) {
        lock(&self.state).images.insert(reference.to_owned(), labels);
    }

    /// What a container from `image` prints and how it exits.
    pub fn script(&self, image: &str, transcript: Transcript) {
        lock(&self.state).scripts.insert(image.to_owned(), transcript);
    }

    /// What the next container from `image` plays, once; containers after the queued ones play its script.
    pub fn queue(&self, image: &str, transcript: Transcript) {
        lock(&self.state)
            .queues
            .entry(image.to_owned())
            .or_default()
            .push_back(transcript);
    }

    /// Runs `program` for containers from `image` that have nothing queued.
    pub fn program(&self, image: &str, program: Arc<dyn Program>) {
        lock(&self.state).programs.0.insert(image.to_owned(), program);
    }

    /// Every line containers read from their standard input, oldest first.
    pub fn inputs(&self) -> Vec<Input> {
        lock(&self.state).inputs.clone()
    }

    /// A file every container's archive holds at `path` (absolute, such as `/profile/auth.json`).
    pub fn file(&self, path: &str, contents: &[u8]) {
        lock(&self.state).files.insert(path.to_owned(), contents.to_vec());
    }

    /// Removes a file [`FakeEngine::file`] added.
    pub fn forget(&self, path: &str) {
        lock(&self.state).files.remove(path);
    }

    /// Whether a volume of that name exists.
    pub fn has_volume(&self, name: &str) -> bool {
        lock(&self.state).volumes.contains_key(name)
    }

    /// The names of the volumes that exist.
    pub fn volumes(&self) -> Vec<String> {
        lock(&self.state).volumes.keys().cloned().collect()
    }

    /// The containers that exist now.
    pub fn containers(&self) -> usize {
        lock(&self.state).containers.len()
    }

    /// The containers the engine was asked to stop, in order.
    pub fn stopped(&self) -> Vec<String> {
        lock(&self.state).stopped.clone()
    }

    /// The containers the engine was asked to kill (a stop the program ignored counts), in order.
    pub fn killed(&self) -> Vec<String> {
        lock(&self.state).killed.clone()
    }
}

impl Drop for FakeEngine {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.socket);
        // Wake the accept loop so it sees the socket is gone; it ends with the process otherwise.
        let _ = UnixStream::connect(&self.socket);
    }
}

fn lock(state: &Mutex<State>) -> MutexGuard<'_, State> {
    state.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// One reply: status, JSON body (or none), and whether the connection becomes the attach stream.
struct Reply {
    status: u16,
    body: Option<Value>,
    attach: Option<Attach>,
    /// The container whose attach stream stays open until it is killed or removed.
    hold: Option<String>,
    /// A body that isn't JSON, such as an archive.
    raw: Option<Vec<u8>>,
}

impl Reply {
    fn with_raw(mut self, bytes: Vec<u8>) -> Self {
        self.raw = Some(bytes);
        self
    }
}

/// An attach stream to play: the container, its transcript, and what it was started as.
struct Attach {
    container: String,
    transcript: Transcript,
    image: String,
    command: Vec<String>,
}

fn reply(status: u16, body: Value) -> Reply {
    Reply {
        status,
        body: Some(body),
        attach: None,
        hold: None,
        raw: None,
    }
}

fn empty(status: u16) -> Reply {
    Reply {
        status,
        body: None,
        attach: None,
        hold: None,
        raw: None,
    }
}

/// Serves requests on one connection until the client closes it or it becomes an attach stream.
fn serve(kind: Kind, stream: UnixStream, state: &Mutex<State>) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut writer = stream;
    while let Some(request) = read_request(&mut reader)? {
        let answer = route(kind, &request, state);
        lock(state).requests.push(request);
        if let Some(attach) = answer.attach {
            writer.write_all(
                b"HTTP/1.1 101 UPGRADED\r\nContent-Type: application/vnd.docker.multiplexed-stream\r\n\
                  Connection: Upgrade\r\nUpgrade: tcp\r\n\r\n",
            )?;
            play(&attach, &mut reader, &mut writer, state)?;
            let running = || {
                let state = lock(state);
                state.containers.contains_key(&attach.container)
                    && !state.killed.contains(&attach.container)
                    && !state.stopped.contains(&attach.container)
            };
            let until = attach
                .transcript
                .ends_after
                .map(|after| std::time::Instant::now() + after);
            if answer.hold.is_some() || until.is_some() {
                while running() && until.is_none_or(|until| std::time::Instant::now() < until) {
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
            }
            let stopping = {
                let state = lock(state);
                state.stopped.contains(&attach.container) && !state.killed.contains(&attach.container)
            };
            if let (true, Some(frames)) = (stopping, &attach.transcript.stops) {
                writer.write_all(&multiplex(frames))?;
                writer.flush()?;
            }
            return writer.shutdown(std::net::Shutdown::Both);
        }
        let body = answer
            .raw
            .unwrap_or_else(|| answer.body.map_or_else(Vec::new, |b| b.to_string().into_bytes()));
        let head = format!(
            "HTTP/1.1 {} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nApi-Version: 1.41\r\n\r\n",
            answer.status,
            body.len()
        );
        writer.write_all(head.as_bytes())?;
        writer.write_all(&body)?;
    }
    Ok(())
}

/// Plays a transcript onto an attach stream, reading a line of standard input wherever it says.
fn play(
    attach: &Attach,
    reader: &mut impl BufRead,
    writer: &mut impl Write,
    state: &Mutex<State>,
) -> std::io::Result<()> {
    let transcript = &attach.transcript;
    let mut at = 0;
    for &read in &transcript.reads {
        let read = read.min(transcript.frames.len());
        writer.write_all(&transcript.multiplexed_range(at, read))?;
        writer.flush()?;
        at = read;
        let mut line = Vec::new();
        reader.read_until(b'\n', &mut line)?;
        let (gone, program) = {
            let mut state = lock(state);
            state.inputs.push(Input {
                image: attach.image.clone(),
                command: attach.command.clone(),
                bytes: line.clone(),
            });
            let program = state.programs.0.get(&attach.image).cloned();
            let spec = state.containers.get(&attach.container).cloned();
            let gone = spec.is_none() || state.killed.contains(&attach.container);
            (gone, program.zip(spec))
        };
        if gone {
            return Ok(());
        }
        if let Some((program, spec)) = program {
            let reaction = program.read(&spec, &line);
            if let (Some(exit), Some(assigned)) = (reaction.exit, lock(state).assigned.get_mut(&attach.container)) {
                assigned.exit = exit;
            }
            writer.write_all(&multiplex(&reaction.frames))?;
            writer.flush()?;
        }
    }
    writer.write_all(&transcript.multiplexed_range(at, transcript.frames.len()))
}

/// Reads one HTTP/1.1 request, with a `Content-Length` or chunked body; `None` once the client has closed.
fn read_request(reader: &mut impl BufRead) -> std::io::Result<Option<Request>> {
    let mut line = String::new();
    if reader.read_line(&mut line)? == 0 {
        return Ok(None);
    }
    let mut parts = line.split_whitespace();
    let method = parts.next().unwrap_or("").to_owned();
    let target = parts.next().unwrap_or("").to_owned();
    let (mut length, mut chunked) = (0usize, false);
    loop {
        let mut header = String::new();
        if reader.read_line(&mut header)? == 0 || header.trim().is_empty() {
            break;
        }
        let (name, value) = header.split_once(':').unwrap_or((&header, ""));
        match name.trim().to_ascii_lowercase().as_str() {
            "content-length" => length = value.trim().parse().unwrap_or(0),
            "transfer-encoding" => chunked = value.to_ascii_lowercase().contains("chunked"),
            _ => {}
        }
    }
    let body = if chunked {
        read_chunked(reader)?
    } else {
        read_exact(reader, length)?
    };
    Ok(Some(Request {
        method,
        target: unversioned(&target),
        body,
    }))
}

fn read_exact(reader: &mut impl BufRead, length: usize) -> std::io::Result<Vec<u8>> {
    let mut body = vec![0; length];
    reader.read_exact(&mut body)?;
    Ok(body)
}

fn read_chunked(reader: &mut impl BufRead) -> std::io::Result<Vec<u8>> {
    let mut body = Vec::new();
    loop {
        let mut size = String::new();
        reader.read_line(&mut size)?;
        let size = usize::from_str_radix(size.trim().split(';').next().unwrap_or("0"), 16).unwrap_or(0);
        let mut chunk = read_exact(reader, size + 2)?;
        chunk.truncate(size);
        body.extend_from_slice(&chunk);
        if size == 0 {
            return Ok(body);
        }
    }
}

/// `/v1.41/containers/json` and `/v4.0.0/libpod/info` keep their libpod prefix only; the compat version goes.
fn unversioned(target: &str) -> String {
    let rest = target.strip_prefix("/v").and_then(|r| r.split_once('/'));
    match rest {
        Some((version, path))
            if version.chars().all(|c| c.is_ascii_digit() || c == '.') && !path.starts_with("libpod") =>
        {
            format!("/{path}")
        }
        _ => target.to_owned(),
    }
}

/// The answer to one request.
fn route(kind: Kind, request: &Request, state: &Mutex<State>) -> Reply {
    let path = request.target.split('?').next().unwrap_or("").to_owned();
    let segments: Vec<&str> = path.trim_start_matches('/').split('/').collect();
    let mut state = lock(state);
    match (request.method.as_str(), segments.as_slice()) {
        ("GET", ["_ping"]) => empty(200),
        ("GET", ["version"]) => reply(200, version(kind)),
        ("GET", ["info"]) => reply(200, json!({"SecurityOptions": security(kind)})),
        ("GET", ["v4.0.0", "libpod", "info"]) if kind == Kind::Podman => {
            reply(200, json!({"host": {"security": {"rootless": true}}}))
        }
        ("GET", ["images", "json"]) => reply(
            200,
            Value::Array(
                state
                    .images
                    .iter()
                    .map(|(reference, labels)| json!({"Id": image_id(reference), "Labels": labels}))
                    .collect(),
            ),
        ),
        ("GET", ["images", name @ .., "json"]) => match known(&state, &name.join("/")) {
            Some(reference) => reply(
                200,
                json!({"Id": image_id(&reference), "Config": {"Labels": state.images[&reference]}}),
            ),
            None => reply(404, json!({"message": "no such image"})),
        },
        ("DELETE", ["images", name @ ..]) => match known(&state, &name.join("/")) {
            Some(reference) => {
                state.images.remove(&reference);
                reply(200, json!([{"Deleted": image_id(&reference)}]))
            }
            None => reply(404, json!({"message": "no such image"})),
        },
        ("POST", ["build"]) => build(&mut state, request),
        ("POST", ["volumes", "create"]) => {
            let name = field(request, "Name");
            let labels = request
                .json()
                .map(|b| b["Labels"].clone())
                .filter(Value::is_object)
                .unwrap_or(json!({}));
            let volume = json!({"Name": name, "Driver": "local", "Mountpoint": format!("/volumes/{name}/_data"),
                "Labels": labels, "Scope": "local", "Options": {}});
            state.volumes.insert(name, volume.clone());
            reply(201, volume)
        }
        ("GET", ["volumes", name]) => found(state.volumes.get(*name).cloned()),
        ("DELETE", ["volumes", name]) => empty(if state.volumes.remove(*name).is_some() {
            204
        } else {
            404
        }),
        ("POST", ["networks", "create"]) => {
            let internal = request.json().and_then(|b| b["Internal"].as_bool()).unwrap_or(false);
            state.networks.insert(field(request, "Name"), internal);
            reply(201, json!({"Id": "net"}))
        }
        ("GET", ["networks", name]) => found(state.networks.get(*name).map(|i| json!({"Internal": i}))),
        ("POST", ["networks", name, "connect"]) => connect(&mut state, name, request),
        _ => containers(kind, request, &segments, &mut state),
    }
}

/// The container calls: create, list, inspect, start, attach, wait, stop, kill, archive and remove.
fn containers(kind: Kind, request: &Request, segments: &[&str], state: &mut State) -> Reply {
    match (request.method.as_str(), segments) {
        ("POST", ["containers", "create"]) => {
            state.next += 1;
            let id = format!("c{}", state.next);
            let spec = request.json().unwrap_or(Value::Null);
            let image = spec["Image"].as_str().unwrap_or_default().to_owned();
            let queued = state
                .queues
                .get_mut(&image)
                .and_then(std::collections::VecDeque::pop_front);
            let program = state.programs.0.get(&image).cloned();
            let assigned = queued
                .or_else(|| program.and_then(|p| p.start(&spec)))
                .unwrap_or_else(|| state.scripts.get(&image).cloned().unwrap_or_default());
            state.assigned.insert(id.clone(), assigned);
            state.containers.insert(id.clone(), spec);
            reply(201, json!({"Id": id, "Warnings": []}))
        }
        ("GET", ["containers", "json"]) => reply(
            200,
            Value::Array(
                state
                    .containers
                    .iter()
                    .map(|(id, spec)| json!({"Id": id, "Labels": spec["Labels"]}))
                    .collect(),
            ),
        ),
        ("GET", ["containers", id, "json"]) => match state.containers.get(*id) {
            Some(spec) => reply(200, inspect(kind, spec, state.connected.get(*id))),
            None => reply(404, json!({"message": "no such container"})),
        },
        ("GET", ["v4.0.0", "libpod", "containers", id, "json"]) if kind == Kind::Podman => {
            found(state.containers.get(*id).map(libpod_inspect))
        }
        ("POST", ["containers", id, "attach"]) => match state.containers.get(*id) {
            Some(spec) => {
                let script = transcript(state, id, spec);
                let command = spec["Cmd"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect();
                Reply {
                    status: 101,
                    body: None,
                    raw: None,
                    hold: script.held.then(|| (*id).to_owned()),
                    attach: Some(Attach {
                        container: (*id).to_owned(),
                        image: spec["Image"].as_str().unwrap_or_default().to_owned(),
                        command,
                        transcript: script,
                    }),
                }
            }
            None => reply(404, json!({"message": "no such container"})),
        },
        // A killed container ends with SIGKILL's 137, as Podman and Docker report it, whatever its script says.
        ("POST", ["containers", id, "wait"])
            if state.killed.iter().any(|k| k == id) && state.containers.contains_key(*id) =>
        {
            reply(200, json!({"StatusCode": 137}))
        }
        ("POST", ["containers", id, "wait"]) => match state.containers.get(*id) {
            Some(spec) => reply(200, json!({"StatusCode": transcript(state, id, spec).exit})),
            None => reply(404, json!({"message": "no such container"})),
        },
        ("POST", ["containers", id, "kill"]) if state.containers.contains_key(*id) => {
            state.killed.push((*id).to_owned());
            empty(204)
        }
        ("POST", ["containers", id, "stop"]) if state.containers.contains_key(*id) => {
            state.stopped.push((*id).to_owned());
            let spec = state.containers.get(*id).cloned().unwrap_or_default();
            if transcript(state, id, &spec).stops.is_none() {
                // A program that ignores its stop signal is killed once the grace period is over.
                state.killed.push((*id).to_owned());
            }
            empty(204)
        }
        ("POST", ["containers", id, "start" | "kill" | "stop"]) => {
            empty(if state.containers.contains_key(*id) { 204 } else { 404 })
        }
        ("PUT", ["containers", id, "archive"]) if kind == Kind::Docker && state.containers.contains_key(*id) => {
            reply(400, json!({"message": "container rootfs is marked read-only"}))
        }
        ("PUT", ["containers", id, "archive"]) => empty(if state.containers.contains_key(*id) { 200 } else { 404 }),
        ("GET", ["containers", id, "archive"]) if state.containers.contains_key(*id) => archive(state, request),
        ("DELETE", ["containers", id]) => empty(if state.containers.remove(*id).is_some() {
            204
        } else {
            404
        }),
        _ => reply(
            500,
            json!({"message": format!("the fake engine has no {}", request.line())}),
        ),
    }
}

/// The reference an image is known by, looked up by that reference or by its id.
fn known(state: &State, name: &str) -> Option<String> {
    if state.images.contains_key(name) {
        return Some(name.to_owned());
    }
    state.images.keys().find(|r| image_id(r) == name).cloned()
}

/// An image build: the tag from `t=`, the labels from the Containerfile's `LABEL` lines. Nothing runs.
fn build(state: &mut State, request: &Request) -> Reply {
    let query = request.target.split_once('?').map_or("", |(_, q)| q);
    let tag = query
        .split('&')
        .find_map(|p| p.strip_prefix("t="))
        .map(|t| t.replace("%2F", "/").replace("%3A", ":").replace("%40", "@"));
    let Some(tag) = tag else {
        return reply(400, json!({"message": "no tag"}));
    };
    let mut labels = serde_json::Map::new();
    let text = String::from_utf8_lossy(&request.body);
    for line in text.lines().filter_map(|l| l.strip_prefix("LABEL ")) {
        // `LABEL "key"="value"`, both JSON strings, as the runtime writes them.
        let mut stream = serde_json::Deserializer::from_str(line).into_iter::<Value>();
        let key = stream.next().and_then(Result::ok);
        let rest = line.get(stream.byte_offset()..).unwrap_or("").trim_start_matches('=');
        let value = serde_json::from_str::<Value>(rest).ok();
        if let (Some(Value::String(key)), Some(value)) = (key, value) {
            labels.insert(key, value);
        }
    }
    state.images.insert(tag.clone(), Value::Object(labels));
    let id = image_id(&tag);
    reply(200, json!({"stream": format!("Successfully built {}", &id[7..19])}))
}

fn transcript(state: &State, id: &str, spec: &Value) -> Transcript {
    state.assigned.get(id).cloned().unwrap_or_else(|| {
        spec["Image"]
            .as_str()
            .and_then(|image| state.scripts.get(image))
            .cloned()
            .unwrap_or_default()
    })
}

/// `GET /containers/{id}/archive?path=`: the file kept at that path as a one-entry tar, or 404.
fn archive(state: &State, request: &Request) -> Reply {
    let query = request.target.split_once('?').map_or("", |(_, q)| q);
    let path = query
        .split('&')
        .find_map(|p| p.strip_prefix("path="))
        .map_or_else(String::new, decode);
    let Some(contents) = state.files.get(&path) else {
        return reply(404, json!({"message": "no such file"}));
    };
    let name = path.rsplit('/').next().unwrap_or(&path);
    empty(200).with_raw(tar(name, contents))
}

fn decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = bytes.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok());
        match (bytes[i], hex.and_then(|h| u8::from_str_radix(h, 16).ok())) {
            (b'%', Some(byte)) => {
                out.push(byte);
                i += 3;
            }
            (byte, _) => {
                out.push(byte);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// A one-file ustar archive.
fn tar(name: &str, contents: &[u8]) -> Vec<u8> {
    let mut header = [0u8; 512];
    let field = |header: &mut [u8; 512], at: usize, value: &[u8]| header[at..at + value.len()].copy_from_slice(value);
    field(&mut header, 0, name.as_bytes());
    field(&mut header, 100, b"0000644\0");
    field(&mut header, 108, b"0001750\0");
    field(&mut header, 116, b"0001750\0");
    field(&mut header, 124, format!("{:011o}\0", contents.len()).as_bytes());
    field(&mut header, 136, b"00000000000\0");
    field(&mut header, 148, b"        ");
    header[156] = b'0';
    field(&mut header, 257, b"ustar\x0000");
    let sum: u32 = header.iter().map(|b| u32::from(*b)).sum();
    field(&mut header, 148, format!("{sum:06o}\0 ").as_bytes());
    let mut out = header.to_vec();
    out.extend_from_slice(contents);
    out.resize(out.len().div_ceil(512) * 512 + 1024, 0);
    out
}

fn connect(state: &mut State, network: &str, request: &Request) -> Reply {
    let container = field(request, "Container");
    if !state.networks.contains_key(network) || !state.containers.contains_key(&container) {
        return reply(404, json!({"message": "no such network or container"}));
    }
    state.connected.entry(container).or_default().push(network.to_owned());
    empty(200)
}

fn field(request: &Request, name: &str) -> String {
    request
        .json()
        .and_then(|b| b[name].as_str().map(str::to_owned))
        .unwrap_or_default()
}

fn found(value: Option<Value>) -> Reply {
    match value {
        Some(value) => reply(200, value),
        None => reply(404, json!({"message": "not found"})),
    }
}

fn version(kind: Kind) -> Value {
    match kind {
        Kind::Podman => json!({"Version": "5.4.0", "ApiVersion": "1.41", "Arch": "amd64", "Os": "linux",
            "Components": [{"Name": "Podman Engine", "Version": "5.4.0"}]}),
        Kind::Docker => json!({"Version": "28.0.0", "ApiVersion": "1.41", "Arch": "amd64", "Os": "linux",
            "Components": [{"Name": "Engine", "Version": "28.0.0"}]}),
    }
}

fn security(kind: Kind) -> Value {
    match kind {
        // Podman's compat info leaves rootless out; its own libpod info reports it.
        Kind::Podman => json!(["name=seccomp,profile=default"]),
        Kind::Docker => json!(["name=seccomp,profile=builtin", "name=rootless"]),
    }
}

fn image_id(reference: &str) -> String {
    use sha2::Digest;
    let digest = sha2::Sha256::digest(reference.as_bytes());
    digest.iter().fold(String::from("sha256:"), |mut out, b| {
        use std::fmt::Write as _;
        let _ = write!(out, "{b:02x}");
        out
    })
}

/// What Podman's own API reports: the capability sets the container really has, or null when empty.
fn libpod_inspect(spec: &Value) -> Value {
    let added: Vec<Value> = spec["HostConfig"]["CapAdd"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(|c| json!(format!("CAP_{c}")))
        .collect();
    let caps = if added.is_empty() {
        Value::Null
    } else {
        Value::Array(added)
    };
    json!({"EffectiveCaps": caps, "BoundingCaps": caps})
}

/// What a faithful engine reports for a container created from `spec` (`FakeEngine.inspect` in Kotlin).
fn inspect(kind: Kind, spec: &Value, connected: Option<&Vec<String>>) -> Value {
    let mut host = spec["HostConfig"].clone();
    let network = host["NetworkMode"].as_str().unwrap_or("none").to_owned();
    let podman = kind == Kind::Podman;
    if podman {
        if network != "none" {
            host["NetworkMode"] = json!("bridge");
        }
        host["CapDrop"] = json!(["CAP_CHOWN", "CAP_KILL", "CAP_SETUID"]);
        host["CapAdd"] = json!([]);
    }
    let mut attached: Vec<String> = if network == "none" { Vec::new() } else { vec![network] };
    attached.extend(connected.into_iter().flatten().cloned());
    attached.sort();
    attached.dedup();
    let networks: serde_json::Map<String, Value> = attached
        .iter()
        .enumerate()
        .map(|(index, name)| (name.clone(), json!({"IPAddress": format!("10.89.{index}.2")})))
        .collect();
    let mounts: Vec<Value> = spec["HostConfig"]["Mounts"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|m| json!({"Type": m["Type"], "Destination": m["Target"], "RW": m["ReadOnly"] != json!(true)}))
        .collect();
    json!({"HostConfig": host, "Config": {"User": spec["User"]}, "NetworkSettings": {"Networks": networks}, "Mounts": mounts})
}
