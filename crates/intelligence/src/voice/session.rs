use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};

use serde_json::json;
use tokio::sync::{mpsc, watch};
use wordperch_harness_api::{Outcome, Output};
use wordperch_store::Error;

use super::{MODEL, SIGNED_OUT, parse, string};
use crate::gate::{self, Record, Usage};
use crate::providers::codex::VoiceSession;
use crate::providers::{Failure, Problem};
use crate::tasks::model::{Sent, Status, StepKind, TaskKind, TaskProvider};
use crate::tasks::store::{Handle, Start};
pub use wordperch_intelligence_api::voice::session::{INTERNAL, NORMAL, POLICY};
pub use wordperch_intelligence_api::voice::session::{Incoming, Limits, Outgoing, Wire};

const MAX_TEXT: usize = 2_000;
const DROPPED: &str = "ChatGPT's voice stopped. Tap Reconnect to try again.";
const NOT_STARTED: &str = "ChatGPT's voice can't start on this server right now. Try again later.";
const LIMIT: &str = "You've reached your AI limit for now.";

pub async fn deny(socket: &impl Wire, code: &str, words: &str) {
    socket
        .text(&json!({"type": "denied", "code": code, "reason": words}))
        .await;
    socket.send(Outgoing::Close(POLICY, code.to_owned())).await;
}

pub type Talk = wordperch_intelligence_api::voice::session::Talk<wordperch_store::Sqlite, crate::Intelligence>;

static ORIGIN: LazyLock<Instant> = LazyLock::new(Instant::now);

fn now() -> i64 {
    i64::try_from(ORIGIN.elapsed().as_secs()).unwrap_or(i64::MAX)
}

