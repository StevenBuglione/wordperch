use std::sync::Arc;
use std::time::Duration;
use wordperch_library_api::catalog::query::QueryCalls as _;
use wordperch_library_api::events::Events as _;
use wordperch_library_api::notebook::Notebook as _;
use wordperch_library_api::notes::Notes as _;
use wordperch_notify_api::automations::Automations as _;
use wordperch_notify_api::hooks::HooksCalls as _;
use wordperch_notify_api::targets::Targets as _;
use wordperch_reading_api::marks::MarksCalls as _;
use wordperch_reading_api::printed::Printed as _;

use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{Method, StatusCode};
use axum::response::Response;
use rusqlite::Connection;
use wordperch_notify_api::automations as store;
use wordperch_notify_api::automations::{
    Change, Created, Deliveries, EventRow, HOOK, Input, List, MARKDOWN, Outcome, READWISE, Record, Target, TestResult,
    WEBHOOK,
};
use wordperch_notify_api::hooks::Hooks as _;
use wordperch_notify_api::targets::{Book, Chapter, Event, Highlight, NOTE_CHARS, Note, QUOTE_CHARS, Quiz};
use wordperch_store::{Error, now};

use super::account::{Call, Private, Stop, finish, no_content, ok, trusted, untrusted};
use super::catalog::{available, combined, scheduled};
use super::mcp::seen_in;
use super::support::{cookie, failure_after_private, private_json};
use super::{Api, diagnostics};
use crate::Services;

const READER_COOKIE: &str = "wordperch-reader";
const DELIVERY_TIMEOUT: Duration = Duration::from_secs(90);

#[derive(Debug, Clone)]
pub(super) enum Route {
    List,
    Create,
    Change(String),
    Delete(String),
    Deliveries(String),
    Test(String),
    Retry(String),
}

pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
    if local == "me/automations" {
        return match *method {
            Method::POST => Some(Route::Create),
            Method::GET => Some(Route::List),
            _ => None,
        };
    }
    let rest = local.strip_prefix("me/automations/")?;
    let (id, action) = rest.split_once('/').unwrap_or((rest, ""));
    let id = super::segment(id)?;
    match (method, action) {
        (&Method::PATCH, "") => Some(Route::Change(id)),
        (&Method::DELETE, "") => Some(Route::Delete(id)),
        (&Method::GET, "deliveries") => Some(Route::Deliveries(id)),
        (&Method::POST, "test") => Some(Route::Test(id)),
        (&Method::POST, "retry") => Some(Route::Retry(id)),
        _ => None,
    }
}

pub(super) async fn serve<S: Services>(api: &Arc<Api<S>>, request: Request, route: Route) -> Result<Response, Request> {
    let (parts, body) = request.into_parts();
    let mut call = Call { parts, body };
    let result = match route {
        Route::List => list(api, &call.parts).await,
        Route::Create => create(api, &mut call).await,
        Route::Change(id) => change(api, &mut call, id).await,
        Route::Delete(id) => delete(api, &call.parts, id).await,
        Route::Deliveries(id) => deliveries(api, &call.parts, id).await,
        Route::Test(id) => test(api, &call.parts, id).await,
        Route::Retry(id) => retry(api, &call.parts, id).await,
    };
    Ok(finish(Private::After, result))
}

fn privately(stop: Stop) -> Stop {
    match stop {
        Stop::Fail(e) => Stop::Reply(failure_after_private(&e)),
        other @ (Stop::Reply(_) | Stop::Library(_)) => other,
    }
}

async fn principal<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<String, Stop> {
    if !api.serves_books().await {
        return Err(Stop::Fail(Error::Failure("reader_unavailable")));
    }
    let token = cookie(&parts.headers, READER_COOKIE).map(str::to_owned);
    api.principal_of(token)
        .await?
        .ok_or(Stop::Fail(Error::Failure("sign_in_required")))
}

fn id(id: &str) -> Result<(), Stop> {
    if wordperch_core::utf16::utf16_len(id) <= 64 {
        Ok(())
    } else {
        Err(Stop::Reply(failure_after_private(&Error::Failure(
            "automation_not_found",
        ))))
    }
}

async fn hook_targets<S: Services>(api: &Arc<Api<S>>, reader: &str) -> Result<Vec<Target>, Stop> {
    let running = api.plugin_host().await.hooks();
    let reader = reader.to_owned();
    Ok(api
        .db(move |store| store.read(|db| S::NotifyHooks::targets(db, &reader, &running)))
        .await?)
}

