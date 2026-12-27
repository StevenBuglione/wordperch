mod aloud;
mod open;
mod person;
mod word;

use crate::hosts::{Choice, Tasks};
use std::sync::Arc;
use wordperch_accounts_api::reader::Reader as _;
use wordperch_intelligence_api::assistant::asking::AskingCalls as _;
use wordperch_intelligence_api::assistant::models::{Chat, Choice as _, ModelsCalls as _};
use wordperch_intelligence_api::assistant::offer::Offer;
use wordperch_intelligence_api::assistant::scope::ScopeCalls as _;
use wordperch_intelligence_api::gate::ledger::LedgerCalls as _;
use wordperch_intelligence_api::tasks::store::{Start, Tasks as _};
use wordperch_intelligence_api::threads::Question;
use wordperch_providers_api::routes::AccountRoute as _;

use axum::extract::Request;
use axum::http::Method;
use axum::response::Response;
use serde::Deserialize;
use wordperch_core::utf16;
use wordperch_intelligence_api::rules::ask as asking;
use wordperch_intelligence_api::rules::ask::{AskAnswer, Asked};
use wordperch_intelligence_api::rules::conversation::message_text;
use wordperch_intelligence_api::rules::history;
use wordperch_intelligence_api::rules::scope::Scope;
use wordperch_intelligence_api::rules::spaces::{settle_draft, settle_prose};
use wordperch_intelligence_api::spaces::{SharedLedger, open as open_ledger};
use wordperch_intelligence_api::voice::VoiceCalls as _;
use wordperch_intelligence_api::voice::pictures::{Loaded, Sketches};
use wordperch_providers_api::task::Drawing;
use wordperch_store::{Error, now};
use wordperch_voice_api::LiveTools;

use super::Api;
use super::access::Token;
use super::account::{Call, Private, Stop, early, finish, ok, token, trusted, untrusted};
use super::ai::connected::choice_for;
use super::ai::space::brief;
use super::ai::space::noted::{Around, Noted, notes};
use super::book::with_book_titled;
use super::catalog::{Reader, reader};
use super::running::{self, Calls};
use super::tv::lent;
use crate::{Ports, Services};
pub(super) use aloud::aloud;
pub(super) use open::{Turned, talk};
use person::{describe_route, person_route};
use word::word_route;
pub(super) use word::{dictionary, word};

#[derive(Debug, Clone)]
pub(super) enum Route {
    Ask { book: String, display: bool },
    Word { book: String },
    Person { book: String, display: bool },
    Describe { book: String, display: bool },
}

pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
    let (display, rest) = match local.strip_prefix("display/") {
        Some(rest) => (true, rest),
        None => (false, local),
    };
    let (book, action) = rest.strip_prefix("books/")?.split_once('/')?;
    let book = super::segment(book)?;
    Some(match (method, action) {
        (&Method::POST, "ask") => Route::Ask { book, display },
        (&Method::POST, "word") if !display => Route::Word { book },
        (&Method::GET, "xray/person") => Route::Person { book, display },
        (&Method::POST, "xray/person") => Route::Describe { book, display },
        _ => return None,
    })
}

