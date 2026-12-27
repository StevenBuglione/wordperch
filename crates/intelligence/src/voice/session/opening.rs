use std::sync::Arc;

use wordperch_harness_api::{ACTIONS, Conversation, Failure, Problem, Tools, VoiceFunction, reason};
use wordperch_intelligence_api::voice::session::{INTERNAL, Outgoing, Wire};
use wordperch_signals::event::Outcome as Ending;
use wordperch_signals::turn::{Begun, Ended, Turn};
use wordperch_signals::{Trace, clean};
use wordperch_store::Error;
use wordperch_voice_api::{About, LiveTool, Payer, TURNED_OFF};

use super::{Talk, deny, helper};
use crate::gate::{self, Record, Usage};
use crate::tasks::model::{Sent, Status, TaskKind, TaskProvider};
use crate::tasks::store::{Handle, Start};
use crate::voice::board::Board;
use crate::voice::purpose::{self, Manner, Way};
use crate::voice::stage::{self, Book, Draws};
use crate::voice::{Doing, HELPERS, asks as asks_for, context, instructions, work};
use wordperch_providers_api::why::why;

pub(super) const NOT_ALLOWED: &str = "voice_not_allowed";
const ASKED: &str = "asked_permission";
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
    let board = Board::new(book, talk.shows, talk.pages.clone());
    Arc::new(board.purposeful(talk.purpose.is_some()).with_cards(talk.cards))
}

pub(super) fn conversation(talk: &Talk, offered: Vec<String>, shows: bool) -> Conversation {
    let able = talk.agent.abilities();
    let voices = &able.voices;
    let asks = talk.backing.is_some() && able.functions;
    let draws = match (shows, able.speaks_last) {
        (false, _) => Draws::Never,
        (true, false) => Draws::Often,
        (true, true) => Draws::WhenAsked,
    };
    let worked = || {
        let doing = Doing {
            acts: talk.reading.tracked && talk.book.is_some(),
            draws,
            pages: talk.pages.follows,
        };
        let work = work(doing, &talk.language, talk.known.as_deref(), talk.brief.as_deref());
        if talk.purpose.is_some() {
            purpose::behind(&work)
        } else {
            work
        }
    };
    let mut said = if asks {
        asks_for(&offered, &talk.language)
    } else if able.tools {
        worked()
    } else {
        instructions(&offered, able.hands_off, &talk.language)
    };
    let calls = able.functions && shows && !asks;
    if let Some(how) = draws.how().filter(|_| calls) {
        said = format!("{said} {how}");
    }
    if talk.cards && (asks || able.hands_off || able.tools) {
        said = format!("{said} {HELPERS}");
    }
    if let Some(recap) = &talk.purpose {
        let way = match (able.hands_off, able.tools) {
            (true, _) => Way::Agent,
            (false, true) => Way::Tool,
            _ if offered.iter().any(|action| action == "continue") => Way::Action,
            _ if asks => Way::Helper,
            _ => Way::None,
        };
        let manner = Manner {
            way,
            first: able.opens,
            interrupts: able.interrupts,
        };
        said = purpose::told(&said, recap.purpose, manner);
        if able.tools {
            said = format!("{said}\n\n{}", purpose::context(&talk.title, recap));
        }
    }
    Conversation {
        functions: if asks {
            vec![helper::function(talk.cards)]
        } else if calls {
            functions()
        } else {
            Vec::new()
        },
        work: if able.hands_off { worked() } else { String::new() },
        earlier: talk.earlier.clone(),
        tools: Tools::default(),
        instructions: said,
        context: talk.purpose.as_ref().map_or_else(
            || context(&talk.title, &talk.passage),
            |recap| purpose::context(&talk.title, recap),
        ),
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

pub(super) fn turned_off(failure: &Failure) -> bool {
    failure.problem == Problem::NotAllowed && failure.detail.as_deref() == Some(TURNED_OFF)
}

pub(super) fn unguarded(failure: &Failure) -> bool {
    failure.problem == Problem::NotAllowed && failure.detail.as_deref().map(reason) == Some(ASKED)
}

fn denial(about: &About, failure: &Failure) -> &'static str {
    if failure.problem == Problem::Unsupported {
        NOT_RECOGNIZED
    } else if unguarded(failure) {
        NOT_ALLOWED
    } else {
        about.codes.unavailable
    }
}

fn unstarted(about: &About, failure: &Failure) -> String {
    if unguarded(failure) {
        return about.not_allowed();
    }
    let said = failure
        .detail
        .as_deref()
        .filter(|_| failure.problem == Problem::Unsupported);
    said.map_or_else(
        || about.not_started(),
        |detail| format!("{} {}.", about.name, repeated(detail)),
    )
}

fn repeated(detail: &str) -> String {
    let cleaned = clean::text(detail);
    cleaned.split(" (").next().unwrap_or_default().to_owned()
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
        plan: None,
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

#[cfg(test)]
mod tests {
    use super::repeated;

    #[test]
    fn a_program_s_own_words_reach_the_reader_without_a_secret() {
        assert_eq!(
            repeated("doesn't work with this version (1.4.2)"),
            "doesn't work with this version"
        );
        let told = repeated("refused the page with token=made-up-token-value");
        assert_eq!(told, "refused the page with token=[removed]");
    }
}
