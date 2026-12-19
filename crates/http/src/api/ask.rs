use crate::hosts::{Choice, Tasks};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use wordperch_accounts_api::reader::Reader as _;
use wordperch_intelligence_api::assistant::asking::AskingCalls as _;
use wordperch_intelligence_api::assistant::models::{Choice as _, ModelsCalls as _};
use wordperch_intelligence_api::assistant::offer::{Bound, Offer, OfferCalls as _};
use wordperch_intelligence_api::assistant::scope::ScopeCalls as _;
use wordperch_intelligence_api::gate::ledger::LedgerCalls as _;
use wordperch_intelligence_api::providers::routes::AccountRoute as _;
use wordperch_intelligence_api::tasks::store::{Link, Start, Tasks as _};

use axum::extract::Request;
use axum::http::Method;
use axum::http::request::Parts;
use axum::response::Response;
use serde::Deserialize;
use serde_json::Value;
use wordperch_core::{thrown, utf16};
use wordperch_intelligence_api::rules::ask::{AskAnswer, Asked};
use wordperch_intelligence_api::rules::scope::Scope;
use wordperch_intelligence_api::rules::words::{Dictionary, Lookup, WordInput, WordLocation, WordLookup};
use wordperch_intelligence_api::rules::{ask as asking, xray};
use wordperch_store::{Error, now};

use super::Api;
use super::account::{Call, Private, Stop, early, finish, ok, token, trusted, untrusted};
use super::book::with_book_titled;
use super::catalog::{Reader, reader};
use super::edition::permitted;
use super::reading::param;
use super::running::{self, Calls};
use crate::{Ports, Services};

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
) -> Result<(Option<String>, T), Stop> {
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

async fn choose<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    book: &str,
    task: &'static str,
    requested: Option<String>,
    picked: Option<&str>,
) -> Result<Option<Choice<S>>, Stop> {
    let routes = running::routes(api).await?;
    let b = book.to_owned();
    let choice = read_current(api, reader, move |db, user| {
        S::AiModels::resolve(db, user, &b, task, requested.as_deref(), &routes)
    })
    .await?;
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
        S::AiModels::recheck(db, user, &book, choice.as_ref())?;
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
    Ok(S::AiModels::finish(pending, drafted, false)?)
}

async fn conversation<S: Services>(
    calls: &Calls<S>,
    tasks: &Arc<Tasks<S>>,
    choice: &Choice<S>,
    link: &Link,
    (question, previous, operation): (&str, Option<&str>, Option<&str>),
) -> Result<AskAnswer, Stop> {
    if !running::RUNS {
        return Err(refused(wordperch_intelligence_api::gate::run_refusal(Some(
            choice.route().id(),
        ))));
    }
    let id = match operation {
        Some(id) => id.to_owned(),
        None => wordperch_store::uuid()?,
    };
    let mut start = Start::new(
        Some(calls.reader.grant.id.clone()),
        id,
        S::AiLedger::kind("ask", false),
        question,
    );
    start.book = Some(calls.book.clone());
    start.provider = Some(choice.provider());
    let answer = tasks
        .within(None, Some(link), start, |handle| async move {
            let runner = calls.runner(calls.gated(tasks, Some(&handle), None));
            match asking::ask(&calls.scope, question, previous) {
                Asked::Done(answer) => Ok(*answer),
                Asked::Pending(pending) if choice.prose() => {
                    let written = S::AiModels::run_prose::<Ports<S>>(&runner, choice, &pending.brief, operation).await;
                    S::AiModels::prose(*pending, written)
                }
                Asked::Pending(pending) => {
                    let drafted =
                        S::AiModels::run_answer::<Ports<S>>(&runner, choice, "ask", &pending.brief, None, operation)
                            .await;
                    S::AiModels::finish(*pending, drafted, true)
                }
            }
        })
        .await?;
    Ok(answer)
}