pub(super) async fn serve<S: Services>(api: &Arc<Api<S>>, request: Request, route: Route) -> Result<Response, Request> {
    let (parts, body) = request.into_parts();
    let mut call = Call { parts, body };
    let result = match route {
        Route::Ask { book, display } => ask_route(api, &mut call, book, display).await,
        Route::Word { book } => word_route(api, &mut call, book).await,
        Route::Person { book, display } => person_route(api, &call.parts, book, display).await,
        Route::Describe { book, display } => describe_route(api, &mut call, book, display).await,
    };
    Ok(finish(Private::Before, result))
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct AskInput {
    pub question: String,
    #[serde(default)]
    pub previous: Option<String>,
    #[serde(default)]
    pub note_id: Option<String>,
    #[serde(default)]
    pub choice: Option<String>,
    #[serde(default)]
    pub operation_id: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct WordRequest {
    pub word: String,
    #[serde(default)]
    pub sentence: Option<String>,
    #[serde(default)]
    pub translate_to: Option<String>,
    #[serde(default = "yes")]
    pub define: bool,
    #[serde(default)]
    pub choice: Option<String>,
    #[serde(default)]
    pub location: Option<Location>,
    #[serde(default)]
    pub operation_id: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct InChat<'a> {
    pub question: &'a Question,
    pub ledger: &'a SharedLedger,
}

const LONGEST_QUESTION: usize = 300;
const LONGEST_MESSAGE: usize = 12_000;

const fn yes() -> bool {
    true
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Location {
    edition: String,
    href: String,
    start: i32,
    end: i32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Description {
    name: String,
    offer: Offer,
    operation_id: String,
}

fn refused(code: &'static str) -> Stop {
    Stop::Fail(Error::Failure(code))
}

async fn write_request<S: Services, T: serde::de::DeserializeOwned>(
    api: &Arc<Api<S>>,
    call: &mut Call,
    display: bool,
    code: &str,
) -> Result<(Option<Token>, T), Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    let token = early(token(api, &call.parts, display).await)?;
    let input = call.json(4096, code).await?;
    Ok((token, input))
}

async fn read_current<S: Services, T: Send + 'static>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    block: impl FnOnce(&rusqlite::Connection, &str) -> wordperch_store::Result<T> + Send + 'static,
) -> Result<T, Stop> {
    let (g, c) = (reader.grant.clone(), reader.connection.clone());
    Ok(api
        .db(move |store| {
            store.read(|db| {
                if !S::AccountsReader::still_current(db, &g, &c, now())? {
                    return Err(Error::Failure("sign_in_required"));
                }
                block(db, &g.id)
            })
        })
        .await?)
}

async fn write_current<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    block: impl FnOnce(&rusqlite::Connection, &str, i64) -> wordperch_store::Result<()> + Send + 'static,
) -> Result<(), Stop> {
    let (g, c) = (reader.grant.clone(), reader.connection.clone());
    Ok(api
        .db(move |store| {
            store.write(|tx| {
                let now = now();
                if !S::AccountsReader::still_current(tx, &g, &c, now)? {
                    return Err(Error::Failure("sign_in_required"));
                }
                block(tx, &g.id, now)
            })
        })
        .await?)
}

async fn scope_of<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    book: &str,
) -> Result<(String, String, Scope), Stop> {
    let title = with_book_titled(api, reader, book).await?;
    let edition = super::books::edition(api, reader, book).await?;
    let (e, b) = (edition.clone(), book.to_owned());
    let scope = read_current(api, reader, move |db, user| {
        S::AiScope::read_scope::<Ports<S>>(db, user, &e, &b)
    })
    .await?;
    Ok((title, edition, scope))
}

pub(super) async fn choose<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    book: Option<&str>,
    task: &'static str,
    requested: Option<String>,
    picked: Option<&str>,
) -> Result<Option<Choice<S>>, Stop> {
    let requested = choice_for(api, &reader.grant.id, book, task, requested).await?;
    let routes = running::routes_for(api, &reader.grant.id).await?;
    let b = book.map(str::to_owned);
    let choice = read_current(api, reader, move |db, user| {
        S::AiModels::resolve(db, user, b.as_deref(), task, requested.as_deref(), &routes)
    })
    .await?;
    if let (Some(choice), Some(_)) = (&choice, picked) {
        choice.route().learn_models(&reader.grant.id).await;
    }
    Ok(choice.map(|c| c.picking(&reader.grant.id, picked)))
}

async fn checked<S: Services>(api: &Arc<Api<S>>, calls: &Calls<S>, choice: Option<&Choice<S>>) -> Result<(), Stop> {
    let (book, edition, scope, choice) = (
        calls.book.clone(),
        calls.edition.clone(),
        Arc::clone(&calls.scope),
        choice.cloned(),
    );
    read_current(api, &calls.reader, move |db, user| {
        S::AiModels::recheck(db, user, Some(&book), choice.as_ref())?;
        S::AiAsking::check_scope::<Ports<S>>(db, user, &book, &edition, &scope, None)
    })
    .await
}

async fn answered<S: Services>(
    calls: &Calls<S>,
    tasks: Option<&Arc<Tasks<S>>>,
    asked: Asked,
    choice: Option<&Choice<S>>,
    (task, subject, operation): (&str, Option<&str>, Option<&str>),
) -> Result<AskAnswer, Stop> {
    let pending = match asked {
        Asked::Done(answer) => return Ok(*answer),
        Asked::Pending(pending) => *pending,
    };
    let (Some(choice), Some(tasks)) = (choice, tasks) else {
        return Ok(pending.without_model());
    };
    let runner = calls.runner(calls.gated(tasks, None, None));
    let drafted = S::AiModels::run_answer::<Ports<S>>(&runner, choice, task, &pending.brief, subject, operation).await;
    Ok(S::AiModels::finish(pending.trusting(), drafted, true)?)
}

