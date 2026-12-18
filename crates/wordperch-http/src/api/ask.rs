//! Ask, Word and X-Ray's person view (M8 slice 7b, Kotlin `AssistantRoutes.kt` and the TV's twins in
//! `DisplayRoutes.kt`, `Library.ask`, `wordForReader` and `xrayPerson`), and the answers a conversation's Ask,
//! Explain and Words modes write with them (`ThreadAnswers.kt`).
//!
//! Rust's with the rest of Intelligence (see [`super::Intelligence`], on by default since S9): Rust answers these
//! unless `WORDPERCH_RUST_INTELLIGENCE=off` or a local model leaves them to Kotlin. A reader's own AI account writes the answer when
//! they chose it, each model call one AI task through the gate ([`super::running`]); otherwise the answer is the
//! book's own: the passages, the built views and the dictionary.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use axum::extract::Request;
use axum::http::Method;
use axum::http::request::Parts;
use axum::response::Response;
use serde::Deserialize;
use serde_json::Value;
use wordperch_accounts::reader as accounts;
use wordperch_accounts::{Error, now};
use wordperch_domain::intelligence::ask::{self as asking, AskAnswer, Asked};
use wordperch_domain::intelligence::scope::Scope;
use wordperch_domain::intelligence::words::{Dictionary, Lookup, WordInput, WordLocation, WordLookup};
use wordperch_domain::intelligence::xray;
use wordperch_domain::{kotlin, thrown};
use wordperch_intelligence::assistant::models::{self, Choice};
use wordperch_intelligence::assistant::offer::{self, Bound, Offer};
use wordperch_intelligence::assistant::{self as intelligence, KOTLIN_ANSWERS};
use wordperch_intelligence::gate;
use wordperch_intelligence::tasks::store::{Link, Start, Tasks};

use super::Api;
use super::account::{Call, Private, Stop, early, finish, ok, token, trusted, untrusted};
use super::book::with_book_titled;
use super::catalog::{Reader, reader};
use super::edition::permitted;
use super::reading::param;
use super::running::{self, Calls};

/// One route; `display` for a paired TV's twin. A TV has no Word.
#[derive(Debug, Clone)]
pub(super) enum Route {
    Ask { book: String, display: bool },
    Word { book: String },
    Person { book: String, display: bool },
    Describe { book: String, display: bool },
}

/// `local` is the path after `/api/v2/`.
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

/// Answers a route, or gives the request back for Kotlin.
pub(super) async fn serve(api: &Arc<Api>, request: Request, route: Route) -> Result<Response, Request> {
    let (parts, body) = request.into_parts();
    let mut call = Call { parts, body };
    if api.config.local_model {
        return Err(call.back());
    }
    let result = match route {
        Route::Ask { book, display } => ask_route(api, &mut call, book, display).await,
        Route::Word { book } => word_route(api, &mut call, book).await,
        Route::Person { book, display } => person_route(api, &call.parts, book, display).await,
        Route::Describe { book, display } => describe_route(api, &mut call, book, display).await,
    };
    let result = result.map_err(|stop| match stop {
        Stop::Fail(Error::Failure(KOTLIN_ANSWERS)) => Stop::Forward,
        stop => stop,
    });
    finish(call, Private::Before, result)
}

/// `AskRequest`.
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

/// `WordRequest`.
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

/// `WordLocation`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Location {
    edition: String,
    href: String,
    start: i32,
    end: i32,
}

/// `XrayDescription`: the offer the person view made, taken up.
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

/// `trustedMutation`, the library and a TV's cookie, then the body: all before the reply is private.
async fn write_request<T: serde::de::DeserializeOwned>(
    api: &Arc<Api>,
    call: &mut Call,
    display: bool,
) -> Result<(Option<String>, T), Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    let token = early(token(api, &call.parts, display).await)?;
    let input = call.json(4096).await?;
    Ok((token, input))
}

/// `block` on a read of the store, once the reader is still signed in the same way (`stillCurrent`).
async fn read_current<T: Send + 'static>(
    api: &Arc<Api>,
    reader: &Reader,
    block: impl FnOnce(&rusqlite::Connection, &str) -> wordperch_accounts::Result<T> + Send + 'static,
) -> Result<T, Stop> {
    let (g, c) = (reader.grant.clone(), reader.connection.clone());
    Ok(api
        .db(move |store| {
            store.read(|db| {
                if !accounts::still_current(db, &g, &c, now())? {
                    return Err(Error::Failure("sign_in_required"));
                }
                block(db, &g.id)
            })
        })
        .await?)
}