pub(super) async fn ask<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    book: &str,
    input: AskInput,
    link: Option<&Link>,
) -> Result<AskAnswer, Stop> {
    let question = utf16::trim(&input.question).to_owned();
    let previous = input
        .previous
        .as_deref()
        .map(utf16::trim)
        .filter(|p| !p.is_empty())
        .map(str::to_owned);
    let control = |text: &str| text.chars().any(utf16::is_iso_control);
    if input
        .note_id
        .as_deref()
        .is_some_and(|n| !(1..=256).contains(&utf16::utf16_len(n)))
        || !(2..=300).contains(&utf16::utf16_len(&question))
        || control(&question)
        || previous
            .as_deref()
            .is_some_and(|p| utf16::utf16_len(p) > 300 || control(p))
    {
        return Err(refused("invalid_question"));
    }
    let (title, edition, scope) = scope_of(api, reader, book).await?;
    let parts = if input.note_id.is_none() {
        asking::built_parts(&question, &scope)
    } else {
        Vec::new()
    };
    let task = if input.note_id.is_some() { "explain" } else { "ask" };
    let choice = if parts.is_empty() {
        choose(api, reader, book, task, input.choice.clone(), input.model.as_deref()).await?
    } else {
        None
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
    } else if let (Some(choice), Some(tasks), Some(link)) = (&choice, &tasks, link) {
        let asked = (question.as_str(), previous.as_deref(), operation);
        conversation(&calls, tasks, choice, link, asked).await?
    } else {
        let asked = asking::ask(scope, &question, previous.as_deref());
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
        S::AiModels::recheck(tx, user, &b, choice.as_ref())?;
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
    permitted(api, &call.parts, |p| p.intelligence).await?;
    let (token, input): (_, AskInput) = write_request(api, call, display, "invalid_question").await?;
    let reader = reader(api, token, display).await?;
    Ok(ok(&ask(api, &reader, &book, input, None).await?))
}

pub(super) fn dictionary() -> Result<Option<Arc<Dictionary>>, Stop> {
    static LOADED: Mutex<Option<HashMap<String, Option<Arc<Dictionary>>>>> = Mutex::new(None);
    let Some(path) = std::env::var("WORDPERCH_DICTIONARY")
        .ok()
        .filter(|p| !utf16::is_blank(p))
    else {
        return Ok(None);
    };
    let mut loaded = LOADED.lock().unwrap_or_else(PoisonError::into_inner);
    let loaded = loaded.get_or_insert_with(HashMap::new);
    if let Some(found) = loaded.get(&path) {
        return Ok(found.clone());
    }
    let file = std::path::Path::new(&path);
    let read = if file.is_file() {
        let fail = |message: String| Stop::Fail(Error::Unhandled(message));
        let bytes = std::fs::read(file).map_err(|_| fail(path.clone()))?;
        let text = String::from_utf8(bytes).map_err(|e| {
            let length = thrown::malformed_utf8(e.as_bytes()).unwrap_or(1);
            fail(format!("Input length = {length}"))
        })?;
        Some(Arc::new(Dictionary::read(&text)))
    } else {
        None
    };
    loaded.insert(path, read.clone());
    Ok(read)
}

pub(super) async fn word<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    book: &str,
    input: WordRequest,
    dictionary: Option<Arc<Dictionary>>,
    link: Option<&Link>,
) -> Result<WordLookup, Stop> {
    let length = |text: &Option<String>| text.as_deref().map_or(0, utf16::utf16_len);
    if utf16::utf16_len(&input.word) > 80
        || length(&input.sentence) > 2000
        || length(&input.translate_to) > 8
        || input
            .operation_id
            .as_deref()
            .is_some_and(|o| !wordperch_core::reading::shared::is_uuid(o))
        || input.location.is_some() && (input.operation_id.is_none() || input.sentence.is_some())
    {
        return Err(refused("invalid_word"));
    }
    let (_, edition, scope) = scope_of(api, reader, book).await?;
    let choice = choose(api, reader, book, "word", input.choice.clone(), input.model.as_deref()).await?;
    let (key, define) = (input.operation_id.clone(), input.define);
    let asked = WordInput {
        word: input.word,
        sentence: input.sentence,
        translate_to: input.translate_to,
        define,
        location: input.location.map(|l| WordLocation {
            edition: l.edition,
            href: l.href,
            start: l.start,
            end: l.end,
        }),
    };
    let model = choice.is_some();
    let mut lookup = Lookup::start(&scope, Some(&edition), &asked, dictionary.as_deref(), model).map_err(refused)?;
    let calls = Calls {
        api: Arc::clone(api),
        reader: reader.clone(),
        book: book.to_owned(),
        edition,
        scope: Arc::new(scope),
        note: None,
    };
    let Some(choice) = choice else {
        lookup.translate(false);
        checked(api, &calls, None).await?;
        return Ok(lookup.out);
    };
    let tasks = running::tasks(api)?;
    let runner = calls.runner(calls.gated(&tasks, None, link));
    if let Some((word, sentence)) = lookup.define().map(|(w, s)| (w.to_owned(), s.to_owned())) {
        let reply = S::AiModels::run_word::<Ports<S>>(&runner, &choice, &word, &sentence, None, key.as_deref()).await;
        S::AiModels::looked_up(|r| lookup.defined(r), reply)?;
    }
    if let Some((word, sentence, language)) = lookup.translate(true) {
        let operation = key.as_deref().map(|key| {
            if define {
                wordperch_core::java::name_uuid(format!("translate:{key}").as_bytes())
            } else {
                key.to_owned()
            }
        });
        let reply =
            S::AiModels::run_word::<Ports<S>>(&runner, &choice, &word, &sentence, Some(language), operation.as_deref())
                .await;
        S::AiModels::looked_up(|r| lookup.translated(r), reply)?;
    }
    with_book_titled(api, reader, book).await?;
    checked(api, &calls, Some(&choice)).await?;
    Ok(lookup.out)
}

