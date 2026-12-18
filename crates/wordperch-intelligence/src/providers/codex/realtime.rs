//! Codex App Server's experimental realtime voice, over its JSON-RPC standard input and output (Kotlin
//! `CodexRealtime`, Codex 0.177.4, `codex-rs/app-server-protocol` v2 `realtime.rs`). App Server keeps the connection
//! to `OpenAI` itself (`transport: websocket`), inside the sandbox, so the device never talks to `OpenAI` and no
//! WebRTC is involved.
//!
//! The thread is ephemeral and read-only, with no tools, no startup context and no model fallback. Handoffs are left
//! to this client, which never makes one, so the voice never starts a Codex turn. The only context is the passage.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use base64::Engine as _;
use serde_json::{Map, Value, json};
use tokio::io::DuplexStream;
use tokio::sync::oneshot;
use wordperch_agents::process::ContainerProcess;

use super::{CodexFailure, CodexProblem, classify};
use crate::providers::lines::{self, Lines};

pub const PREFIX: &str = "thread/realtime/";
pub const RATE: i64 = 24_000;
/// Half a second of speech, the most one call appends.
pub const MAX_CHUNK: usize = 24_000;
/// The longest typed question, in UTF-16 units.
pub const MAX_TEXT: usize = 2_000;
/// The longest line App Server may send, in UTF-16 units.
const MAX_LINE: usize = 1 << 20;

/// The voice's role. The passage arrives separately, as the session's only context.
pub const PROMPT: &str = "You are WordPerch's reading companion, talking with the reader about the passage they chose. \
Answer from that passage only, briefly and in the reader's language. If the passage doesn't say, say so. Never take \
actions, hand off, or claim to have done anything. No greeting or follow-up question unless asked.";

/// The arguments that start App Server in Codex's sandbox: standard input and output only, sign-in from the volume
/// (`CodexRealtimeProcess.arguments`).
pub fn arguments() -> Vec<String> {
    [
        "-c",
        "cli_auth_credentials_store=\"file\"",
        "-c",
        "web_search=\"disabled\"",
        "-c",
        "features.shell_tool=false",
        "app-server",
        "--listen",
        "stdio://",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect()
}

/// What a live voice session reports (`RealtimeEvent`). Audio is 24 kHz 16-bit mono PCM.
#[derive(Clone, PartialEq, Eq)]
pub enum Event {
    /// The session is live and listening for appended audio.
    Started,
    /// What the reader said, as the realtime model transcribed it.
    Heard {
        text: String,
        last: bool,
    },
    /// What the voice is saying.
    Answer {
        text: String,
        last: bool,
    },
    Audio(Vec<u8>),
    /// The session ended: by [`Realtime::stop`], by `OpenAI`, or because App Server exited.
    Closed(Option<String>),
    Failed(CodexProblem, String),
}

impl std::fmt::Debug for Event {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Started => f.write_str("Started"),
            Self::Heard { last, .. } => write!(f, "Heard(final: {last})"),
            Self::Answer { last, .. } => write!(f, "Answer(final: {last})"),
            Self::Audio(pcm) => write!(f, "Audio({} bytes)", pcm.len()),
            Self::Closed(reason) => write!(f, "Closed({reason:?})"),
            Self::Failed(problem, detail) => write!(f, "Failed({problem:?}, {detail})"),
        }
    }
}

/// Where a session's events go. Called from App Server's reading task until the session closes.
pub type EventFn = Arc<dyn Fn(Event) + Send + Sync>;

type Reply = Result<Value, CodexFailure>;

enum Pending {
    /// A call whose caller waits for its result.
    Call(oneshot::Sender<Reply>),
    /// A request whose reply only matters if it is an error, which ends the session.
    Notice,
}

struct Shared {
    process: Arc<ContainerProcess>,
    writing: tokio::sync::Mutex<()>,
    ids: AtomicI64,
    pending: Mutex<HashMap<i64, Pending>>,
    started: Mutex<Option<oneshot::Sender<Result<(), CodexFailure>>>>,
    closed: AtomicBool,
    thread: Mutex<Option<String>>,
    events: EventFn,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// One App Server's realtime session, from [`Realtime::open`] until it closes.
pub struct Realtime {
    shared: Arc<Shared>,
    started: tokio::sync::Mutex<Option<oneshot::Receiver<Result<(), CodexFailure>>>>,
    reply: Duration,
}

impl std::fmt::Debug for Realtime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Realtime")
    }
}