pub async fn talk<C: crate::Config>(talk: Talk, socket: &mut impl Wire) {
    let Some(receipt) = receipt::<C>(&talk, socket).await else {
        return;
    };
    let started = Instant::now();
    let opened = talk.provider.voice(&talk.reader, &talk.title, &talk.passage).await;
    let (session, mut events) = match opened {
        Ok(opened) => opened,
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
        newest: 0,
        stopped: 0,
        spoken: talk.spoken,
        limits: talk.limits,
        signed_out: false,
    };
    socket.text(&json!({"type": "connected"})).await;
    handle.step(StepKind::Listening, "Listening", None);
    let ending = live.run(&session, socket, &mut events).await;
    if live.signed_out {
        talk.provider.signed_out(&talk.reader).await;
    }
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

async fn receipt<C: crate::Config>(talk: &Talk, socket: &impl Wire) -> Option<String> {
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

async fn refused(talk: &Talk, socket: &impl Wire, receipt: &str, failure: &Failure) {
    let signed_out = matches!(failure.problem, Problem::SignedOut | Problem::Account);
    let (reader, now) = (talk.reader.as_str(), wordperch_store::now());
    drop(talk.tasks.store().write(|tx| {
        if signed_out {
            gate::refuse(tx, reader, receipt, now)
        } else {
            gate::withdraw(tx, reader, receipt)
        }
    }));
    if signed_out {
        deny(socket, "signed_out", SIGNED_OUT).await;
    } else {
        deny(socket, "codex_voice_unavailable", NOT_STARTED).await;
    }
}

fn settle(talk: &Talk, receipt: &str) {
    let (reader, now) = (talk.reader.as_str(), wordperch_store::now());
    drop(
        talk.tasks
            .store()
            .write(|tx| gate::report(tx, reader, receipt, Some(("completed", now)), &Usage::default())),
    );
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
    newest: u32,
    stopped: u32,
    spoken: bool,
    limits: Limits,
    signed_out: bool,
}

enum Next {
    Frame(Option<Incoming>),
    Told(Option<Output>),
    Stopped,
    Waited,
}

impl Live {
    async fn run(
        &mut self,
        session: &VoiceSession,
        socket: &mut impl Wire,
        events: &mut mpsc::Receiver<Output>,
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
                frame = socket.recv() => Next::Frame(frame),
                output = events.recv() => Next::Told(output),
                () = stopped(&mut stop) => Next::Stopped,
                () = tokio::time::sleep(Duration::from_secs(wait.max(1).unsigned_abs())) => Next::Waited,
            };
            let ending = match next {
                Next::Frame(None) => Some("closed"),
                Next::Frame(Some(Incoming::Binary(pcm))) if self.listening_until > 0 => {
                    session.audio(pcm).await;
                    None
                }
                Next::Frame(Some(Incoming::Binary(_))) => None,
                Next::Frame(Some(Incoming::Text(text))) => self.message(session, &text, &mut idle_until).await,
                Next::Told(Some(output)) => self.forward(socket, output).await,
                Next::Told(None) => dropped(socket, "codex_voice_dropped", DROPPED).await,
                Next::Stopped => Some("stopped"),
                Next::Waited => self.waited(socket, idle_until, end_at).await,
            };
            if let Some(ending) = ending {
                return ending;
            }
        }
    }

    async fn waited(&mut self, socket: &mut impl Wire, idle_until: i64, end_at: i64) -> Option<&'static str> {
        let at = now();
        if at >= end_at {
            return Some("time_limit");
        }
        if at >= idle_until {
            return Some("idle");
        }
        if (1..=at).contains(&self.listening_until) {
            self.listening_until = 0;
            socket.text(&json!({"type": "heard", "text": "", "final": true})).await;
        }
        None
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
                    let question = wordperch_core::utf16::take(question, MAX_TEXT);
                    session.text(question.into_owned()).await;
                }
            }
            Some("cancel") => {
                self.listening_until = 0;
                self.muted = true;
                self.stopped = self.newest;
                session.interrupt().await;
            }
            Some("replies") => self.spoken = string(&message, "mode").as_deref() != Some("text"),
            Some("end") => return Some("ended"),
            _ => {}
        }
        None
    }

    fn wanted(&mut self, answer: u32) -> bool {
        self.newest = self.newest.max(answer);
        if self.muted {
            self.stopped = self.newest;
        }
        answer > self.stopped
    }

    async fn forward(&mut self, socket: &impl Wire, output: Output) -> Option<&'static str> {
        match output {
            Output::Heard { text, last, .. } => {
                self.task.step(StepKind::Listening, "Listening", None);
                if last {
                    self.listening_until = 0;
                }
                socket
                    .text(&json!({"type": "heard", "text": text, "final": last}))
                    .await;
            }
            Output::Answer { answer, text, last } => {
                if self.wanted(answer) {
                    self.task.step(StepKind::Speaking, "Answering", None);
                    socket
                        .text(&json!({"type": "answer", "text": text, "final": last}))
                        .await;
                }
            }
            Output::Audio { answer, pcm } => {
                if self.wanted(answer) && self.spoken {
                    socket.send(Outgoing::Binary(pcm)).await;
                }
            }
            Output::Ended(Outcome::Failed(failure)) if failure.problem == wordperch_harness_api::Problem::SignedOut => {
                self.signed_out = true;
                return dropped(socket, "signed_out", SIGNED_OUT).await;
            }
            Output::Ended(_) => return dropped(socket, "codex_voice_dropped", DROPPED).await,
            Output::Write(_)
            | Output::CloseInput
            | Output::Started(_)
            | Output::Reference(_)
            | Output::Reasoning { .. }
            | Output::Proposed { .. }
            | Output::ToolCall { .. }
            | Output::Usage(_)
            | Output::Account(_)
            | Output::Models(_) => {}
        }
        None
    }
}

async fn dropped(socket: &impl Wire, code: &str, words: &str) -> Option<&'static str> {
    socket
        .text(&json!({"type": "dropped", "code": code, "reason": words}))
        .await;
    Some("dropped")
}

async fn stopped(stop: &mut watch::Receiver<bool>) {
    if stop.wait_for(|stopped| *stopped).await.is_err() {
        std::future::pending::<()>().await;
    }
}