async fn word_route<S: Services>(api: &Arc<Api<S>>, call: &mut Call, book: String) -> Result<Response, Stop> {
    let (token, input): (_, WordRequest) = write_request(api, call, false, "invalid_word").await?;
    let dictionary = dictionary()?;
    let reader = reader(api, token, false).await?;
    Ok(ok(&word(api, &reader, &book, input, dictionary, None).await?))
}

async fn person<S: Services>(
    api: &Arc<Api<S>>,
    token: Option<String>,
    display: bool,
    book: &str,
    name: &str,
    describe: Option<Description>,
) -> Result<Value, Stop> {
    let clean = utf16::trim(name).to_owned();
    if !(2..=80).contains(&utf16::utf16_len(&clean)) || clean.chars().any(utf16::is_iso_control) {
        return Err(refused("invalid_xray"));
    }
    let reader = reader(api, token, display).await?;
    let (_, edition, scope) = scope_of(api, &reader, book).await?;
    let person = xray::xray_person(&scope, &clean);
    let choice = if person.total > 0 {
        choose(api, &reader, book, "xray", None, None).await?
    } else {
        None
    };
    let mut out = serde_json::to_value(&person).map_err(|_| Error::Internal("the person couldn't be written"))?;
    let (about, offered) = match (choice, describe) {
        (None, Some(_)) => return Err(refused("intelligence_conflict")),
        (None, None) => (Value::Null, Value::Null),
        (Some(choice), describe) => {
            let calls = Calls {
                api: Arc::clone(api),
                reader,
                book: book.to_owned(),
                edition,
                scope: Arc::new(scope),
                note: None,
            };
            let made = offer_for(&calls, &choice, &clean)?;
            match describe {
                None => (Value::Null, serde_json::to_value(&made).unwrap_or_default()),
                Some(request) if request.offer != made => return Err(refused("intelligence_conflict")),
                Some(request) => {
                    let about = described(api, &calls, &choice, (&clean, person.kind), &request.operation_id).await?;
                    (about, Value::Null)
                }
            }
        }
    };
    if let Value::Object(map) = &mut out {
        map.insert("about".into(), about);
        map.insert("offer".into(), offered);
    }
    Ok(out)
}

fn offer_for<S: Services>(calls: &Calls<S>, choice: &Choice<S>, clean: &str) -> Result<Offer, Stop> {
    let last = calls
        .scope
        .passages
        .last()
        .ok_or(Error::Internal("a person counted with no passages"))?;
    let grant = &calls.reader.grant;
    let session = S::AiOffer::session(&grant.id, grant.display, &grant.session()?);
    let bound = Bound {
        session: &session,
        book: &calls.book,
        name: clean,
        edition: &calls.edition,
        href: &last.href,
        end: last.end,
        profile: &choice.profile(),
        preferences: choice.gate().preferences,
        privacy: choice.gate().book,
    };
    Ok(S::AiOffer::offer(choice.model(), &bound))
}

async fn described<S: Services>(
    api: &Arc<Api<S>>,
    calls: &Calls<S>,
    choice: &Choice<S>,
    (clean, kind): (&str, &str),
    operation: &str,
) -> Result<Value, Stop> {
    let question = if kind == "place" {
        format!("What is {clean}?")
    } else {
        format!("Who is {clean}?")
    };
    let tasks = running::tasks(api)?;
    let asked = asking::ask(&calls.scope, &question, None);
    let about = answered(
        calls,
        Some(&tasks),
        asked,
        Some(choice),
        ("xray", Some(clean), Some(operation)),
    )
    .await?;
    with_book_titled(api, &calls.reader, &calls.book).await?;
    checked(api, calls, Some(choice)).await?;
    Ok(if about.empty.is_none() {
        serde_json::to_value(&about).map_err(|_| Error::Internal("the description couldn't be written"))?
    } else {
        Value::Null
    })
}

async fn person_route<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    book: String,
    display: bool,
) -> Result<Response, Stop> {
    permitted(api, parts, |p| p.intelligence).await?;
    let token = early(token(api, parts, display).await)?;
    let name = param(parts, "name").unwrap_or_default();
    Ok(ok(&person(api, token, display, &book, &name, None).await?))
}

async fn describe_route<S: Services>(
    api: &Arc<Api<S>>,
    call: &mut Call,
    book: String,
    display: bool,
) -> Result<Response, Stop> {
    permitted(api, &call.parts, |p| p.intelligence).await?;
    let (token, input): (_, Description) = write_request(api, call, display, "invalid_xray").await?;
    if !wordperch_core::reading::shared::is_uuid(&input.operation_id) {
        return Err(refused("invalid_xray"));
    }
    let name = input.name.clone();
    Ok(ok(&person(api, token, display, &book, &name, Some(input)).await?))
}

#[cfg(test)]
mod tests;