/// `block` in a transaction, once the reader is still signed in the same way.
async fn write_current(
    api: &Arc<Api>,
    reader: &Reader,
    block: impl FnOnce(&rusqlite::Connection, &str, i64) -> wordperch_accounts::Result<()> + Send + 'static,
) -> Result<(), Stop> {
    let (g, c) = (reader.grant.clone(), reader.connection.clone());
    Ok(api
        .db(move |store| {
            store.write(|tx| {
                let now = now();
                if !accounts::still_current(tx, &g, &c, now)? {
                    return Err(Error::Failure("sign_in_required"));
                }
                block(tx, &g.id, now)
            })
        })
        .await?)
}

/// The book's title, the reader's edition of it (prepared now if they have none) and their scope in it.
async fn scope_of(api: &Arc<Api>, reader: &Reader, book: &str) -> Result<(String, String, Scope), Stop> {
    let title = with_book_titled(api, reader, book).await?;
    let edition = super::books::edition(api, reader, book).await?;
    let (e, b) = (edition.clone(), book.to_owned());
    let scope = read_current(api, reader, move |db, user| intelligence::read_scope(db, user, &e, &b)).await?;
    Ok((title, edition, scope))
}

/// `modelChoice(...)?.picking(reader, picked)`: the reader's account for `task` on `book`, as `requested` names it or
/// their settings say, on the model they picked for this answer; `None` for the book's own answer.
async fn choose(
    api: &Arc<Api>,
    reader: &Reader,
    book: &str,
    task: &'static str,
    requested: Option<String>,
    picked: Option<&str>,
) -> Result<Option<Choice>, Stop> {
    let routes = running::routes(api).await?;
    let b = book.to_owned();
    let choice = read_current(api, reader, move |db, user| {
        models::resolve(db, user, &b, task, requested.as_deref(), &routes)
    })
    .await?;
    Ok(choice.map(|c| c.picking(&reader.grant.id, picked)))
}

/// The checks after a model answered: the reader still signed in the same way, their choice still standing and the
/// scope the answer was made from still theirs (`requireChoice`, `checkScope`).
async fn checked(api: &Arc<Api>, calls: &Calls, choice: Option<&Choice>) -> Result<(), Stop> {
    let (book, edition, scope, choice) = (
        calls.book.clone(),
        calls.edition.clone(),
        Arc::clone(&calls.scope),
        choice.cloned(),
    );
    read_current(api, &calls.reader, move |db, user| {
        models::recheck(db, user, &book, choice.as_ref())?;
        intelligence::check_scope(db, user, &book, &edition, &scope, None)
    })
    .await
}

/// `answerQuestion`: the answer, written by `choice`'s model when it is pending and one was chosen. `task` is the
/// capability it runs as and `subject` the person X-Ray describes.
async fn answered(
    calls: &Calls,
    tasks: Option<&Arc<Tasks>>,
    asked: Asked,
    choice: Option<&Choice>,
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
    let drafted = runner.answer(choice, task, &pending.brief, subject, operation).await;
    Ok(models::finish(pending, drafted, false)?)
}

/// A conversation's Ask (Kotlin's `strict`) on the reader's account: the whole answer is one task joining the
/// conversation, the model's call within it. In prose where the account writes prose; a structured answer otherwise.
async fn conversation(
    calls: &Calls,
    tasks: &Arc<Tasks>,
    choice: &Choice,
    link: &Link,
    (question, previous, operation): (&str, Option<&str>, Option<&str>),
) -> Result<AskAnswer, Stop> {
    if !running::RUNS {
        return Err(refused(gate::run_refusal(Some(choice.route.id()))));
    }
    let id = match operation {
        Some(id) => id.to_owned(),
        None => wordperch_accounts::uuid()?,
    };
    let mut start = Start::new(
        Some(calls.reader.grant.id.clone()),
        id,
        gate::kind("ask", false),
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
                    let written = runner.prose(choice, &pending.brief, operation).await;
                    models::prose(*pending, written)
                }
                Asked::Pending(pending) => {
                    let drafted = runner.answer(choice, "ask", &pending.brief, None, operation).await;
                    models::finish(*pending, drafted, true)
                }
            }
        })
        .await?;
    Ok(answer)
}

