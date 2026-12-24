use std::sync::Arc;

use serde_json::{Value, json};
use wordperch_harness_api::{ACTIONS, Conversation, Failure, Problem, Tools, VoiceFunction};
use wordperch_intelligence_api::voice::session::{INTERNAL, Outgoing, Wire};
use wordperch_signals::Trace;
use wordperch_signals::event::Outcome as Ending;
use wordperch_signals::turn::{Begun, Ended, Turn};
use wordperch_store::Error;
use wordperch_voice_api::{About, LiveTool, Payer};

use super::{Live, Talk, deny, helper};
use crate::gate::{self, Record, Usage};
use crate::harness::why;
use crate::tasks::model::{Sent, Status, TaskKind, TaskProvider};
use crate::tasks::store::{Handle, Start};
use crate::voice::board::Board;
use crate::voice::stage::{self, Book};
use crate::voice::{Doing, asks as asks_for, context, instructions, work};

const NOT_RECOGNIZED: &str = "voice_not_recognized";
const LIMIT: &str = "You've reached your AI limit for now.";

fn functions() -> Vec<VoiceFunction> {
    let tools = stage::tools(true).into_iter();
    let function = |tool: LiveTool| VoiceFunction {
        name: tool.name.to_owned(),
        description: tool.description,
        parameters: tool.schema,
        waits: false,
    };
    tools.map(function).collect()
}

pub(super) fn board(talk: &Talk) -> Arc<Board> {
    let read = talk.read.clone().filter(|_| talk.shows);
    let book = read.and_then(|read| Book::new(read, &talk.title, talk.ahead.clone()));
    Arc::new(Board::new(book, talk.shows, talk.pages.clone()))
}

pub(super) fn conversation(talk: &Talk, offered: Vec<String>, shows: bool) -> Conversation {
    let able = talk.agent.abilities();
    let voices = &able.voices;
    let asks = talk.backing.is_some() && able.functions;
    let worked = || {
        let doing = Doing {
            acts: talk.reading.tracked && talk.book.is_some(),
            shows,
            pages: talk.pages.follows,
        };
        work(doing, &talk.language, talk.known.as_deref(), talk.brief.as_deref())
    };
    let mut said = if asks {
        asks_for(&offered, &talk.language)
    } else if able.tools {
        worked()
    } else {
        instructions(&offered, able.hands_off, &talk.language)
    };
    let draws = able.functions && shows && !asks;
    if draws {
        said = format!("{said} {}", stage::HOW);
    }
    Conversation {
        functions: if asks {
            vec![helper::function()]
        } else if draws {
            functions()
        } else {
            Vec::new()
        },
        work: if able.hands_off { worked() } else { String::new() },
        earlier: talk.earlier.clone(),
        tools: Tools::default(),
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

pub(super) fn offered(talk: &Talk) -> Vec<String> {
    if talk.agent.abilities().hands_off || talk.agent.abilities().tools {
        return Vec::new();
    }
    let able = &talk.agent.abilities().actions;
    let known = able.iter().filter(|action| ACTIONS.contains(&action.as_str()));
    known
        .filter(|action| talk.actions.contains(action) && (talk.reading.tracked || *action == "bookmark"))
        .cloned()
        .collect()
}

pub(super) async fn receipt<C: crate::Config>(talk: &Talk, socket: &impl Wire) -> Option<String> {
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

pub(super) async fn refused(talk: &Talk, socket: &impl Wire, receipt: &str, (failure, trace): (&Failure, Trace)) {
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
    unopened(talk, (failure, trace), sign_in.is_some());
    match sign_in {
        Some(words) => deny(socket, "signed_out", words).await,
        None => deny(socket, denial(about, failure), &unstarted(about, failure)).await,
    }
}

fn unopened(talk: &Talk, (failure, trace): (&Failure, Trace), signed_out: bool) {
    let about = talk.agent.about();
    trace.otherwise(why(failure));
    let known = trace.why();
    tracing::info!(voice = about.provider, problem = ?failure.problem, why = ?known, "a live talk did not start");
    let turn = trace.within(|| {
        Turn::begin(Begun {
            id: &talk.id,
            reader: Some(&talk.reader),
            task: TaskKind::Talk.as_str(),
            book: talk.book.as_deref(),
            thread: talk.thread.as_deref(),
        })
    });
    if let Some(known) = known {
        turn.trace().because(known);
    }
    turn.ended(Ended {
        provider: Some(&about.provider),
        model: Some(&about.label),
        outcome: if signed_out { Ending::Refused } else { Ending::Failed },
        problem: Some(if signed_out {
            "signed_out"
        } else {
            about.codes.unavailable
        }),
        passages: 0,
        notes: 0,
    });
}

fn denial(about: &About, failure: &Failure) -> &'static str {
    if failure.problem == Problem::Unsupported {
        NOT_RECOGNIZED
    } else {
        about.codes.unavailable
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

pub(super) fn settle(talk: &Talk, receipt: &str, usage: &Usage) {
    let (reader, now) = (talk.reader.as_str(), wordperch_store::now());
    drop(
        talk.tasks
            .store()
            .write(|tx| gate::report(tx, reader, receipt, Some(("completed", now)), usage)),
    );
}

pub(super) fn provider(about: &About) -> TaskProvider {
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

pub(super) fn start_task(talk: &Talk) -> Option<Arc<Handle>> {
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

pub(super) fn end_task(handle: &Handle, ending: &str, dropped: &'static str) {
    match ending {
        "turn_limit" => handle.signal.ending(Ending::TooManySteps),
        "time_limit" => handle.signal.ending(Ending::OutOfTime),
        _ => {}
    }
    match ending {
        "stopped" => handle.end(Status::Stopped, None),
        "dropped" => handle.end(Status::Failed, Some(dropped)),
        _ => handle.end(Status::Done, None),
    }
}

impl Live<'_> {
    pub(super) fn connected(&self) -> Value {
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
        if self.board.follows()
            && let Some(fields) = connected.as_object_mut()
        {
            fields.insert("pages".to_owned(), true.into());
        }
        connected
    }

    pub(super) fn ended(&self, reason: &str, seconds: u64) -> Value {
        let mut ended = json!({"type": "ended", "reason": reason, "seconds": seconds});
        if let Some(fields) = ended.as_object_mut().filter(|_| self.shows) {
            fields.insert("turns".to_owned(), self.board.turns().into());
        }
        ended
    }
}