fn sketches<S: Services>(calls: &Calls<S>, title: &str) -> Arc<dyn Sketches> {
    let (api, scope, title) = (Arc::clone(&calls.api), Arc::clone(&calls.scope), title.to_owned());
    let (reader, edition) = (calls.reader.grant.id.clone(), calls.edition.clone());
    S::AiVoice::sketches(Box::new(move || {
        let store = api.store().ok()?;
        let ahead = store.read(|db| S::AiVoice::ahead::<Ports<S>>(db, &reader, &edition));
        Some(Loaded {
            scope: scope.as_ref().clone(),
            title: title.clone(),
            ahead: ahead.ok()?,
        })
    }))
}

async fn conversation<S: Services>(
    calls: &Calls<S>,
    tasks: &Arc<Tasks<S>>,
    choice: &Choice<S>,
    InChat { question: chat, ledger }: InChat<'_>,
    (title, question, previous): (&str, &str, Option<&str>),
) -> Result<AskAnswer, Stop> {
    if !running::RUNS {
        return Err(refused(wordperch_intelligence_api::gate::run_refusal(Some(
            choice.route().id(),
        ))));
    }
    let operation = Some(chat.operation.as_str());
    let mut start = Start::new(
        Some(calls.reader.grant.id.clone()),
        chat.operation.clone(),
        S::AiLedger::kind("ask", false),
        utf16::take(question, LONGEST_QUESTION).as_ref(),
    );
    start.book = Some(calls.book.clone());
    start.provider = Some(choice.provider());
    let mut pending = asking::for_model(&calls.scope, question, previous);
    pending.brief.about = Some(history::about(title, &calls.scope));
    let (book, shared) = (calls.book.clone(), Arc::clone(ledger));
    let words = question.to_owned();
    let (known, noted) = read_current(&calls.api, &calls.reader, move |db, user| {
        let known = brief::<S>(db, user, &book, &shared)?;
        let noted = notes::<S>(db, user, Around::Book(&book), &words, Noted::Written(&shared))?;
        Ok((known, noted))
    })
    .await?;
    (pending.brief.known, pending.brief.notes) = (known, noted);
    let answer = tasks
        .within(None, Some(&chat.link), start, |handle| async move {
            let runner = calls.runner(calls.gated(tasks, Some(&handle), None));
            if choice.prose() {
                let sketches = sketches(calls, title);
                let drawing: Arc<dyn LiveTools> = Arc::<dyn Sketches>::clone(&sketches);
                let whole = Chat {
                    title: utf16::take(question, LONGEST_QUESTION).into_owned(),
                    question: message_text(&chat.message),
                    history: history::history(&chat.earlier),
                    about: pending.brief.about.clone(),
                    several: false,
                    known: pending.brief.known.clone(),
                    notes: pending.brief.notes.clone(),
                    passages: pending.brief.excerpts.clone(),
                    aloud: None,
                    drawing: Some(Drawing(drawing)),
                };
                let written = S::AiModels::run_chat::<Ports<S>>(&runner, choice, whole, operation).await;
                let mut answer = S::AiModels::prose(pending, written)?;
                let mut ledger = open_ledger(ledger);
                settle_prose(&mut answer, &mut ledger);
                ledger.pictures = sketches.pictures();
                return Ok(answer);
            }
            let brief = &pending.brief;
            let mut drafted = S::AiModels::run_answer::<Ports<S>>(&runner, choice, "ask", brief, None, operation).await;
            if let Ok(draft) = &mut drafted {
                settle_draft(draft, &mut open_ledger(ledger));
            }
            S::AiModels::finish(pending, drafted, true)
        })
        .await?;
    Ok(answer)
}