/// `Library.ask`: the question checked, the book's built view, or the passages' answer written by the reader's account
/// when they chose one, and the question kept in the reader's Ask history. `link` is the conversation a strict answer
/// (Kotlin's `strict`, the model's words or nothing) runs in.
pub(super) async fn ask(
    api: &Arc<Api>,
    reader: &Reader,
    book: &str,
    input: AskInput,
    link: Option<&Link>,
) -> Result<AskAnswer, Stop> {
    let question = kotlin::trim(&input.question).to_owned();
    let previous = input
        .previous
        .as_deref()
        .map(kotlin::trim)
        .filter(|p| !p.is_empty())
        .map(str::to_owned);
    let control = |text: &str| text.chars().any(kotlin::is_iso_control);
    if input
        .note_id
        .as_deref()
        .is_some_and(|n| !(1..=256).contains(&kotlin::utf16_len(n)))
        || !(2..=300).contains(&kotlin::utf16_len(&question))
        || control(&question)
        || previous
            .as_deref()
            .is_some_and(|p| kotlin::utf16_len(p) > 300 || control(p))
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
    let (b, note, up_to, edition) = (
        book.to_owned(),
        input.note_id.clone(),
        answer.up_to,
        calls.edition.clone(),
    );
    let scope = Arc::clone(&calls.scope);
    write_current(api, reader, move |tx, user, now| {
        models::recheck(tx, user, &b, choice.as_ref())?;
        intelligence::check_scope(tx, user, &b, &edition, &scope, note.as_deref())?;
        intelligence::record_ask(tx, user, &b, &question, up_to, now)
    })
    .await?;
    Ok(answer)
}

/// `POST /books/{id}/ask` and its TV twin.
async fn ask_route(api: &Arc<Api>, call: &mut Call, book: String, display: bool) -> Result<Response, Stop> {
    permitted(api, &call.parts, |p| p.intelligence).await?;
    let (token, input): (_, AskInput) = write_request(api, call, display).await?;
    let reader = reader(api, token, display).await?;
    Ok(ok(&ask(api, &reader, &book, input, None).await?))
}

/// `LocalDictionary.at(WORDPERCH_DICTIONARY)`: the operator's dictionary, read once. Kotlin reads it before the word's
/// own checks. One that can't be read fails with Java's exception and is read again next time: bytes that aren't
/// UTF-8 are `MalformedInputException` (`Input length = n`), a file that won't open names its path.
pub(super) fn dictionary() -> Result<Option<Arc<Dictionary>>, Stop> {
    static LOADED: Mutex<Option<HashMap<String, Option<Arc<Dictionary>>>>> = Mutex::new(None);
    let Some(path) = std::env::var("WORDPERCH_DICTIONARY")
        .ok()
        .filter(|p| !kotlin::is_blank(p))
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

/// `wordForReader`: the word's places in what the reader has read, the dictionary's definition when it has one, and
/// the reader's account's definition and translation when they chose one. `link` is the conversation it answers.
pub(super) async fn word(
    api: &Arc<Api>,
    reader: &Reader,
    book: &str,
    input: WordRequest,
    dictionary: Option<Arc<Dictionary>>,
    link: Option<&Link>,
) -> Result<WordLookup, Stop> {
    let length = |text: &Option<String>| text.as_deref().map_or(0, kotlin::utf16_len);
    if kotlin::utf16_len(&input.word) > 80
        || length(&input.sentence) > 2000
        || length(&input.translate_to) > 8
        || input
            .operation_id
            .as_deref()
            .is_some_and(|o| !wordperch_study::is_uuid(o))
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
        let reply = runner.word(&choice, &word, &sentence, None, key.as_deref()).await;
        models::looked_up(|r| lookup.defined(r), reply)?;
    }
    if let Some((word, sentence, language)) = lookup.translate(true) {
        // A combined lookup performs two tasks: the translation never reuses the definition's receipt.
        let operation = key.as_deref().map(|key| {
            if define {
                wordperch_domain::java::name_uuid(format!("translate:{key}").as_bytes())
            } else {
                key.to_owned()
            }
        });
        let reply = runner
            .word(&choice, &word, &sentence, Some(language), operation.as_deref())
            .await;
        models::looked_up(|r| lookup.translated(r), reply)?;
    }
    with_book_titled(api, reader, book).await?;
    checked(api, &calls, Some(&choice)).await?;
    Ok(lookup.out)
}

