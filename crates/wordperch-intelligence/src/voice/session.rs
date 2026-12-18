//! One reader's live session, from its passage to its end (Kotlin `VoiceSocket`), over a socket the caller runs.
//!
//! - `{"type":"listen"}` opens one listening window. Only then is the reader's speech, binary frames of 24 kHz 16-bit
//!   mono PCM, passed on; the window closes when their words are heard in full, on `cancel`, or after
//!   [`Limits::listen`] seconds. Speech outside a window is dropped here.
//! - `text`, `cancel`, `replies` and `end` do what they say. The session sends `connected`, `heard`, `answer`, the
//!   voice's speech as binary frames while replies are spoken, then `dropped` with a reason, and `ended`.
//!
//! Times are whole seconds, as Kotlin's `System.nanoTime() / 1e9`.

use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};

use serde_json::json;
use tokio::sync::{mpsc, watch};
use wordperch_accounts::Error;

use super::{MODEL, SIGNED_OUT, parse, string};
use crate::gate::{self, Record, Usage};
use crate::providers::codex::realtime::{Event, EventFn, MAX_TEXT};
use crate::providers::codex::{CodexProblem, CodexProvider, VoiceSession};
use crate::providers::{Failure, Problem};
use crate::tasks::model::{Sent, Status, StepKind, TaskKind, TaskProvider};
use crate::tasks::store::{Handle, Start, Tasks};

const DROPPED: &str = "ChatGPT's voice stopped. Tap Reconnect to try again.";
const NOT_STARTED: &str = "ChatGPT's voice can't start on this server right now. Try again later.";
const LIMIT: &str = "You've reached your AI limit for now.";
/// Kotlin's close codes: `VIOLATED_POLICY`, `NORMAL` and, for a failure of the server's own, `INTERNAL_ERROR`.
pub const POLICY: u16 = 1008;
pub const NORMAL: u16 = 1000;
pub const INTERNAL: u16 = 1011;

/// A frame from the reader's device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Incoming {
    Text(String),
    Binary(Vec<u8>),
}

/// A frame to the reader's device. After [`Outgoing::Close`] the socket sends nothing more.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outgoing {
    Text(String),
    Binary(Vec<u8>),
    Close(u16, String),
}

/// The reader's side of the session. `incoming` ends when the device closed or the connection failed.
#[derive(Debug)]
pub struct Socket {
    pub incoming: mpsc::Receiver<Incoming>,
    pub outgoing: mpsc::Sender<Outgoing>,
}

impl Socket {
    async fn send(&self, frame: Outgoing) {
        let _ = self.outgoing.send(frame).await;
    }

    async fn text(&self, value: &serde_json::Value) {
        self.send(Outgoing::Text(value.to_string())).await;
    }
}

/// Refuses the session: the reason, then the socket closes with the code (`deny`).
pub async fn deny(socket: &Socket, code: &str, words: &str) {
    socket
        .text(&json!({"type": "denied", "code": code, "reason": words}))
        .await;
    socket.send(Outgoing::Close(POLICY, code.to_owned())).await;
}

/// The longest one session lasts, the longest it waits for the reader to speak or type, and the longest one listening
/// window stays open without the reader finishing a sentence, in seconds (`CodexVoice`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub max: i64,
    pub idle: i64,
    pub listen: i64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max: 15 * 60,
            idle: 3 * 60,
            listen: 30,
        }
    }
}

/// What a session talks about, once its passage passed the fence.
#[derive(Debug)]
pub struct Talk {
    pub tasks: Arc<Tasks>,
    pub provider: CodexProvider,
    pub reader: String,
    pub book: String,
    pub title: String,
    pub passage: String,
    pub spoken: bool,
    pub limits: Limits,
}

static ORIGIN: LazyLock<Instant> = LazyLock::new(Instant::now);

fn now() -> i64 {
    i64::try_from(ORIGIN.elapsed().as_secs()).unwrap_or(i64::MAX)
}