fn asked(input: &AskInput, in_chat: bool) -> Result<(String, Option<String>), Stop> {
    let plain = |text: &str| {
        let text = utf16::trim(text);
        if in_chat {
            text.replace('\n', " ")
        } else {
            text.to_owned()
        }
    };
    let longest = if in_chat { LONGEST_MESSAGE } else { LONGEST_QUESTION };
    let question = plain(&input.question);
    let mut previous = input.previous.as_deref().map(plain).filter(|p| !p.is_empty());
    if in_chat {
        previous = previous.map(|p| utf16::take(&p, LONGEST_QUESTION).into_owned());
    }
    let control = |text: &str| text.chars().any(utf16::is_iso_control);
    let noted = input.note_id.as_deref().map(utf16::utf16_len);
    if noted.is_some_and(|n| !(1..=256).contains(&n))
        || !(2..=longest).contains(&utf16::utf16_len(&question))
        || control(&question)
        || previous
            .as_deref()
            .is_some_and(|p| utf16::utf16_len(p) > LONGEST_QUESTION || control(p))
    {
        return Err(refused("invalid_question"));
    }
    Ok((question, previous))
}

pub(super) fn named(operation: &mut Option<String>) -> wordperch_store::Result<&str> {
    let id = wordperch_store::uuid()?;
    Ok(operation.get_or_insert(id))
}

pub(super) async fn ask<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    book: &str,
    mut input: AskInput,
    chat: Option<InChat<'_>>,
) -> Result<AskAnswer, Stop> {
    let (question, previous) = asked(&input, chat.is_some())?;
    let (title, edition, scope) = scope_of(api, reader, book).await?;
    let task = if input.note_id.is_some() { "explain" } else { "ask" };
    let (requested, picked) = (input.choice.clone(), input.model.as_deref());
    let choice = choose(api, reader, Some(book), task, requested, picked).await?;
    if let Some(choice) = choice.as_ref().filter(|_| reader.device.is_some()) {
        let operation = named(&mut input.operation_id)?;
        lent::begin(api, reader, operation, choice.gate().route.by_use).await?;
    }
    let parts = if choice.is_none() && input.note_id.is_none() {
        asking::built_parts(&question, &scope)
    } else {
        Vec::new()
    };
    let tasks = choice.as_ref().map(|_| running::tasks(api)).transpose()?;
    let calls = Calls {
        api: Arc::clone(api),
        reader: reader.clone(),
        book: book.to_owned(),
        edition,
        scope: Arc::new(scope),
        note: input.note_id.clone(),
    };
    let (scope, operation) = (&calls.scope, input.operation_id.as_deref());
    let mut answer = if let Some(note) = &input.note_id {
        let asked = asking::explain_note(scope, note, &question);
        answered(&calls, tasks.as_ref(), asked, choice.as_ref(), (task, None, operation)).await?
    } else if let Some(first) = parts.first() {
        let text = asking::ask(scope, &question, previous.as_deref());
        let text = answered(&calls, None, text, None, (task, None, None)).await?;
        if text.empty.is_some() {
            AskAnswer::new(&question, scope.up_to, first.title.clone())
        } else {
            text
        }
    } else if let (Some(choice), Some(tasks), Some(chat)) = (&choice, &tasks, chat) {
        let asked = (title.as_str(), question.as_str(), previous.as_deref());
        conversation(&calls, tasks, choice, chat, asked).await?
    } else {
        let asked = if choice.is_some() {
            Asked::Pending(Box::new(asking::for_model(scope, &question, previous.as_deref())))
        } else {
            asking::ask(scope, &question, previous.as_deref())
        };
        answered(&calls, tasks.as_ref(), asked, choice.as_ref(), (task, None, operation)).await?
    };
    answer.book_title = title;
    answer.parts = parts;
    if choice.is_some() {
        with_book_titled(api, reader, book).await?;
    }
    let (b, note) = (book.to_owned(), input.note_id.clone());
    let (up_to, edition) = (answer.up_to, calls.edition.clone());
    let scope = Arc::clone(&calls.scope);
    write_current(api, reader, move |tx, user, now| {
        S::AiModels::recheck(tx, user, Some(&b), choice.as_ref())?;
        S::AiAsking::check_scope::<Ports<S>>(tx, user, &b, &edition, &scope, note.as_deref())?;
        S::AiAsking::record_ask::<Ports<S>>(tx, user, &b, &question, up_to, now)
    })
    .await?;
    Ok(answer)
}

async fn ask_route<S: Services>(
    api: &Arc<Api<S>>,
    call: &mut Call,
    book: String,
    display: bool,
) -> Result<Response, Stop> {
    let (token, input): (_, AskInput) = write_request(api, call, display, "invalid_question").await?;
    let reader = reader(api, token, display).await?;
    Ok(ok(&ask(api, &reader, &book, input, None).await?))
}

#[cfg(test)]
mod tests;