async fn list<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    let reader = principal(api, parts).await?;
    let mut targets = S::NotifyAutomations::built_in_targets(&api.config.automation, api.aead().is_some());
    targets.extend(hook_targets(api, &reader).await.map_err(privately)?);
    let automations = api
        .db(move |store| store.read(|db| S::NotifyAutomations::list(db, &reader)))
        .await
        .map_err(|e| privately(Stop::Fail(e)))?;
    Ok(ok(&List { automations, targets }))
}

async fn create<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    let reader = principal(api, &call.parts).await?;
    let input: Input = call.json(4_000, "invalid_automation").await?;
    let hooks = if input.target == HOOK {
        hook_targets(api, &reader).await.map_err(privately)?
    } else {
        Vec::new()
    };
    let aead = api.aead().ok_or_else(super::served::unavailable)?;
    let options = api.config.automation.clone();
    let created = api
        .db(move |store| {
            store.write(|tx| {
                let record = S::NotifyAutomations::create(tx, &reader, &input, &options, &hooks, now())?;
                let secret = match record.target.as_str() {
                    READWISE => Some(S::NotifyAutomations::readwise_token(input.token.as_deref())?),
                    WEBHOOK => Some(
                        wordperch_crypto::tokens::prefixed_secret("whsec_")
                            .map_err(|e| Error::Random(e.to_string()))?,
                    ),
                    _ => None,
                };
                if let Some(secret) = &secret {
                    S::NotifyAutomations::seal(tx, &aead, &record, secret)?;
                }
                Ok(Created {
                    automation: S::NotifyAutomations::view(tx, &reader, &record.id)?,
                    secret: secret.filter(|_| record.target == WEBHOOK),
                })
            })
        })
        .await
        .map_err(|e| privately(Stop::Fail(e)))?;
    Ok(private_json(StatusCode::CREATED, &created))
}

async fn change<S: Services>(api: &Arc<Api<S>>, call: &mut Call, automation: String) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    let reader = principal(api, &call.parts).await?;
    let change: Change = call.json(1_000, "invalid_automation").await?;
    id(&automation)?;
    let hooks = hook_targets(api, &reader).await.map_err(privately)?;
    let changed = api
        .db(move |store| {
            store.write(|tx| {
                let record = S::NotifyAutomations::own(tx, &reader, &automation)?;
                S::NotifyAutomations::change(tx, &record, &change, &hooks, now())?;
                S::NotifyAutomations::view(tx, &reader, &automation)
            })
        })
        .await
        .map_err(|e| privately(Stop::Fail(e)))?;
    Ok(ok(&changed))
}

async fn delete<S: Services>(api: &Arc<Api<S>>, parts: &Parts, automation: String) -> Result<Response, Stop> {
    if !trusted(api, parts) {
        return Err(untrusted());
    }
    let reader = principal(api, parts).await?;
    if wordperch_core::utf16::utf16_len(&automation) > 64 {
        return Err(Stop::Fail(Error::Failure("automation_not_found")));
    }
    api.db(move |store| store.write(|tx| S::NotifyAutomations::delete(tx, &reader, &automation)))
        .await?;
    Ok(no_content())
}

async fn deliveries<S: Services>(api: &Arc<Api<S>>, parts: &Parts, automation: String) -> Result<Response, Stop> {
    let reader = principal(api, parts).await?;
    id(&automation)?;
    let deliveries = api
        .db(move |store| store.read(|db| S::NotifyAutomations::deliveries(db, &reader, &automation)))
        .await
        .map_err(|e| privately(Stop::Fail(e)))?;
    Ok(ok(&Deliveries { deliveries }))
}

async fn retry<S: Services>(api: &Arc<Api<S>>, parts: &Parts, automation: String) -> Result<Response, Stop> {
    if !trusted(api, parts) {
        return Err(untrusted());
    }
    let reader = principal(api, parts).await?;
    id(&automation)?;
    let view = api
        .db(move |store| {
            store.write(|tx| {
                S::NotifyAutomations::retry(tx, &reader, &automation, now())?;
                S::NotifyAutomations::view(tx, &reader, &automation)
            })
        })
        .await
        .map_err(|e| privately(Stop::Fail(e)))?;
    Ok(ok(&view))
}

