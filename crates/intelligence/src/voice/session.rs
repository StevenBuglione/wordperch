use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tokio::sync::{mpsc, watch};
use wordperch_harness_api::{ACTIONS, Conversation, Failure, Input, Outcome, Output, Problem};
use wordperch_store::Error;
use wordperch_voice_api::{About, Payer, Talking};

use acting::Acting;
use answers::{Answers, Questions};
use calls::Asked;
use microphone::Microphone;

use super::{context, instructions, parse, string};
use crate::gate::{self, Record, Usage};
use crate::tasks::model::{Sent, Status, StepKind, TaskKind, TaskProvider};
use crate::tasks::store::{Handle, Start};
pub use wordperch_intelligence_api::voice::session::{INTERNAL, NORMAL, POLICY};
pub use wordperch_intelligence_api::voice::session::{Incoming, Limits, Outgoing, Reading, Wire};

mod acting;
mod answers;
mod calls;
mod frames;
mod kept;
mod microphone;

const MAX_TEXT: usize = 2_000;
const PAUSE: usize = 24_000;
const PAUSES: usize = 2;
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

fn conversation(talk: &Talk, offered: Vec<String>) -> Conversation {
    let voices = &talk.agent.abilities().voices;
    Conversation {
        instructions: instructions(&offered, talk.agent.abilities().hands_off),
        context: context(&talk.title, &talk.passage),
        language: talk.language.clone(),
        model: None,
        voice: talk
            .voice
            .clone()
            .filter(|id| voices.iter().any(|voice| voice.id == *id)),
        offer: None,
        actions: offered,
    }
}

fn offered(talk: &Talk) -> Vec<String> {
    if talk.agent.abilities().hands_off {
        return Vec::new();
    }
    let able = &talk.agent.abilities().actions;
    let known = able.iter().filter(|action| ACTIONS.contains(&action.as_str()));
    known
        .filter(|action| talk.actions.contains(action) && (talk.reading.tracked || *action == "bookmark"))
        .cloned()
        .collect()
}

