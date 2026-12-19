use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};

use serde_json::json;
use tokio::sync::{mpsc, watch};
use wordperch_store::Error;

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
pub const POLICY: u16 = 1008;
pub const NORMAL: u16 = 1000;
pub const INTERNAL: u16 = 1011;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Incoming {
    Text(String),
    Binary(Vec<u8>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outgoing {
    Text(String),
    Binary(Vec<u8>),
    Close(u16, String),
}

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

pub async fn deny(socket: &Socket, code: &str, words: &str) {
    socket
        .text(&json!({"type": "denied", "code": code, "reason": words}))
        .await;
    socket.send(Outgoing::Close(POLICY, code.to_owned())).await;
}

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

pub async fn talk<C: crate::Config>(talk: Talk, socket: &mut Socket) {
    let Some(receipt) = receipt::<C>(&talk, socket).await else {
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

async fn receipt<C: crate::Config>(talk: &Talk, socket: &Socket) -> Option<String> {
    let Ok(id) = wordperch_store::uuid() else {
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
        .write(|tx| gate::record::<C>(tx, &record, wordperch_store::now()))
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

async fn refused(talk: &Talk, socket: &Socket, receipt: &str, failure: &Failure) {
    let signed_out = matches!(failure.problem, Problem::SignedOut | Problem::Account);
    let (reader, now) = (talk.reader.as_str(), wordperch_store::now());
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

fn settle(talk: &Talk, receipt: &str) {
    let (reader, now) = (talk.reader.as_str(), wordperch_store::now());
    let _ = talk
        .tasks
        .store()
        .write(|tx| gate::report(tx, reader, receipt, Some(("completed", now)), &Usage::default()));
}

fn start_task(talk: &Talk) -> Option<Arc<Handle>> {
    let mut start = Start::new(
        Some(talk.reader.clone()),
        wordperch_store::uuid().ok()?,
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

struct Live {
    task: Arc<Handle>,
    listening_until: i64,
    muted: bool,
    spoken: bool,
    limits: Limits,
}

enum Next {
    Frame(Option<Incoming>),
    Event(Event),
    Stopped,
    Waited,
}

impl Live {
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
                let question = wordperch_core::utf16::trim(&question);
                if !question.is_empty() {
                    self.muted = false;
                    self.listening_until = 0;
                    *idle_until = now() + self.limits.idle;
                    session.text(&wordperch_core::utf16::take(question, MAX_TEXT)).await;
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

async fn stopped(stop: &mut watch::Receiver<bool>) {
    if stop.wait_for(|stopped| *stopped).await.is_err() {
        std::future::pending::<()>().await;
    }
}