impl Realtime {
    /// Talks to App Server in `process`, reading its standard output from now on. Each call waits `reply` at most.
    pub fn new(process: Arc<ContainerProcess>, events: EventFn, reply: Duration) -> Self {
        let (ready, started) = oneshot::channel();
        let stdout = process.stdout();
        let shared = Arc::new(Shared {
            process,
            writing: tokio::sync::Mutex::new(()),
            ids: AtomicI64::new(0),
            pending: Mutex::default(),
            started: Mutex::new(Some(ready)),
            closed: AtomicBool::new(false),
            thread: Mutex::default(),
            events,
        });
        tokio::spawn(Arc::clone(&shared).read(stdout));
        Self {
            shared,
            started: tokio::sync::Mutex::new(Some(started)),
            reply,
        }
    }

    /// Signs nothing in: the sign-in is already in the volume. Checks it is a ChatGPT account, starts the thread and
    /// the realtime session for `passage` from `title`, and returns once `OpenAI` accepted it.
    pub async fn open(&self, title: &str, passage: &str) -> Result<(), CodexFailure> {
        let info = json!({"clientInfo": {"name": "wordperch", "title": "WordPerch", "version": "2"},
            "capabilities": {"experimentalApi": true}});
        self.call("initialize", info).await?;
        self.shared.send(&json!({"method": "initialized"})).await;
        let account = self.call("account/read", json!({"refreshToken": false})).await?;
        match account
            .as_ref()
            .and_then(|a| a.get("account"))
            .and_then(Value::as_object)
        {
            None => return Err(CodexFailure::new(CodexProblem::SignedOut, "Codex has no sign-in")),
            Some(found) if primitive(found.get("type")).as_deref() == Some("chatgpt") => {}
            Some(_) => return Err(CodexFailure::new(CodexProblem::Account, "Not a ChatGPT sign-in")),
        }
        let thread = self
            .call(
                "thread/start",
                json!({"ephemeral": true, "cwd": "/work", "approvalPolicy": "never", "sandbox": "read-only",
                "allowProviderModelFallback": false, "dynamicTools": [], "useSearchMcp": false,
                "baseInstructions": "No tools. No file access. Talk only about the passage the reader chose."}),
            )
            .await?;
        let id = thread
            .as_ref()
            .and_then(|t| t.get("thread"))
            .and_then(Value::as_object)
            .and_then(|t| primitive(t.get("id")))
            .filter(|id| (1..=128).contains(&wordperch_domain::kotlin::utf16_len(id)))
            .ok_or_else(|| CodexFailure::new(CodexProblem::Failed, "App Server returned no thread"))?;
        *lock(&self.shared.thread) = Some(id.clone());
        let context = format!("The reader is reading {title}. The passage on their screen:\n\n{passage}");
        let start = json!({"threadId": id, "version": "v3", "outputModality": "audio", "includeStartupContext": false,
            "clientManagedHandoffs": true, "delegationAckFiller": false, "flushTranscriptTailOnSessionEnd": false,
            "backendReasoningStatus": false, "prompt": PROMPT,
            "initialItems": [{"role": "developer", "text": context}], "transport": {"type": "websocket"}});
        self.call(&format!("{PREFIX}start"), start).await?;
        let Some(started) = self.started.lock().await.take() else {
            return Err(CodexFailure::new(CodexProblem::Failed, "The voice did not start"));
        };
        match tokio::time::timeout(self.reply, started).await {
            Err(_) => Err(CodexFailure::new(CodexProblem::Timeout, "The voice did not start")),
            Ok(Ok(result)) => result,
            Ok(Err(_)) => Err(CodexFailure::new(CodexProblem::Failed, "The voice did not start")),
        }
    }

    /// Appends the reader's speech: 24 kHz 16-bit mono PCM, 2 to [`MAX_CHUNK`] bytes, an even number. A chunk of any
    /// other size is refused, as Kotlin's `require` refuses it: whether it was taken.
    pub async fn audio(&self, pcm: &[u8]) -> bool {
        if !(2..=MAX_CHUNK).contains(&pcm.len()) || !pcm.len().is_multiple_of(2) {
            return false;
        }
        let Some(id) = self.thread() else { return true };
        let data = base64::engine::general_purpose::STANDARD.encode(pcm);
        let params = json!({"threadId": id, "audio": {"data": data, "sampleRate": RATE, "numChannels": 1,
            "samplesPerChannel": pcm.len() / 2, "itemId": null}});
        self.notice(&format!("{PREFIX}appendAudio"), params).await;
        true
    }

    /// A typed question, as the reader's own turn.
    pub async fn text(&self, question: &str) {
        let Some(id) = self.thread() else { return };
        let question = wordperch_domain::kotlin::take(question, MAX_TEXT);
        let params = json!({"threadId": id, "text": question, "role": "user"});
        self.notice(&format!("{PREFIX}appendText"), params).await;
    }

