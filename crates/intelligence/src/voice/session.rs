use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tokio::sync::{mpsc, watch};
use wordperch_harness_api::{
    ACTIONS, Conversation, Failure, Input, Outcome, Output, Problem, VoiceFunction, WorkState,
};
use wordperch_store::Error;
use wordperch_voice_api::{About, Behind, Payer, Talking};

use acting::Acting;
use answers::Answers;
use calls::Asked;
use helper::{Helper, Told};
use microphone::Microphone;
use saver::Saver;

use super::board::Board;
use super::stage::{self, Book, Touched};
use super::{asks as asks_for, context, instructions, parse, string, work};
use crate::gate::{self, Record, Usage};
use crate::tasks::model::{Sent, Status, StepKind, TaskKind, TaskProvider};
use crate::tasks::store::{Handle, Start};
pub use wordperch_intelligence_api::voice::session::{INTERNAL, NORMAL, POLICY};
pub use wordperch_intelligence_api::voice::session::{Incoming, Limits, Outgoing, Reading, Wire};
use wordperch_intelligence_api::voice::whole;

mod acting;
mod answers;
mod calls;
mod frames;
mod helper;
mod kept;
mod microphone;
mod saver;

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
pub type Saves = wordperch_intelligence_api::voice::session::Saves<wordperch_store::Sqlite, crate::Intelligence>;

static ORIGIN: LazyLock<Instant> = LazyLock::new(Instant::now);

fn now() -> i64 {
    i64::try_from(ORIGIN.elapsed().as_secs()).unwrap_or(i64::MAX)
}

fn functions() -> Vec<VoiceFunction> {
    let tools = stage::tools(true).into_iter();
    let function = |tool: wordperch_voice_api::LiveTool| VoiceFunction {
        name: tool.name.to_owned(),
        description: tool.description,
        parameters: tool.schema,
        waits: false,
    };
    tools.map(function).collect()
}

fn board(talk: &Talk) -> Arc<Board> {
    let read = talk.read.clone().filter(|_| talk.shows);
    let book = read.and_then(|read| Book::new(read, &talk.title));
    Arc::new(Board::new(book, talk.shows))
}

