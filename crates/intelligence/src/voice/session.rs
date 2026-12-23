use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tokio::sync::{mpsc, watch};
use wordperch_harness_api::{Input, Outcome, Output, Problem, Questions, WorkState};
use wordperch_signals::{Trace, current};
use wordperch_voice_api::{About, Behind, Talking};

use acting::Acting;
use answers::Answers;
use calls::Asked;
use helper::{Helper, Told};
use microphone::Microphone;
use opening::{board, conversation, end_task, offered, receipt, refused, settle, start_task};
use order::Order;
use saver::Saver;
use thinking::Thinking;
use timings::Timings;

use super::board::Board;
use super::stage::Touched;
use super::{fault, parse, string};
use crate::gate::Usage;
use crate::harness::why;
use crate::tasks::model::StepKind;
use crate::tasks::store::Handle;
pub use wordperch_intelligence_api::voice::session::{INTERNAL, NORMAL, POLICY};
pub use wordperch_intelligence_api::voice::session::{Incoming, Limits, Lost, Outgoing, Reading, Wire};
use wordperch_intelligence_api::voice::whole;

mod acting;
mod answers;
mod calls;
mod frames;
mod helper;
mod kept;
mod microphone;
mod opening;
mod order;
mod saver;
mod thinking;
pub(super) mod timings;
mod working;

const MAX_TEXT: usize = 2_000;
const PAUSE: usize = 24_000;
const PAUSES: usize = 2;

pub async fn deny(socket: &impl Wire, code: &str, words: &str) {
    tracing::info!(code, "a live talk was refused");
    socket
        .text(&json!({"type": "denied", "code": code, "reason": words}))
        .await;
    socket.send(Outgoing::Close(POLICY, code.to_owned())).await;
}

pub type Talk = wordperch_intelligence_api::voice::session::Talk<wordperch_store::Sqlite, crate::Intelligence>;
pub type Saves = wordperch_intelligence_api::voice::session::Saves<wordperch_store::Sqlite, crate::Intelligence>;

static ORIGIN: LazyLock<Instant> = LazyLock::new(Instant::now);

fn now() -> i64 {
    i64::try_from(ORIGIN.elapsed().as_secs()).unwrap_or(i64::MAX)
}

pub async fn talk<C: crate::Config>(talk: Talk, socket: &mut impl Wire) {
    let Some(receipt) = receipt::<C>(&talk, socket).await else {
        return;
    };
    let started = Instant::now();
    let actions = offered(&talk);
    let reader = talk.reader.as_str();
    let board = board(&talk);
    let order = Arc::<Order>::default();
    let (hands, mut calls) = calls::hands(talk.book.as_deref().unwrap_or_default(), Arc::clone(&order));
    let reached = talk.reading.tracked && talk.book.is_some();
    let seat = reached.then(|| talk.floor.take(reader, hands));
    let able = talk.agent.abilities();
    let behind = (able.hands_off || able.tools).then(|| Behind {
        book: talk.book.clone(),
        thread: talk.thread.clone(),
        id: receipt.clone(),
        tools: Arc::<Board>::clone(&board),
    });
    let asked = conversation(&talk, actions.clone(), board.shows());
    let trace = current().unwrap_or_else(Trace::fresh);
    let opened = trace.clone().scope(talk.agent.open(reader, asked, behind)).await;
    let mut talking = match opened {
        Ok(opened) => opened,
        Err(failure) => return refused(&talk, socket, &receipt, (&failure, trace)).await,
    };
    let Some(handle) = start_task(&talk) else {
        talking.close().await;
        settle(&talk, &receipt, &Usage::default());
        return socket.send(Outgoing::Close(INTERNAL, String::new())).await;
    };
    handle.signal.known_as(&receipt);
    let about = talk.agent.about();
    let backing = talk.backing.clone().filter(|_| talk.agent.abilities().functions);
    let mut live = Live {
        helper: backing.map(|backing| Helper::new(backing, Arc::clone(&board), handle.signal.trace().clone())),
        about,
        typed: talk.agent.abilities().typed,
        task: Arc::clone(&handle),
        actions: Acting::new::<C>(&talk, handle.id(), actions, order),
        board: Arc::clone(&board),
        usage: Usage::default(),
        shows: talk.shows,
        thinks: talk.thinks,
        thinking: Thinking::new::<C>(&talk),
        microphone: Microphone::new(talk.live, talk.agent.abilities().interrupts),
        questions: Questions::default(),
        asked: able.tools.then(Questions::default),
        answers: Answers::default(),
        numbered: talk.numbered,
        spoken: talk.spoken,
        limits: talk.limits,
        timings: Timings::ready(started),
        saver: Saver::new(&talk, handle.id(), Arc::clone(&board)),
        lost: None,
        recheck_at: now() + talk.limits.recheck,
    };
    socket.text(&live.connected()).await;
    handle.step(StepKind::Listening, "Listening", None);
    let ending = live.run::<C>(talking.as_mut(), socket, &mut calls).await;
    live.timings.tell(ending, talking.waited(), &board.tools);
    live.helper = None;
    drop(seat);
    if let Some(frame) = live.saver.finish::<C>(Instant::now()) {
        socket.text(&frame).await;
    }
    talking.close().await;
    settle(&talk, &receipt, &live.usage);
    end_task(&handle, ending, live.lost.map_or(about.codes.dropped, Lost::code));
    let seconds = started.elapsed().as_secs();
    socket.text(&live.ended(ending, seconds)).await;
    socket.send(Outgoing::Close(NORMAL, "ended".into())).await;
}