/// Runs the session: the receipt, the voice, the task, the conversation until it ends, and its end.
pub async fn talk(talk: Talk, socket: &mut Socket) {
    let Some(receipt) = receipt(&talk, socket).await else {
        return;
    };
    let started = Instant::now();
    let (sender, mut events) = mpsc::channel(512);
    let events_fn: EventFn = Arc::new(move |event| {
        let _ = sender.try_send(event);
    });
    let session = match talk
        .provider
        .voice(&talk.reader, &talk.title, &talk.passage, events_fn)
        .await
    {
        Ok(session) => session,
        Err(failure) => return refused(&talk, socket, &receipt, &failure).await,
    };
    let Some(handle) = start_task(&talk) else {
        session.close().await;
        settle(&talk, &receipt);
        return socket.send(Outgoing::Close(INTERNAL, String::new())).await;
    };
    let mut live = Live {
        task: Arc::clone(&handle),
        listening_until: 0,
        muted: false,
        spoken: talk.spoken,
        limits: talk.limits,
    };
    socket.text(&json!({"type": "connected"})).await;
    handle.step(StepKind::Listening, "Listening", None);
    let ending = live.run(&session, socket, &mut events).await;
    session.close().await;
    settle(&talk, &receipt);
    match ending {
        "stopped" => handle.end(Status::Stopped, None),
        "dropped" => handle.end(Status::Failed, Some("codex_voice_dropped")),
        _ => handle.end(Status::Done, None),
    }
    let seconds = started.elapsed().as_secs();
    socket
        .text(&json!({"type": "ended", "reason": ending, "seconds": seconds}))
        .await;
    socket.send(Outgoing::Close(NORMAL, "ended".into())).await;
}

/// The receipt, written just before the voice starts (`LedgerReceipt.sending`): `None` once the session was refused.
async fn receipt(talk: &Talk, socket: &Socket) -> Option<String> {
    let Ok(id) = wordperch_accounts::uuid() else {
        socket.send(Outgoing::Close(INTERNAL, String::new())).await;
        return None;
    };
    let record = Record {
        reader: &talk.reader,
        book: &talk.book,
        task: "voice",
        model: MODEL,
        id: &id,
        destination: "codex",
        provider: Some("codex"),
        charge: "allowance",
        compares: None,
        free_terms: false,
    };
    match talk
        .tasks
        .store()
        .write(|tx| gate::record(tx, &record, wordperch_accounts::now()))
    {
        Ok(_) => Some(id),
        Err(Error::Failure(code)) => {
            deny(socket, code, LIMIT).await;
            None
        }
        Err(_) => {
            socket.send(Outgoing::Close(INTERNAL, String::new())).await;
            None
        }
    }
}

/// The voice did not start: a refused sign-in is the provider's refusal, anything else was never sent.
async fn refused(talk: &Talk, socket: &Socket, receipt: &str, failure: &Failure) {
    let signed_out = matches!(failure.problem, Problem::SignedOut | Problem::Account);
    let (reader, now) = (talk.reader.as_str(), wordperch_accounts::now());
    let _ = talk.tasks.store().write(|tx| {
        if signed_out {
            gate::refuse(tx, reader, receipt, now)
        } else {
            gate::withdraw(tx, reader, receipt)
        }
    });
    if signed_out {
        deny(socket, "signed_out", SIGNED_OUT).await;
    } else {
        deny(socket, "codex_voice_unavailable", NOT_STARTED).await;
    }
}

/// The receipt ends as a finished session on the reader's plan.
fn settle(talk: &Talk, receipt: &str) {
    let (reader, now) = (talk.reader.as_str(), wordperch_accounts::now());
    let _ = talk
        .tasks
        .store()
        .write(|tx| gate::report(tx, reader, receipt, Some(("completed", now)), &Usage::default()));
}

/// The session as an AI task (#212): Activity shows it while it runs, and its Stop ends the session.
fn start_task(talk: &Talk) -> Option<Arc<Handle>> {
    let mut start = Start::new(
        Some(talk.reader.clone()),
        wordperch_accounts::uuid().ok()?,
        TaskKind::Talk,
        "Talk",
    );
    start.book = Some(talk.book.clone());
    start.book_title = Some(talk.title.clone());
    start.provider = Some(TaskProvider {
        id: "account:codex".into(),
        label: MODEL.into(),
        monogram: "CG".into(),
        account: Some("your plan".into()),
        model: Some(MODEL.into()),
        via: None,
        free: false,
    });
    let handle = talk.tasks.start(start).ok()?;
    handle.set_running(true);
    handle.sent(Sent {
        passages: 1,
        notes: 0,
        destination: "OpenAI".into(),
    });
    Some(handle)
}

/// The reader's choices while the session runs.
struct Live {
    task: Arc<Handle>,
    listening_until: i64,
    muted: bool,
    spoken: bool,
    limits: Limits,
}

/// What ended the wait for the next thing to happen.
enum Next {
    Frame(Option<Incoming>),
    Event(Event),
    Stopped,
    Waited,
}