pub async fn talk<C: crate::Config>(talk: Talk, socket: &mut impl Wire) {
    let Some(receipt) = receipt::<C>(&talk, socket).await else {
        return;
    };
    let started = Instant::now();
    let actions = offered(&talk);
    let (hands, mut calls) = calls::hands(&talk.book);
    let seat = talk.reading.tracked.then(|| talk.floor.take(&talk.reader, hands));
    let opened = talk
        .agent
        .open_in(&talk.reader, &talk.book, conversation(&talk, actions.clone()))
        .await;
    let mut talking = match opened {
        Ok(opened) => opened,
        Err(failure) => return refused(&talk, socket, &receipt, &failure).await,
    };
    let Some(handle) = start_task(&talk) else {
        talking.close().await;
        settle(&talk, &receipt);
        return socket.send(Outgoing::Close(INTERNAL, String::new())).await;
    };
    let about = talk.agent.about();
    let mut live = Live {
        about,
        typed: talk.agent.abilities().typed,
        task: Arc::clone(&handle),
        actions: Acting::new::<C>(&talk, handle.id(), actions),
        microphone: Microphone::new(talk.live, talk.agent.abilities().interrupts),
        questions: Questions::default(),
        answers: Answers::default(),
        numbered: talk.numbered,
        spoken: talk.spoken,
        limits: talk.limits,
    };
    socket.text(&live.connected()).await;
    handle.step(StepKind::Listening, "Listening", None);
    let ending = live.run::<C>(talking.as_mut(), socket, &mut calls).await;
    drop(seat);
    talking.close().await;
    settle(&talk, &receipt);
    match ending {
        "stopped" => handle.end(Status::Stopped, None),
        "dropped" => handle.end(Status::Failed, Some(about.codes.dropped)),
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
    let about = talk.agent.about();
    let record = Record {
        reader: &talk.reader,
        book: Some(&talk.book),
        task: "voice",
        model: &about.label,
        id: &id,
        destination: &about.route,
        provider: Some(&about.route),
        charge: match about.payer {
            Payer::Reader => "allowance",
            Payer::Nobody | Payer::Owner => "none",
        },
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
    let about = talk.agent.about();
    let account = matches!(failure.problem, Problem::SignedOut | Problem::Account);
    let sign_in = about.sign_in.as_deref().filter(|_| account);
    let (reader, now) = (talk.reader.as_str(), wordperch_store::now());
    drop(talk.tasks.store().write(|tx| {
        if sign_in.is_some() {
            gate::refuse(tx, reader, receipt, now)
        } else {
            gate::withdraw(tx, reader, receipt)
        }
    }));
    match sign_in {
        Some(words) => deny(socket, "signed_out", words).await,
        None => deny(socket, about.codes.unavailable, &unstarted(about, failure)).await,
    }
}

fn unstarted(about: &About, failure: &Failure) -> String {
    let said = failure
        .detail
        .as_deref()
        .filter(|_| failure.problem == Problem::Unsupported);
    let said = said.and_then(|detail| detail.split(" (").next());
    said.map_or_else(|| about.not_started(), |said| format!("{} {said}.", about.name))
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
    let about = talk.agent.about();
    start.provider = Some(TaskProvider {
        id: about.provider.clone(),
        label: about.label.clone(),
        monogram: about.monogram.clone(),
        account: about.account.clone(),
        model: Some(about.label.clone()),
        via: None,
        free: false,
    });
    let handle = talk.tasks.start(start).ok()?;
    handle.set_running(true);
    handle.sent(Sent {
        passages: 1,
        notes: 0,
        destination: about.destination.clone(),
    });
    Some(handle)
}

struct Live<'a> {
    about: &'a About,
    typed: bool,
    task: Arc<Handle>,
    actions: Acting<'a>,
    microphone: Microphone,
    questions: Questions,
    answers: Answers,
    numbered: bool,
    spoken: bool,
    limits: Limits,
}

enum Next {
    Frame(Option<Incoming>),
    Told(Option<Output>),
    Called(Asked),
    Stopped,
    Waited,
}

async fn finish_words(talking: &mut dyn Talking) {
    for _ in 0..PAUSES {
        talking.say(Input::Audio(vec![0; PAUSE])).await;
    }
}

impl Live<'_> {
    fn connected(&self) -> Value {
        let mut connected = json!({"type": "connected"});
        if self.numbered {
            connected = json!({"type": "connected", "numbered": true, "actions": self.actions.gate.offered()});
        }
        if self.microphone.live()
            && let Some(fields) = connected.as_object_mut()
        {
            fields.insert("live".to_owned(), true.into());
        }
        connected
    }

    async fn run<C: crate::Config>(
        &mut self,
        talking: &mut dyn Talking,
        socket: &mut impl Wire,
        calls: &mut mpsc::Receiver<Asked>,
    ) -> &'static str {
        let mut stop = self.task.stop_signal();
        let mut idle_until = now() + self.limits.idle;
        let end_at = now() + self.limits.max;
        loop {
            let wait = idle_until.min(end_at).min(self.microphone.closes_at()) - now();
            let next = tokio::select! {
                biased;
                frame = socket.recv() => Next::Frame(frame),
                output = talking.heard() => Next::Told(output),
                Some(asked) = calls.recv() => Next::Called(asked),
                () = stopped(&mut stop) => Next::Stopped,
                () = tokio::time::sleep(Duration::from_secs(wait.max(1).unsigned_abs())) => Next::Waited,
            };
            let ending = match next {
                Next::Frame(None) => Some("closed"),
                Next::Frame(Some(Incoming::Binary(pcm))) if self.microphone.hears() => {
                    talking.say(Input::Audio(pcm)).await;
                    None
                }
                Next::Frame(Some(Incoming::Binary(_))) => None,
                Next::Frame(Some(Incoming::Text(text))) => {
                    self.message::<C>(talking, socket, &text, &mut idle_until).await
                }
                Next::Told(Some(output)) => {
                    idle_until = self.patience(&output, idle_until);
                    self.forward::<C>(socket, output).await
                }
                Next::Called(asked) => {
                    idle_until = now() + self.limits.idle;
                    self.act::<C>(socket, asked).await
                }
                Next::Told(None) => self.dropped(socket).await,
                Next::Stopped => Some("stopped"),
                Next::Waited => self.waited(socket, idle_until, end_at).await,
            };
            if let Some(ending) = ending {
                return ending;
            }
        }
    }

    fn patience(&self, output: &Output, idle_until: i64) -> i64 {
        if self.microphone.live() && conversing(output) {
            now() + self.limits.idle
        } else {
            idle_until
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
        if self.microphone.expired(at) {
            self.microphone.close();
            socket.text(&json!({"type": "heard", "text": "", "final": true})).await;
        }
        None
    }

    async fn message<C: crate::Config>(
        &mut self,
        talking: &mut dyn Talking,
        socket: &impl Wire,
        text: &str,
        idle_until: &mut i64,
    ) -> Option<&'static str> {
        let message = parse(text)?;
        match string(&message, "type").as_deref() {
            Some("listen") => {
                self.microphone.open(now() + self.limits.listen);
                if !self.microphone.live() {
                    self.answers.ask();
                }
                *idle_until = now() + self.limits.idle;
            }
            Some("text") if self.typed => {
                let question = string(&message, "text")?;
                let question = wordperch_core::utf16::trim(&question);
                if !question.is_empty() {
                    self.answers.ask();
                    self.microphone.finish();
                    *idle_until = now() + self.limits.idle;
                    let question = wordperch_core::utf16::take(question, MAX_TEXT);
                    self.actions.wrote(&question);
                    talking.say(Input::Text(question.into_owned())).await;
                }
            }
            Some("mute") if self.microphone.live() => {
                *idle_until = now() + self.limits.idle;
                if self.microphone.hears() {
                    finish_words(talking).await;
                }
                self.microphone.close();
            }
            Some("cancel") => {
                self.microphone.finish();
                let answer = self.answers.stop();
                self.actions.gate.stopped();
                if self.numbered {
                    socket.text(&json!({"type": "stopped", "answer": answer})).await;
                }
                talking.say(Input::Interrupt).await;
            }
            Some("replies") => self.spoken = string(&message, "mode").as_deref() != Some("text"),
            Some("end") => return Some("ended"),
            _ => {
                for frame in self.actions.told::<C>(&message) {
                    socket.text(&frame).await;
                }
            }
        }
        None
    }

    async fn tell(&self, socket: &impl Wire, mut frame: Value, answer: u32) {
        if let Some(fields) = frame.as_object_mut().filter(|_| self.numbered) {
            fields.insert("answer".to_owned(), answer.into());
        }
        socket.text(&frame).await;
    }

    async fn forward<C: crate::Config>(&mut self, socket: &impl Wire, output: Output) -> Option<&'static str> {
        match output {
            Output::Heard { turn, text, last } => {
                let answered = self.actions.heard::<C>(turn, &text, last);
                self.task.step(StepKind::Listening, "Listening", None);
                if last && self.questions.ends(turn) {
                    self.microphone.finish();
                }
                self.heard(socket, turn, &text, last).await;
                for frame in answered {
                    socket.text(&frame).await;
                }
            }
            Output::Answer { answer, text, last } => {
                if self.answers.wanted(answer) {
                    self.microphone.answering(!last);
                    self.task.step(StepKind::Speaking, "Answering", None);
                    let frame = json!({"type": "answer", "text": text, "final": last});
                    self.tell(socket, frame, answer).await;
                }
            }
            Output::Audio { answer, pcm } => {
                let plays = self.answers.wanted(answer) && self.spoken;
                if plays && self.answers.begins(answer) && self.numbered {
                    self.tell(socket, json!({"type": "speaking"}), answer).await;
                }
                if plays {
                    socket.send(Outgoing::Binary(pcm)).await;
                }
            }
            Output::Proposed { action, turn } => {
                for frame in self.actions.proposed::<C>(&action, turn) {
                    socket.text(&frame).await;
                }
            }
            Output::Ended(Outcome::Failed(failure)) if failure.problem == Problem::SignedOut => {
                return match self.about.sign_in.as_deref() {
                    Some(words) => dropped(socket, "signed_out", words).await,
                    None => self.dropped(socket).await,
                };
            }
            Output::Ended(_) => return self.dropped(socket).await,
            Output::Write(_)
            | Output::CloseInput
            | Output::Started(_)
            | Output::Reference(_)
            | Output::Reasoning { .. }
            | Output::UsedTool(_)
            | Output::Usage(_)
            | Output::Account(_)
            | Output::Models(_)
            | Output::Question(_) => {}
        }
        None
    }

    async fn heard(&mut self, socket: &impl Wire, turn: u32, text: &str, last: bool) {
        let mut frame = json!({"type": "heard", "text": text, "final": last});
        if self.microphone.live() {
            if self.microphone.begins(turn) {
                let answer = self.answers.talked_over();
                socket
                    .text(&json!({"type": "speech", "turn": turn, "answer": answer}))
                    .await;
            }
            if let Some(fields) = frame.as_object_mut() {
                fields.insert("turn".to_owned(), turn.into());
            }
        }
        if last || !text.is_empty() {
            socket.text(&frame).await;
        }
    }

    async fn act<C: crate::Config>(&mut self, socket: &mut impl Wire, asked: Asked) -> Option<&'static str> {
        for frame in self.actions.called::<C>(asked) {
            socket.text(&frame).await;
        }
        None
    }

    async fn dropped(&self, socket: &impl Wire) -> Option<&'static str> {
        dropped(socket, self.about.codes.dropped, &self.about.dropped()).await
    }
}

const fn conversing(output: &Output) -> bool {
    matches!(
        output,
        Output::Heard { .. } | Output::Answer { .. } | Output::Audio { .. }
    )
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