#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag is one independent thing the app or the voice can do"
)]
struct Live<'a> {
    helper: Option<Helper>,
    about: &'a About,
    typed: bool,
    task: Arc<Handle>,
    actions: Acting<'a>,
    board: Arc<Board>,
    usage: Usage,
    shows: bool,
    thinks: bool,
    thinking: Thinking<'a>,
    microphone: Microphone,
    questions: Questions,
    asked: Option<Questions>,
    answers: Answers,
    numbered: bool,
    spoken: bool,
    limits: Limits,
    timings: Timings,
    saver: Saver<'a>,
    lost: Option<Lost>,
    recheck_at: i64,
}

enum Next {
    Frame(Option<Incoming>),
    Told(Option<Output>),
    Shown,
    Called(Asked),
    Answered(Told),
    Stopped,
    Waited,
}

async fn helped(helper: &mut Option<Helper>) -> Told {
    match helper {
        Some(helper) => helper.done().await,
        None => std::future::pending().await,
    }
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
        if self.shows
            && let Some(fields) = connected.as_object_mut()
        {
            fields.insert("shows".to_owned(), self.board.shows().into());
        }
        if self.thinks
            && let Some(fields) = connected.as_object_mut()
        {
            fields.insert("thinks".to_owned(), true.into());
        }
        if self.saver.saves()
            && let Some(fields) = connected.as_object_mut()
        {
            fields.insert("saves".to_owned(), true.into());
        }
        connected
    }

    fn ended(&self, reason: &str, seconds: u64) -> Value {
        let mut ended = json!({"type": "ended", "reason": reason, "seconds": seconds});
        if let Some(fields) = ended.as_object_mut().filter(|_| self.shows) {
            fields.insert("turns".to_owned(), self.board.turns().into());
        }
        ended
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
            let wait = self.patient_for(idle_until.min(end_at).min(self.recheck_at));
            let next = tokio::select! {
                biased;
                next = self.next(talking, socket, calls) => next,
                () = stopped(&mut stop) => Next::Stopped,
                () = tokio::time::sleep(wait) => Next::Waited,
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
                    send_all(socket, self.actions.called::<C>(asked)).await
                }
                Next::Answered(told) => {
                    idle_until = now() + self.limits.idle;
                    talking.say(told.result).await;
                    self.worked(socket, told.state).await
                }
                Next::Shown => {
                    self.show(socket).await;
                    None
                }
                Next::Told(None) => self.dropped(socket).await,
                Next::Stopped => Some("stopped"),
                Next::Waited => self.waited(socket, idle_until, end_at).await,
            };
            let ending = match ending {
                None => self.still_allowed(socket).await,
                ended => ended,
            };
            self.board.tell_refused(talking).await;
            self.save::<C>(socket).await;
            if let Some(ending) = ending {
                return ending;
            }
        }
    }

    async fn still_allowed(&mut self, socket: &impl Wire) -> Option<&'static str> {
        if now() < self.recheck_at {
            return None;
        }
        self.recheck_at = now() + self.limits.recheck;
        self.lost = (self.actions.reading.lost)();
        let lost = self.lost?;
        dropped(socket, lost.code(), lost.words()).await
    }

    async fn next(
        &mut self,
        talking: &mut dyn Talking,
        socket: &mut impl Wire,
        calls: &mut mpsc::Receiver<Asked>,
    ) -> Next {
        tokio::select! {
            biased;
            frame = socket.recv() => Next::Frame(frame),
            () = self.board.ready() => Next::Shown,
            output = talking.heard() => Next::Told(output),
            Some(asked) = calls.recv() => Next::Called(asked),
            told = helped(&mut self.helper), if !self.board.unsure() => Next::Answered(told),
        }
    }

    fn patient_for(&self, until: i64) -> Duration {
        let wait = until.min(self.microphone.closes_at()) - now();
        let wait = Duration::from_secs(wait.max(1).unsigned_abs());
        self.saver.wakes(Instant::now()).map_or(wait, |due| due.min(wait))
    }

    async fn save<C: crate::Config>(&mut self, socket: &impl Wire) {
        if let Some(frame) = self.saver.settle::<C>(Instant::now()) {
            socket.text(&frame).await;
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
        if at >= idle_until && !self.helper.as_ref().is_some_and(Helper::busy) {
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
                    self.microphone.finish();
                    *idle_until = now() + self.limits.idle;
                    let question = wordperch_core::utf16::take(question, MAX_TEXT);
                    self.wrote(talking, question.into_owned()).await;
                }
            }
            Some("touch") if self.shows => {
                *idle_until = now() + self.limits.idle;
                self.touched(talking, &message).await;
            }
            Some("mute") if self.microphone.live() => {
                *idle_until = now() + self.limits.idle;
                if self.microphone.hears() {
                    finish_words(talking).await;
                }
                self.microphone.close();
                fault::note(&message);
            }
            Some("cancel") => {
                self.microphone.finish();
                let answer = self.answers.stop();
                self.moved_on();
                self.saver.cut(answer, Instant::now());
                self.saver.works(WorkState::Stopped);
                self.board.stopped();
                self.actions.gate.stopped();
                if self.numbered {
                    socket.text(&json!({"type": "stopped", "answer": answer})).await;
                }
                talking.say(Input::Interrupt).await;
            }
            Some("played") => {
                let number = |name| whole(&message, name).and_then(|n| u32::try_from(n).ok());
                if let (Some(answer), Some(at)) = (number("answer"), number("at")) {
                    self.saver.played(answer, usize::try_from(at).unwrap_or(usize::MAX));
                }
            }
            Some("replies") => self.spoken = string(&message, "mode").as_deref() != Some("text"),
            Some("end") => return Some("ended"),
            _ => return send_all(socket, self.actions.told::<C>(&message)).await,
        }
        None
    }

    async fn touched(&mut self, talking: &mut dyn Talking, touch: &serde_json::Map<String, Value>) {
        match self.board.touched(touch) {
            Some(Touched::Moved(what)) => talking.say(Input::Noticed(what)).await,
            Some(Touched::Asked(words)) if self.typed => self.wrote(talking, words).await,
            Some(Touched::Asked(_)) | None => {}
        }
    }

    async fn wrote(&mut self, talking: &mut dyn Talking, words: String) {
        self.answers.ask();
        self.moved_on();
        self.board.moved_on();
        self.actions.wrote(&words);
        self.thinking.said(&words);
        self.saver.wrote(&words, Instant::now());
        talking.say(Input::Text(words)).await;
    }

    async fn tell(&self, socket: &impl Wire, mut frame: Value, answer: u32) {
        if let Some(fields) = frame.as_object_mut().filter(|_| self.numbered) {
            fields.insert("answer".to_owned(), answer.into());
        }
        socket.text(&frame).await;
    }

    async fn forward<C: crate::Config>(&mut self, socket: &impl Wire, output: Output) -> Option<&'static str> {
        match output {
            Output::Heard { turn, ref text, last } => {
                let asks = self.asked.as_mut().is_some_and(|asked| asked.asks(&output));
                self.listened::<C>(socket, (turn, text, last)).await;
                if asks {
                    return self.works(socket, WorkState::Started).await;
                }
            }
            Output::Answer { answer, .. } if !self.wants(answer) => {}
            Output::Answer { answer, text, last } => {
                self.answered(socket, answer, &text, last).await;
                if last && self.asked.is_some() {
                    return self.works(socket, WorkState::Finished).await;
                }
            }
            Output::Audio { answer, pcm } => {
                if self.wants(answer) && self.spoken {
                    self.sounded(socket, answer, pcm).await;
                }
            }
            Output::Proposed { action, turn } => {
                return send_all(socket, self.actions.proposed::<C>(&action, turn)).await;
            }
            Output::Called {
                answer,
                call,
                name,
                arguments,
            } => {
                if self.wants(answer) {
                    return self.called(socket, answer, (call, &name, &arguments)).await;
                }
            }
            Output::Work { state, .. } => {
                self.actions.order.works(state == WorkState::Started);
                return self.worked(socket, state).await;
            }
            Output::Reasoning { text, last } => self.thought(socket, &text, last).await,
            Output::Usage(spent) => self.spend(&spent),
            Output::Ended(outcome) => return self.over(socket, &outcome).await,
            Output::Write(_)
            | Output::CloseInput
            | Output::Started(_)
            | Output::Reference(_)
            | Output::UsedTool(_)
            | Output::Account(_)
            | Output::Models(_)
            | Output::Question(_) => {}
        }
        None
    }

    async fn listened<C: crate::Config>(&mut self, socket: &impl Wire, (turn, text, last): (u32, &str, bool)) {
        if self.microphone.live() && self.board.moves_on(turn, text) {
            self.moved_on();
        }
        self.board.heard(turn, text, last);
        self.timings.heard(turn, text, Instant::now());
        let answered = self.actions.heard::<C>(turn, text, last);
        self.task.step(StepKind::Listening, "Listening", None);
        if last {
            self.thinking.said(text);
        }
        if last && self.questions.ends(turn) {
            self.microphone.finish();
        }
        self.heard(socket, turn, text, last).await;
        for frame in answered {
            socket.text(&frame).await;
        }
    }

    async fn called(
        &mut self,
        socket: &impl Wire,
        answer: u32,
        (call, name, arguments): (String, &str, &str),
    ) -> Option<&'static str> {
        if let Some(helper) = self.helper.as_mut().filter(|_| Helper::answers(name)) {
            let state = helper.begin(call, arguments);
            return self.worked(socket, state).await;
        }
        self.board.called(answer, (&call, name), arguments);
        self.show(socket).await;
        None
    }

    async fn answered(&mut self, socket: &impl Wire, answer: u32, text: &str, last: bool) {
        self.microphone.answering(!last);
        self.task.step(StepKind::Speaking, "Answering", None);
        let frame = json!({"type": "answer", "text": text, "final": last});
        self.tell(socket, frame, answer).await;
        self.saver.answered(answer, text, last, self.spoken);
        self.board.answered(answer, text, last);
        self.show(socket).await;
    }

    async fn sounded(&mut self, socket: &impl Wire, answer: u32, pcm: Vec<u8>) {
        let begins = self.answers.begins(answer);
        if begins {
            self.timings.answers(self.board.turn(), Instant::now());
        }
        if begins && self.numbered {
            self.tell(socket, json!({"type": "speaking"}), answer).await;
        }
        self.saver.sounded(answer, pcm.len(), Instant::now());
        self.board.sounded(answer, pcm.len());
        socket.send(Outgoing::Binary(pcm)).await;
        self.show(socket).await;
    }

    async fn heard(&mut self, socket: &impl Wire, turn: u32, text: &str, last: bool) {
        let mut frame = json!({"type": "heard", "text": text, "final": last});
        if self.microphone.live() {
            if self.microphone.begins(turn) {
                let answer = self.answers.talked_over();
                self.saver.cut(answer, Instant::now());
                self.saver.begins(turn, Instant::now());
                socket
                    .text(&json!({"type": "speech", "turn": turn, "answer": answer}))
                    .await;
            }
            if let Some(fields) = frame.as_object_mut() {
                fields.insert("turn".to_owned(), turn.into());
            }
            self.saver.hears(turn, text, last, Instant::now());
        }
        if last || !text.is_empty() {
            socket.text(&frame).await;
        }
    }

    async fn over(&self, socket: &impl Wire, outcome: &Outcome) -> Option<&'static str> {
        let Outcome::Failed(failure) = outcome else {
            return self.dropped(socket).await;
        };
        self.task.signal.trace().because(why(failure));
        match self.about.sign_in.as_deref() {
            Some(words) if failure.problem == Problem::SignedOut => dropped(socket, "signed_out", words).await,
            _ => self.dropped(socket).await,
        }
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

async fn send_all(socket: &impl Wire, frames: Vec<Value>) -> Option<&'static str> {
    for frame in frames {
        socket.text(&frame).await;
    }
    None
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