async fn test<S: Services>(api: &Arc<Api<S>>, parts: &Parts, automation: String) -> Result<Response, Stop> {
    if !trusted(api, parts) {
        return Err(untrusted());
    }
    let reader = principal(api, parts).await?;
    id(&automation)?;
    let aead = api.aead();
    let (record, secret) = api
        .db(move |store| {
            store.read(|db| {
                let record = S::NotifyAutomations::own(db, &reader, &automation)?;
                let secret = match &aead {
                    Some(aead) if record.target != MARKDOWN && record.target != HOOK => {
                        S::NotifyAutomations::secret(db, aead, &record)?
                    }
                    _ => None,
                };
                Ok((record, secret))
            })
        })
        .await
        .map_err(|e| privately(Stop::Fail(e)))?;
    let outcome = guarded(try_target(api, &record, secret)).await;
    Ok(ok(&TestResult {
        state: outcome.state().into(),
        detail: outcome.detail().map(str::to_owned),
    }))
}

async fn try_target<S: Services>(api: &Arc<Api<S>>, record: &Record, secret: Option<String>) -> Result<Outcome, Stop> {
    let options = &api.config.automation;
    match record.target.as_str() {
        HOOK => {
            let chosen = hook_chosen(api, record).await?;
            Ok(S::NotifyHooks::test(&api.plugin_host().await, chosen, record, now()).await?)
        }
        WEBHOOK => {
            let kind = record.events.first().map_or("book.finished", String::as_str);
            let event = S::NotifyTargets::sample(kind, now())?;
            webhook::<S>(record, &event, secret, options.allow_private).await
        }
        READWISE => Ok(S::NotifyTargets::readwise_test(|| secret, &options.readwise).await),
        _ => {
            let folder = S::NotifyTargets::markdown_folder(options.export_root.as_deref(), record);
            Ok(
                tokio::task::spawn_blocking(move || S::NotifyTargets::markdown_test(folder))
                    .await
                    .unwrap_or_else(|_| Outcome::Retry("It couldn't be sent.".into(), None)),
            )
        }
    }
}

async fn webhook<S: Services>(
    record: &Record,
    event: &Event,
    secret: Option<String>,
    allow_private: bool,
) -> Result<Outcome, Stop> {
    S::NotifyTargets::webhook(record, event, || secret, allow_private, now())
        .await
        .map_err(|code| Stop::Fail(Error::Failure(code)))
}

async fn guarded(work: impl Future<Output = Result<Outcome, Stop>>) -> Outcome {
    match tokio::time::timeout(DELIVERY_TIMEOUT, work).await {
        Err(_) => Outcome::Retry("It took too long to answer.".into(), None),
        Ok(Ok(outcome)) => outcome,
        Ok(Err(Stop::Fail(Error::Failure("invalid_automation")))) => {
            Outcome::Failed("The address isn't allowed.".into())
        }
        Ok(Err(Stop::Fail(Error::Failure(code)))) => Outcome::Failed(format!("It couldn't be sent: {code}.")),
        Ok(Err(_)) => Outcome::Retry("It couldn't be sent.".into(), None),
    }
}

pub(super) fn spawn<S: Services>(api: &Arc<Api<S>>) {
    let api = Arc::clone(api);
    tokio::spawn(async move {
        loop {
            if api.serves_books().await && diagnostics::round("automations", round(&api)).await.is_err() {
                tracing::warn!("automation delivery round failed");
            }
            tokio::time::sleep(Duration::from_secs(2)).await;
        }
    });
}

async fn hook_chosen<S: Services>(api: &Arc<Api<S>>, record: &Record) -> Result<bool, Stop> {
    let record = record.clone();
    Ok(api
        .db(move |store| store.read(|db| S::NotifyHooks::record_chosen(db, &record)))
        .await?)
}

pub(in crate::api) async fn round<S: Services>(api: &Arc<Api<S>>) -> Result<(), Stop> {
    let due = api
        .db(move |store| store.read(|db| S::NotifyAutomations::due(db, now(), 20, true)))
        .await?;
    let aead = api.aead();
    for item in &due {
        let (a, e, key) = (item.automation.clone(), item.event.clone(), aead.clone());
        let found = api
            .db(move |store| store.read(|db| delivery::<S>(db, &a, &e, key.as_deref())))
            .await?;
        let Some((record, row, secret)) = found else {
            continue;
        };
        let outcome = guarded(deliver(api, &record, &row, secret)).await;
        let item = item.clone();
        api.db(move |store| {
            store.write(|tx| S::NotifyAutomations::finish(tx, &item, &outcome, now(), S::NotifyAutomations::jitter()))
        })
        .await?;
    }
    if !due.is_empty() {
        api.db(|store| store.write(|tx| S::NotifyAutomations::prune(tx)))
            .await?;
    }
    Ok(())
}

