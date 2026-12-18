//! Ask, Word and X-Ray's person view (M8 slice 7b, Kotlin `AssistantRoutes.kt` and the TV's twins in
//! `DisplayRoutes.kt`, `Library.ask`, `wordForReader` and `xrayPerson`), and the answers a conversation's Ask,
//! Explain and Words modes write with them (`ThreadAnswers.kt`).
//!
//! Built dark with the rest of Intelligence (see [`super::Intelligence`]): Rust answers these only while no model
//! can: this server runs none (no local model) and no reader can have an AI account (none listed, readers' OpenCode
//! off). Every answer is then the book's own: the passages, the built views and the dictionary. Where a model could
//! answer, Kotlin answers.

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
use wordperch_domain::kotlin;
use wordperch_intelligence::assistant::{self as intelligence, KOTLIN_ANSWERS};

use super::Api;
use super::account::{Call, Private, Stop, early, finish, ok, token, trusted, untrusted};
use super::book::with_book_titled;
use super::catalog::{Reader, reader};
use super::edition::permitted;
use super::reading::param;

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
    if api.config.local_model || super::ai::accounts_possible(api).await {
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
    #[allow(dead_code, reason = "the task a model's answer runs as")]
    pub operation_id: Option<String>,
    #[serde(default)]
    #[allow(dead_code, reason = "the model picked in the chat, for an account")]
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
    #[allow(dead_code, reason = "the model picked in the chat, for an account")]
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
    #[allow(
        dead_code,
        reason = "only an offer this server made is taken up, and it makes none without a model"
    )]
    offer: Offer,
    operation_id: String,
}

/// `XrayOffer`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
#[allow(dead_code, reason = "read only to refuse it")]
struct Offer {
    model: String,
    proof: String,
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

/// What a model would have added had one answered: here, none.
fn unwritten(asked: Asked) -> AskAnswer {
    match asked {
        Asked::Done(answer) => *answer,
        Asked::Pending(pending) => (*pending).without_model(),
    }
}

/// `Library.ask` where no model answers: the question checked, the book's built view or the passages' answer, and
/// the question kept in the reader's Ask history. A conversation's Ask (Kotlin's `strict`) answers the same way here:
/// only an answer a model joins differs.
pub(super) async fn ask(api: &Arc<Api>, reader: &Reader, book: &str, input: AskInput) -> Result<AskAnswer, Stop> {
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
    if parts.is_empty() {
        let requested = input.choice.clone();
        read_current(api, reader, move |db, user| {
            intelligence::no_model(db, user, task, requested.as_deref())
        })
        .await?;
    }
    let mut answer = if let Some(note) = &input.note_id {
        unwritten(asking::explain_note(&scope, note, &question))
    } else if let Some(first) = parts.first() {
        let text = unwritten(asking::ask(&scope, &question, previous.as_deref()));
        if text.empty.is_some() {
            AskAnswer::new(&question, scope.up_to, first.title.clone())
        } else {
            text
        }
    } else {
        unwritten(asking::ask(&scope, &question, previous.as_deref()))
    };
    answer.book_title = title;
    answer.parts = parts;
    let (b, note, up_to) = (book.to_owned(), input.note_id.clone(), answer.up_to);
    write_current(api, reader, move |tx, user, now| {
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
    Ok(ok(&ask(api, &reader, &book, input).await?))
}

/// `LocalDictionary.at(WORDPERCH_DICTIONARY)`: the operator's dictionary, read once. One that isn't UTF-8 is
/// Kotlin's to read.
fn dictionary() -> Result<Option<Arc<Dictionary>>, Stop> {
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
        let text = std::fs::read_to_string(file).map_err(|_| Stop::Forward)?;
        Some(Arc::new(Dictionary::read(&text)))
    } else {
        None
    };
    loaded.insert(path, read.clone());
    Ok(read)
}

/// `wordForReader` where no model answers: the word's places in what the reader has read, and the dictionary's
/// definition when it has one.
pub(super) async fn word(api: &Arc<Api>, reader: &Reader, book: &str, input: WordRequest) -> Result<WordLookup, Stop> {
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
    let requested = input.choice.clone();
    read_current(api, reader, move |db, user| {
        intelligence::no_model(db, user, "word", requested.as_deref())
    })
    .await?;
    let asked = WordInput {
        word: input.word,
        sentence: input.sentence,
        translate_to: input.translate_to,
        define: input.define,
        location: input.location.map(|l| WordLocation {
            edition: l.edition,
            href: l.href,
            start: l.start,
            end: l.end,
        }),
    };
    let dictionary = dictionary()?;
    let mut lookup = Lookup::start(&scope, Some(&edition), &asked, dictionary.as_deref(), false).map_err(refused)?;
    lookup.translate(false);
    let b = book.to_owned();
    read_current(api, reader, move |db, user| {
        intelligence::check_scope(db, user, &b, &edition, &scope, None)
    })
    .await?;
    Ok(lookup.out)
}

/// `POST /books/{id}/word`: Define and Translate a word the reader picked.
async fn word_route(api: &Arc<Api>, call: &mut Call, book: String) -> Result<Response, Stop> {
    let (token, input): (_, WordRequest) = write_request(api, call, false).await?;
    let reader = reader(api, token, false).await?;
    Ok(ok(&word(api, &reader, &book, input).await?))
}

/// `xrayPerson`: the name checked, then their mentions up to the reader's place. Describing them needs a model's
/// offer, which no model here makes: one taken up is stale.
async fn person(
    api: &Arc<Api>,
    token: Option<String>,
    display: bool,
    book: &str,
    name: &str,
    describe: bool,
) -> Result<Value, Stop> {
    let clean = kotlin::trim(name).to_owned();
    if !(2..=80).contains(&kotlin::utf16_len(&clean)) || clean.chars().any(kotlin::is_iso_control) {
        return Err(refused("invalid_xray"));
    }
    let reader = reader(api, token, display).await?;
    let (_, _, scope) = scope_of(api, &reader, book).await?;
    let person = xray::xray_person(&scope, &clean);
    if person.total > 0 {
        read_current(api, &reader, |db, user| intelligence::no_model(db, user, "xray", None)).await?;
    }
    if describe {
        return Err(refused("intelligence_conflict"));
    }
    let mut out = serde_json::to_value(&person).map_err(|_| Error::Internal("the person couldn't be written"))?;
    if let Value::Object(map) = &mut out {
        map.insert("about".into(), Value::Null);
        map.insert("offer".into(), Value::Null);
    }
    Ok(out)
}

/// `GET /books/{id}/xray/person?name=` and its TV twin.
async fn person_route(api: &Arc<Api>, parts: &Parts, book: String, display: bool) -> Result<Response, Stop> {
    permitted(api, parts, |p| p.intelligence).await?;
    let token = early(token(api, parts, display).await)?;
    let name = param(parts, "name")?.unwrap_or_default();
    Ok(ok(&person(api, token, display, &book, &name, false).await?))
}

/// `POST /books/{id}/xray/person` and its TV twin: the person described, as the view offered.
async fn describe_route(api: &Arc<Api>, call: &mut Call, book: String, display: bool) -> Result<Response, Stop> {
    permitted(api, &call.parts, |p| p.intelligence).await?;
    let (token, input): (_, Description) = write_request(api, call, display).await?;
    if !wordperch_study::is_uuid(&input.operation_id) {
        return Err(refused("invalid_xray"));
    }
    Ok(ok(&person(api, token, display, &book, &input.name, true).await?))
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