fn conversation(talk: &Talk, offered: Vec<String>, shows: bool) -> Conversation {
    let able = talk.agent.abilities();
    let voices = &able.voices;
    let asks = talk.backing.is_some() && able.functions;
    let mut said = if asks {
        asks_for(&offered)
    } else {
        instructions(&offered, able.hands_off)
    };
    let draws = able.functions && shows && !asks;
    if draws {
        said = format!("{said} {}", stage::HOW);
    }
    let acts = talk.reading.tracked && talk.book.is_some();
    Conversation {
        functions: if asks {
            vec![helper::function()]
        } else if draws {
            functions()
        } else {
            Vec::new()
        },
        work: if able.hands_off {
            work(acts, shows, talk.known.as_deref())
        } else {
            String::new()
        },
        earlier: talk.earlier.clone(),
        tools: wordperch_harness_api::Tools::default(),
        instructions: said,
        context: context(&talk.title, &talk.passage),
        language: talk.language.clone(),
        model: talk.model.clone(),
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
    let reader = talk.reader.as_str();
    let board = board(&talk);
    let (hands, mut calls) = calls::hands(talk.book.as_deref().unwrap_or_default());
    let reached = talk.reading.tracked && talk.book.is_some();
    let seat = reached.then(|| talk.floor.take(reader, hands));
    let behind = talk.agent.abilities().hands_off.then(|| Behind {
        book: talk.book.clone(),
        thread: talk.thread.clone(),
        id: receipt.clone(),
        tools: Arc::<Board>::clone(&board),
    });
    let asked = conversation(&talk, actions.clone(), board.shows());
    let opened = talk.agent.open(reader, asked, behind).await;
    let mut talking = match opened {
        Ok(opened) => opened,
        Err(failure) => return refused(&talk, socket, &receipt, &failure).await,
    };
    let Some(handle) = start_task(&talk) else {
        talking.close().await;
        settle(&talk, &receipt, &Usage::default());
        return socket.send(Outgoing::Close(INTERNAL, String::new())).await;
    };
    let about = talk.agent.about();
    let backing = talk.backing.clone().filter(|_| talk.agent.abilities().functions);
    let mut live = Live {
        helper: backing.map(|backing| Helper::new(backing, Arc::clone(&board))),
        about,
        typed: talk.agent.abilities().typed,
        task: Arc::clone(&handle),
        actions: Acting::new::<C>(&talk, handle.id(), actions),
        board: Arc::clone(&board),
        usage: Usage::default(),
        shows: talk.shows,
        microphone: Microphone::new(talk.live, talk.agent.abilities().interrupts),
        answers: Answers::default(),
        numbered: talk.numbered,
        spoken: talk.spoken,
        limits: talk.limits,
        saver: Saver::new(&talk, handle.id(), Arc::clone(&board)),
    };
    socket.text(&live.connected()).await;
    handle.step(StepKind::Listening, "Listening", None);
    let ending = live.run::<C>(talking.as_mut(), socket, &mut calls).await;
    live.helper = None;
    drop(seat);
    if let Some(frame) = live.saver.finish::<C>(Instant::now()) {
        socket.text(&frame).await;
    }
    talking.close().await;
    settle(&talk, &receipt, &live.usage);
    match ending {
        "stopped" => handle.end(Status::Stopped, None),
        "dropped" => handle.end(Status::Failed, Some(about.codes.dropped)),
        _ => handle.end(Status::Done, None),
    }
    let seconds = started.elapsed().as_secs();
    socket.text(&live.ended(ending, seconds)).await;
    socket.send(Outgoing::Close(NORMAL, "ended".into())).await;
}

async fn receipt<C: crate::Config>(talk: &Talk, socket: &impl Wire) -> Option<String> {
    let about = talk.agent.about();
    let record = Record {
        reader: &talk.reader,
        book: talk.book.as_deref(),
        task: "voice",
        model: &about.label,
        id: &talk.id,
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
        Ok(_) => Some(talk.id.clone()),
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
        None => deny(socket, about.codes.unavailable, &about.not_started()).await,
    }
}

fn settle(talk: &Talk, receipt: &str, usage: &Usage) {
    let (reader, now) = (talk.reader.as_str(), wordperch_store::now());
    drop(
        talk.tasks
            .store()
            .write(|tx| gate::report(tx, reader, receipt, Some(("completed", now)), usage)),
    );
}

fn provider(about: &About) -> TaskProvider {
    TaskProvider {
        id: about.provider.clone(),
        label: about.label.clone(),
        monogram: about.monogram.clone(),
        account: about.account.clone(),
        model: Some(about.label.clone()),
        via: None,
        free: false,
    }
}

fn start_task(talk: &Talk) -> Option<Arc<Handle>> {
    let mut start = Start::new(
        Some(talk.reader.clone()),
        wordperch_store::uuid().ok()?,
        TaskKind::Talk,
        "Talk",
    );
    start.book.clone_from(&talk.book);
    start.book_title = talk.book.as_ref().map(|_| talk.title.clone());
    let about = talk.agent.about();
    start.provider = Some(provider(about));
    let handle = talk.tasks.start(start).ok()?;
    handle.set_running(true);
    handle.sent(Sent {
        passages: i32::from(talk.book.is_some()),
        notes: 0,
        destination: about.destination.clone(),
    });
    Some(handle)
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
    microphone: Microphone,
    answers: Answers,
    numbered: bool,
    spoken: bool,
    limits: Limits,
    saver: Saver<'a>,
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
            let wait = self.patient_for(idle_until.min(end_at));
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
                    self.act::<C>(socket, asked).await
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
            self.save::<C>(socket).await;
            if let Some(ending) = ending {
                return ending;
            }
        }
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
            told = helped(&mut self.helper) => Next::Answered(told),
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

    async fn show(&mut self, socket: &impl Wire) {
        for frame in self.board.take() {
            self.saver.showed(&frame);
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
                    self.answers.ask();
                    self.moved_on();
                    self.board.typed();
                    self.microphone.finish();
                    *idle_until = now() + self.limits.idle;
                    let question = wordperch_core::utf16::take(question, MAX_TEXT);
                    self.actions.wrote(&question);
                    self.saver.wrote(&question, Instant::now());
                    talking.say(Input::Text(question.into_owned())).await;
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
            }
            Some("cancel") => {
                self.microphone.finish();
                let answer = self.answers.stop();
                self.moved_on();
                self.saver.cut(answer, Instant::now());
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
            _ => {
                for frame in self.actions.told::<C>(&message) {
                    socket.text(&frame).await;
                }
            }
        }
        None
    }

    async fn touched(&mut self, talking: &mut dyn Talking, touch: &serde_json::Map<String, Value>) {
        match self.board.touched(touch) {
            Some(Touched::Moved(what)) => talking.say(Input::Noticed(what)).await,
            Some(Touched::Asked(words)) if self.typed => {
                self.answers.ask();
                self.moved_on();
                self.board.typed();
                self.actions.wrote(&words);
                self.saver.wrote(&words, Instant::now());
                talking.say(Input::Text(words)).await;
            }
            Some(Touched::Asked(_)) | None => {}
        }
    }

    fn moved_on(&mut self) {
        if self.helper.as_mut().is_some_and(Helper::stop) {
            self.board.worked(WorkState::Stopped);
        }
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
                self.listened::<C>(socket, (turn, &text, last)).await;
            }
            Output::Answer { answer, text, last } => {
                if self.answers.wanted(answer) {
                    self.answered(socket, answer, &text, last).await;
                }
            }
            Output::Audio { answer, pcm } => {
                if self.answers.wanted(answer) && self.spoken {
                    self.sounded(socket, answer, pcm).await;
                }
            }
            Output::Proposed { action, turn } => {
                for frame in self.actions.proposed::<C>(&action, turn) {
                    socket.text(&frame).await;
                }
            }
            Output::Called {
                answer,
                call,
                name,
                arguments,
            } => {
                if self.answers.wanted(answer) {
                    return self.called(socket, answer, (call, &name, &arguments)).await;
                }
            }
            Output::Work { state, .. } => return self.worked(socket, state).await,
            Output::Usage(spent) => self.spend(&spent),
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
            | Output::Account(_)
            | Output::Models(_) => {}
        }
        None
    }

    async fn listened<C: crate::Config>(&mut self, socket: &impl Wire, (turn, text, last): (u32, &str, bool)) {
        if self.microphone.live() && self.microphone.begun() < turn {
            self.moved_on();
        }
        self.board.heard(turn);
        let answered = self.actions.heard::<C>(turn, text, last);
        self.task.step(StepKind::Listening, "Listening", None);
        if last {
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
        self.board.called(answer, name, arguments);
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
        if self.answers.begins(answer) && self.numbered {
            self.tell(socket, json!({"type": "speaking"}), answer).await;
        }
        self.saver.sounded(answer, pcm.len(), Instant::now());
        self.board.sounded(answer, pcm.len());
        socket.send(Outgoing::Binary(pcm)).await;
        self.show(socket).await;
    }

    async fn worked(&mut self, socket: &impl Wire, state: WorkState) -> Option<&'static str> {
        self.board.worked(state);
        if state == WorkState::Started {
            self.task.step(StepKind::Reading, "Looking it up", None);
        }
        self.show(socket).await;
        self.board.spent().then_some("turn_limit")
    }

    fn spend(&mut self, spent: &wordperch_harness_api::Usage) {
        let add = |sum: &mut Option<i64>, units: Option<u64>| {
            if let Some(units) = units.and_then(|units| i64::try_from(units).ok()) {
                *sum = Some(sum.unwrap_or_default().saturating_add(units));
            }
        };
        add(&mut self.usage.input_units, spent.input_units);
        add(&mut self.usage.output_units, spent.output_units);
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