fn delivery<S: Services>(
    db: &Connection,
    automation: &str,
    event: &str,
    key: Option<&wordperch_crypto::tink::Aead>,
) -> wordperch_store::Result<Option<(Record, EventRow, Option<String>)>> {
    let (Some(record), Some(row)) = (
        S::NotifyAutomations::record(db, automation)?,
        S::NotifyAutomations::event_row(db, event)?,
    ) else {
        return Ok(None);
    };
    let secret = match key {
        Some(key) if record.target != MARKDOWN && record.target != HOOK => {
            S::NotifyAutomations::secret(db, key, &record)?
        }
        _ => None,
    };
    Ok(Some((record, row, secret)))
}

async fn deliver<S: Services>(
    api: &Arc<Api<S>>,
    record: &Record,
    row: &EventRow,
    secret: Option<String>,
) -> Result<Outcome, Stop> {
    let event = match build(api, record, row).await? {
        Ok(event) => event,
        Err(reason) => return Ok(Outcome::Skipped(reason.into())),
    };
    let options = &api.config.automation;
    match record.target.as_str() {
        HOOK => {
            let chosen = hook_chosen(api, record).await?;
            Ok(S::NotifyHooks::deliver(&api.plugin_host().await, chosen, record, &event).await)
        }
        WEBHOOK => webhook::<S>(record, &event, secret, options.allow_private).await,
        READWISE => Ok(S::NotifyTargets::readwise(&event, || secret, &options.readwise).await),
        _ => markdown(api, record, event).await,
    }
}

async fn markdown<S: Services>(api: &Arc<Api<S>>, record: &Record, event: Event) -> Result<Outcome, Stop> {
    let Some(folder) = S::NotifyTargets::markdown_folder(api.config.automation.export_root.as_deref(), record) else {
        return Ok(Outcome::Failed(
            "The owner no longer exports to a folder on this server.".into(),
        ));
    };
    let (r, b) = (record.clone(), event.book.id.clone());
    let (notes, finished) = api
        .db(move |store| store.read(|db| markdown_notes::<S>(db, &r, &b)))
        .await?;
    tokio::task::spawn_blocking(move || S::NotifyTargets::write_markdown(&folder, &event, &notes, finished, now()))
        .await
        .map_err(|_| Stop::Fail(Error::Internal("the Markdown writer stopped")))?
        .map_err(|_| Stop::Fail(Error::Internal("the Markdown file could not be written")))
}

pub(in crate::api) fn markdown_notes<S: Services>(
    db: &Connection,
    record: &Record,
    book: &str,
) -> wordperch_store::Result<(Vec<Note>, Option<i64>)> {
    let private = S::LibraryEvents::private_book(db, &record.principal, book)?;
    let notes = if private || !S::NotifyTargets::lists_notes(record) {
        Vec::new()
    } else {
        let notes = S::LibraryNotebook::notes_in_order(db, &record.principal, book)?
            .into_iter()
            .map(|note| {
                Ok(Note {
                    chapter: S::ReadingPrinted::chapter_name(db, &note.edition, &note.href, note.start)?,
                    quote: note.quote,
                    body: note.body,
                })
            })
            .collect::<wordperch_store::Result<_>>()?;
        S::NotifyTargets::chosen_notes(record, notes)
    };
    let finished = S::ReadingMarks::finished_at(db, &record.principal, book)?;
    Ok((notes, finished))
}

fn data(row: &EventRow, key: &str) -> Option<String> {
    row.data.get(key).and_then(store::primitive)
}

fn number(row: &EventRow, key: &str) -> Option<i32> {
    row.data
        .get(key)
        .filter(|v| !v.is_object() && !v.is_array())
        .and_then(store::primitive)
        .and_then(|t| t.parse().ok())
}

async fn build<S: Services>(
    api: &Arc<Api<S>>,
    record: &Record,
    row: &EventRow,
) -> Result<Result<Event, &'static str>, Stop> {
    if !record.events.contains(&row.kind) {
        return Ok(Err("No longer chosen."));
    }
    let Some(book) = automation_book(api, &row.principal, &row.book).await? else {
        return Ok(Err("You can no longer see this book."));
    };
    let row = row.clone();
    Ok(api.db(move |store| store.read(|db| event::<S>(db, &row, book))).await?)
}