    /// Ends the realtime session. App Server stays up until its input closes.
    pub async fn stop(&self) {
        let Some(id) = self.thread() else { return };
        if self.shared.closed.load(Ordering::SeqCst) {
            return;
        }
        let _ = self.call(&format!("{PREFIX}stop"), json!({"threadId": id})).await;
    }

    fn thread(&self) -> Option<String> {
        lock(&self.shared.thread).clone()
    }

    /// One request and its result, an object or `None`.
    async fn call(&self, method: &str, params: Value) -> Result<Option<Map<String, Value>>, CodexFailure> {
        let id = self.shared.ids.fetch_add(1, Ordering::SeqCst) + 1;
        let (tx, rx) = oneshot::channel();
        lock(&self.shared.pending).insert(id, Pending::Call(tx));
        self.shared
            .send(&json!({"id": id, "method": method, "params": params}))
            .await;
        let result = tokio::time::timeout(self.reply, rx).await;
        lock(&self.shared.pending).remove(&id);
        match result {
            Err(_) => Err(CodexFailure::new(
                CodexProblem::Timeout,
                format!("App Server did not answer {method}"),
            )),
            Ok(Err(_)) => Err(CodexFailure::new(
                CodexProblem::Failed,
                format!("App Server refused {method}"),
            )),
            Ok(Ok(reply)) => reply.map(|value| match value {
                Value::Object(map) => Some(map),
                _ => None,
            }),
        }
    }

    async fn notice(&self, method: &str, params: Value) {
        let id = self.shared.ids.fetch_add(1, Ordering::SeqCst) + 1;
        lock(&self.shared.pending).insert(id, Pending::Notice);
        self.shared
            .send(&json!({"id": id, "method": method, "params": params}))
            .await;
    }
}

impl Shared {
    async fn send(&self, packet: &Value) {
        let _writing = self.writing.lock().await;
        if self.closed.load(Ordering::SeqCst) {
            return;
        }
        let mut line = packet.to_string();
        line.push('\n');
        if self.process.write(line.as_bytes()).await.is_err() {
            self.fail(CodexFailure::new(CodexProblem::Failed, "App Server stopped"));
        }
    }

    async fn read(self: Arc<Self>, stdout: Option<DuplexStream>) {
        let Some(stdout) = stdout else {
            return self.end(Event::Closed(Some("App Server exited".into())));
        };
        if let Some(stderr) = self.process.stderr() {
            tokio::spawn(lines::all(stderr, 0));
        }
        let mut lines = Lines::bounded(stdout, 4 * MAX_LINE);
        loop {
            match lines.next().await {
                Ok(Some(line)) if wordperch_domain::kotlin::utf16_len(&line) > MAX_LINE => {
                    return self.fail(CodexFailure::new(
                        CodexProblem::Failed,
                        "App Server sent an oversized message",
                    ));
                }
                Ok(Some(line)) => {
                    if let Ok(Value::Object(packet)) = serde_json::from_str::<Value>(&line) {
                        self.receive(&packet);
                    }
                }
                Err(lines::Stop::TooLong) => {
                    return self.fail(CodexFailure::new(
                        CodexProblem::Failed,
                        "App Server sent an oversized message",
                    ));
                }
                Ok(None) | Err(lines::Stop::Broken) => {
                    return self.end(Event::Closed(Some("App Server exited".into())));
                }
            }
        }
    }

    fn receive(&self, packet: &Map<String, Value>) {
        let id = primitive(packet.get("id")).and_then(|id| id.parse::<i64>().ok());
        let method = primitive(packet.get("method"));
        if let (Some(id), None) = (id, &method) {
            return self.answered(id, packet);
        }
        let (Some(method), None) = (method, id) else { return };
        let Some(params) = packet.get("params").and_then(Value::as_object) else {
            return;
        };
        if let Some(thread) = primitive(params.get("threadId"))
            && lock(&self.thread).as_deref() != Some(thread.as_str())
        {
            return;
        }
        let Some(name) = method.strip_prefix(PREFIX) else {
            return;
        };
        match name {
            "started" => {
                if let Some(ready) = lock(&self.started).take() {
                    let _ = ready.send(Ok(()));
                }
                (self.events)(Event::Started);
            }
            "transcript/delta" | "transcript/done" => transcript(name == "transcript/done", params, &self.events),
            "outputAudio/delta" => {
                if let Some(pcm) = audio(params) {
                    (self.events)(Event::Audio(pcm));
                }
            }
            "error" => {
                let message = primitive(params.get("message")).unwrap_or_else(|| "error".into());
                self.fail(classify(&message));
            }
            "closed" => self.end(Event::Closed(primitive(params.get("reason")))),
            _ => {}
        }
    }