impl Live {
    /// Until the session ends: why it did.
    async fn run(
        &mut self,
        session: &VoiceSession,
        socket: &mut Socket,
        events: &mut mpsc::Receiver<Event>,
    ) -> &'static str {
        let mut stop = self.task.stop_signal();
        let mut idle_until = now() + self.limits.idle;
        let end_at = now() + self.limits.max;
        loop {
            let listening = if self.listening_until > 0 {
                self.listening_until
            } else {
                i64::MAX
            };
            let wait = idle_until.min(end_at).min(listening) - now();
            let next = tokio::select! {
                biased;
                frame = socket.incoming.recv() => Next::Frame(frame),
                Some(event) = events.recv() => Next::Event(event),
                () = stopped(&mut stop) => Next::Stopped,
                () = tokio::time::sleep(Duration::from_secs(wait.max(1).unsigned_abs())) => Next::Waited,
            };
            match next {
                Next::Frame(None) => return "closed",
                Next::Frame(Some(Incoming::Binary(pcm))) => {
                    if self.listening_until > 0 {
                        let _ = session.audio(&pcm).await;
                    }
                }
                Next::Frame(Some(Incoming::Text(text))) => {
                    if let Some(ending) = self.message(session, &text, &mut idle_until).await {
                        return ending;
                    }
                }
                Next::Event(event) => {
                    if let Some(ending) = self.forward(socket, event).await {
                        return ending;
                    }
                }
                Next::Stopped => return "stopped",
                Next::Waited => {
                    let at = now();
                    if at >= end_at {
                        return "time_limit";
                    }
                    if at >= idle_until {
                        return "idle";
                    }
                    if (1..=at).contains(&self.listening_until) {
                        self.listening_until = 0;
                        socket.text(&json!({"type": "heard", "text": "", "final": true})).await;
                    }
                }
            }
        }
    }

    /// One of the reader's messages; `end` ends the session.
    async fn message(&mut self, session: &VoiceSession, text: &str, idle_until: &mut i64) -> Option<&'static str> {
        let message = parse(text)?;
        match string(&message, "type").as_deref() {
            Some("listen") => {
                self.listening_until = now() + self.limits.listen;
                self.muted = false;
                *idle_until = now() + self.limits.idle;
            }
            Some("text") => {
                let question = string(&message, "text")?;
                let question = wordperch_domain::kotlin::trim(&question);
                if !question.is_empty() {
                    self.muted = false;
                    self.listening_until = 0;
                    *idle_until = now() + self.limits.idle;
                    session.text(&wordperch_domain::kotlin::take(question, MAX_TEXT)).await;
                }
            }
            Some("cancel") => {
                self.listening_until = 0;
                self.muted = true;
            }
            Some("replies") => self.spoken = string(&message, "mode").as_deref() != Some("text"),
            Some("end") => return Some("ended"),
            _ => {}
        }
        None
    }

    /// Passes one event on as the reader's choices allow; why the session ends, or `None` to go on.
    async fn forward(&mut self, socket: &Socket, event: Event) -> Option<&'static str> {
        match event {
            Event::Heard { text, last } => {
                self.task.step(StepKind::Listening, "Listening", None);
                if last {
                    self.listening_until = 0;
                }
                socket
                    .text(&json!({"type": "heard", "text": text, "final": last}))
                    .await;
            }
            Event::Answer { text, last } => {
                if !self.muted {
                    self.task.step(StepKind::Speaking, "Answering", None);
                    socket
                        .text(&json!({"type": "answer", "text": text, "final": last}))
                        .await;
                }
            }
            Event::Audio(pcm) => {
                if self.spoken && !self.muted {
                    socket.send(Outgoing::Binary(pcm)).await;
                }
            }
            Event::Failed(problem, _) => {
                let signed_out = problem == CodexProblem::SignedOut;
                let (code, words) = if signed_out {
                    ("signed_out", SIGNED_OUT)
                } else {
                    ("codex_voice_dropped", DROPPED)
                };
                socket
                    .text(&json!({"type": "dropped", "code": code, "reason": words}))
                    .await;
                return Some("dropped");
            }
            Event::Closed(_) => {
                socket
                    .text(&json!({"type": "dropped", "code": "codex_voice_dropped", "reason": DROPPED}))
                    .await;
                return Some("dropped");
            }
            Event::Started => {}
        }
        None
    }
}

/// Resolves once Stop is asked for; never when the task is gone.
async fn stopped(stop: &mut watch::Receiver<bool>) {
    if stop.wait_for(|stopped| *stopped).await.is_err() {
        std::future::pending::<()>().await;
    }
}