pub(in crate::api) fn event<S: Services>(
    db: &Connection,
    row: &EventRow,
    book: Book,
) -> wordperch_store::Result<Result<Event, &'static str>> {
    let private = S::LibraryEvents::private_book(db, &row.principal, &row.book)?;
    let mut event = Event {
        id: row.id.clone(),
        kind: row.kind.clone(),
        at: row.at,
        book,
        chapter: None,
        highlight: None,
        quiz: None,
        text_withheld: private,
    };
    match row.kind.as_str() {
        "highlight.created" | "note.created" => {
            if private {
                return Ok(Err("This book is private."));
            }
            let Some((note, edition)) =
                data(row, "note").map_or(Ok(None), |id| S::LibraryNotes::one(db, &row.principal, &id))?
            else {
                return Ok(Err("The note was deleted."));
            };
            let chapter_name = S::ReadingPrinted::chapter_name(db, &edition, &note.href, note.start)?;
            event.highlight = Some(Highlight {
                id: note.id,
                quote: S::NotifyTargets::cap(&note.quote, QUOTE_CHARS),
                note: S::NotifyTargets::cap(&note.body, NOTE_CHARS),
                href: note.href,
                chapter: note.chapter,
                chapter_name,
            });
        }
        "chapter.completed" => {
            let href = data(row, "href").unwrap_or_default();
            let name = match data(row, "edition").filter(|_| !private) {
                Some(edition) => S::ReadingPrinted::chapter_names(db, &edition, &href)?.join("; "),
                None => String::new(),
            };
            event.chapter = Some(Chapter {
                number: number(row, "number"),
                href,
                name: Some(name).filter(|name| !name.is_empty()),
            });
        }
        "quiz.completed" => {
            event.quiz = Some(Quiz {
                correct: number(row, "correct").unwrap_or(0),
                total: number(row, "total").unwrap_or(0),
            });
        }
        _ => {}
    }
    Ok(Ok(event))
}

async fn automation_book<S: Services>(api: &Arc<Api<S>>, principal: &str, book: &str) -> Result<Option<Book>, Stop> {
    let reader = match scheduled(api, principal).await {
        Ok(reader) => reader,
        Err(Stop::Fail(Error::Failure(_))) => return Ok(None),
        Err(other) => return Err(other),
    };
    let upstream = combined(api, &reader).await?;
    let seen = seen_in(api, &upstream, &reader, vec![book.to_owned()]).await?;
    if !seen.contains(book) {
        return match upstream.missed.first() {
            Some(_) => Err(Stop::Library("upstream_unavailable")),
            None => Ok(None),
        };
    }
    let (sources, b) = (available(api, &reader).await?, book.to_owned());
    let listed = api
        .db(move |store| {
            store.read(|db| {
                let mut found = sources
                    .iter()
                    .map(|source| S::LibraryCatalogQuery::book(db, &source.connection, &b));
                Ok(found.find_map(Result::transpose).transpose()?)
            })
        })
        .await?;
    Ok(Some(Book {
        id: book.to_owned(),
        title: listed.as_ref().map_or_else(|| "Untitled".into(), |l| l.title.clone()),
        authors: listed.map_or_default(|l| l.writers.into_iter().map(|(_, name)| name).collect()),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn routes_are_read_by_method_and_path() {
        assert!(matches!(route(&Method::GET, "me/automations"), Some(Route::List)));
        assert!(route(&Method::PUT, "me/automations").is_none());
        assert!(matches!(route(&Method::POST, "me/automations"), Some(Route::Create)));
        assert!(matches!(route(&Method::PATCH, "me/automations/a1"), Some(Route::Change(id)) if id == "a1"));
        assert!(matches!(
            route(&Method::DELETE, "me/automations/a1"),
            Some(Route::Delete(_))
        ));
        assert!(matches!(
            route(&Method::GET, "me/automations/a1/deliveries"),
            Some(Route::Deliveries(_))
        ));
        assert!(matches!(
            route(&Method::POST, "me/automations/a1/test"),
            Some(Route::Test(_))
        ));
        assert!(matches!(
            route(&Method::POST, "me/automations/a1/retry"),
            Some(Route::Retry(_))
        ));
        assert!(route(&Method::POST, "me/automations/a1/other").is_none());
        assert!(route(&Method::GET, "me/automations/a1").is_none());
    }
}