/// `POST /books/{id}/word`: Define and Translate a word the reader picked.
async fn word_route(api: &Arc<Api>, call: &mut Call, book: String) -> Result<Response, Stop> {
    let (token, input): (_, WordRequest) = write_request(api, call, false).await?;
    let dictionary = dictionary()?;
    let reader = reader(api, token, false).await?;
    Ok(ok(&word(api, &reader, &book, input, dictionary, None).await?))
}

/// `xrayPerson`: the name checked, then their mentions up to the reader's place, with the offer to describe them
/// when the reader's account would. `describe` takes up an offer: only one this process made for the same session,
/// person, reading and choice is, and the description is the account's answer to "Who is …?".
async fn person(
    api: &Arc<Api>,
    token: Option<String>,
    display: bool,
    book: &str,
    name: &str,
    describe: Option<Description>,
) -> Result<Value, Stop> {
    let clean = kotlin::trim(name).to_owned();
    if !(2..=80).contains(&kotlin::utf16_len(&clean)) || clean.chars().any(kotlin::is_iso_control) {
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

/// The offer for the person named `clean`, bound to the reader's session, their reading and their choice.
fn offer_for(calls: &Calls, choice: &Choice, clean: &str) -> Result<Offer, Stop> {
    let last = calls
        .scope
        .passages
        .last()
        .ok_or(Error::Internal("a person counted with no passages"))?;
    let grant = &calls.reader.grant;
    let session = offer::session(&grant.id, grant.display, &grant.session()?);
    let bound = Bound {
        session: &session,
        book: &calls.book,
        name: clean,
        edition: &calls.edition,
        href: &last.href,
        end: last.end,
        profile: &choice.profile(),
        preferences: choice.gate.preferences,
        privacy: choice.gate.book,
    };
    Ok(offer::offer(choice.model(), &bound))
}

/// The description an offer was taken up for: the account's answer about them, or nothing when there is none.
async fn described(
    api: &Arc<Api>,
    calls: &Calls,
    choice: &Choice,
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

/// `GET /books/{id}/xray/person?name=` and its TV twin.
async fn person_route(api: &Arc<Api>, parts: &Parts, book: String, display: bool) -> Result<Response, Stop> {
    permitted(api, parts, |p| p.intelligence).await?;
    let token = early(token(api, parts, display).await)?;
    let name = param(parts, "name")?.unwrap_or_default();
    Ok(ok(&person(api, token, display, &book, &name, None).await?))
}

/// `POST /books/{id}/xray/person` and its TV twin: the person described, as the view offered.
async fn describe_route(api: &Arc<Api>, call: &mut Call, book: String, display: bool) -> Result<Response, Stop> {
    permitted(api, &call.parts, |p| p.intelligence).await?;
    let (token, input): (_, Description) = write_request(api, call, display).await?;
    if !wordperch_study::is_uuid(&input.operation_id) {
        return Err(refused("invalid_xray"));
    }
    let name = input.name.clone();
    Ok(ok(&person(api, token, display, &book, &name, Some(input)).await?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn routes_are_matched_as_ktor_matches_them() {
        let post = &Method::POST;
        assert!(matches!(
            route(post, "books/b/ask"),
            Some(Route::Ask { display: false, .. })
        ));
        assert!(matches!(
            route(post, "display/books/b/ask"),
            Some(Route::Ask { display: true, .. })
        ));
        assert!(matches!(route(post, "books/a%20b/word"), Some(Route::Word { book }) if book == "a b"));
        assert!(matches!(
            route(&Method::GET, "display/books/b/xray/person"),
            Some(Route::Person { display: true, .. })
        ));
        assert!(matches!(
            route(post, "books/b/xray/person"),
            Some(Route::Describe { .. })
        ));
        for (method, path) in [
            (post, "display/books/b/word"),
            (&Method::GET, "books/b/ask"),
            (post, "books/b/study"),
            (post, "books/b/c/ask"),
        ] {
            assert!(route(method, path).is_none(), "{path}");
        }
    }
}