    /// A reply to one of this client's requests.
    fn answered(&self, id: i64, packet: &Map<String, Value>) {
        let Some(pending) = lock(&self.pending).remove(&id) else {
            return;
        };
        let error = packet.get("error").and_then(Value::as_object);
        let failure = error.map(|e| classify(&primitive(e.get("message")).unwrap_or_else(|| "refused".into())));
        match (pending, failure) {
            (Pending::Call(reply), None) => {
                let _ = reply.send(Ok(packet.get("result").cloned().unwrap_or_else(|| json!({}))));
            }
            (Pending::Call(reply), Some(failure)) => {
                let _ = reply.send(Err(failure));
            }
            // Kotlin classifies the failure's message again, `PROBLEM: detail`.
            (Pending::Notice, Some(failure)) => self.fail(classify(&failure.to_string())),
            (Pending::Notice, None) => {}
        }
    }

    fn fail(&self, failure: CodexFailure) {
        if let Some(ready) = lock(&self.started).take() {
            let _ = ready.send(Err(failure.clone()));
        }
        self.end(Event::Failed(failure.problem, failure.detail));
    }

    fn end(&self, event: Event) {
        if self.closed.swap(true, Ordering::SeqCst) {
            return;
        }
        let ended = || CodexFailure::new(CodexProblem::Failed, "The voice ended");
        if let Some(ready) = lock(&self.started).take() {
            let _ = ready.send(Err(ended()));
        }
        let pending: Vec<Pending> = lock(&self.pending).drain().map(|(_, p)| p).collect();
        for waiting in pending {
            if let Pending::Call(reply) = waiting {
                let _ = reply.send(Err(ended()));
            }
        }
        (self.events)(event);
    }
}

fn transcript(done: bool, params: &Map<String, Value>, events: &EventFn) {
    let Some(text) = primitive(params.get(if done { "text" } else { "delta" })) else {
        return;
    };
    match primitive(params.get("role")).as_deref() {
        Some("user") => events(Event::Heard { text, last: done }),
        Some("assistant") => events(Event::Answer { text, last: done }),
        _ => {}
    }
}

/// The voice's speech, when it is 24 kHz mono: anything else is dropped rather than played wrongly.
fn audio(params: &Map<String, Value>) -> Option<Vec<u8>> {
    let audio = params.get("audio")?.as_object()?;
    let int = |name: &str| primitive(audio.get(name)).and_then(|v| v.parse::<i64>().ok());
    if int("sampleRate") != Some(RATE) || int("numChannels") != Some(1) {
        return None;
    }
    let data = primitive(audio.get("data"))?;
    let pcm = decode(&data)?;
    (!pcm.is_empty() && pcm.len() <= MAX_LINE).then_some(pcm)
}

/// Java's basic Base64 decoder: the standard alphabet, padding optional.
fn decode(data: &str) -> Option<Vec<u8>> {
    use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};
    const JAVA: GeneralPurpose = GeneralPurpose::new(
        &base64::alphabet::STANDARD,
        GeneralPurposeConfig::new()
            .with_decode_padding_mode(DecodePaddingMode::Indifferent)
            .with_decode_allow_trailing_bits(true),
    );
    JAVA.decode(data).ok()
}

/// `(this as? JsonPrimitive)?.contentOrNull`: a string, number or boolean as its text; null or anything else `None`.
pub fn primitive(value: Option<&Value>) -> Option<String> {
    match value? {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        Value::Null | Value::Array(_) | Value::Object(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn primitives_read_as_kotlin_reads_them() {
        assert_eq!(primitive(Some(&json!("a"))), Some("a".into()));
        assert_eq!(primitive(Some(&json!(5))), Some("5".into()));
        assert_eq!(primitive(Some(&json!(true))), Some("true".into()));
        assert_eq!(primitive(Some(&json!(null))), None);
        assert_eq!(primitive(Some(&json!({}))), None);
        assert_eq!(decode("AAE"), Some(vec![0, 1]));
        assert_eq!(decode("AAE="), Some(vec![0, 1]));
        assert_eq!(decode("A A="), None);
    }

    #[test]
    fn app_server_starts_with_stdio_only() {
        assert_eq!(arguments().last().map(String::as_str), Some("stdio://"));
        assert!(PROMPT.starts_with("You are WordPerch's reading companion"));
    }
}
