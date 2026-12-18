//! Readers' automations (Kotlin `automation/AutomationRoutes.kt` and `AutomationService.kt`): adding, changing,
//! testing and retrying them, their receipts, and the delivery round, every two seconds, to webhooks, Readwise and
//! Markdown folders. Kotlin's `automation-sends` switch, set whenever these routes are served, leaves those sends to
//! the front door, so none goes twice.
//!
//! Plugin hooks follow the plugin host. While Kotlin runs plugins, the list (which offers each running plugin's hooks),
//! adding, changing or testing a hook, and delivering to one go to Kotlin. While the front door runs them
//! (`WORDPERCH_RUST_PLUGINS`, M9 slice 7c), all of it is answered here and the round sends to hooks too
//! (`wordperch_notify::hooks`); the Kotlin child then runs no round at all (`automations`).

use std::sync::Arc;
use std::time::Duration;

use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{Method, StatusCode};
use axum::response::Response;
use rusqlite::Connection;
use wordperch_accounts::{Error, now};
use wordperch_library::catalog::{query, sync};
use wordperch_library::{events, notes};
use wordperch_notify::automations::{
    self as store, Change, Created, Deliveries, EventRow, HOOK, Input, List, MARKDOWN, Outcome, READWISE, Record,
    Target, TestResult, WEBHOOK,
};
use wordperch_notify::hooks::{self, Hooks as _};
use wordperch_notify::targets::{self, Book, Chapter, Event, Highlight, NOTE_CHARS, Note, QUOTE_CHARS, Quiz};

use super::Api;
use super::account::{Call, Private, Stop, finish, no_content, ok, trusted, untrusted};
use super::book::with_book;
use super::catalog::{scheduled, with_upstream};
use super::support::{cookie, failure_after_private, private_json};

const READER_COOKIE: &str = "wordperch-reader";
/// The longest a delivery or test may take (`AutomationService.DELIVERY_TIMEOUT_MS`).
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

/// `local` is the path after `/api/v2/`. The list offers plugin hooks, so it is Kotlin's unless the front door runs
/// plugins (`plugins`).
pub(super) fn route(method: &Method, local: &str, plugins: bool) -> Option<Route> {
    if local == "me/automations" {
        return match *method {
            Method::POST => Some(Route::Create),
            Method::GET if plugins => Some(Route::List),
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

pub(super) async fn serve(api: &Arc<Api>, request: Request, route: Route) -> Result<Response, Request> {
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
    finish(call, Private::After, result)
}

/// A failure once the reply was made private (`privateResponse`).
fn privately(stop: Stop) -> Stop {
    match stop {
        Stop::Fail(e) => Stop::Reply(failure_after_private(&e)),
        other => other,
    }
}

/// The route's `principal()`: a served library (`reader_unavailable`), then the reader the cookie signs in. A reader's
/// API key in the cookie goes to Kotlin, which resolves it, unless the front door runs plugins: Kotlin then offers no
/// hook, so the key is resolved here as the plugin routes resolve it.
async fn principal(api: &Arc<Api>, parts: &Parts) -> Result<String, Stop> {
    match api.library_served().await {
        None => return Err(Stop::Forward),
        Some(false) => return Err(Stop::Fail(Error::Failure("reader_unavailable"))),
        Some(true) => {}
    }
    let token = cookie(&parts.headers, READER_COOKIE).map(str::to_owned);
    match token {
        Some(key) if api.config.runs_plugins() && wordperch_accounts::keys::token_shaped(&key) => {
            return super::plugins::key_principal(api, key).await;
        }
        Some(ref key) if !api.config.runs_plugins() && key.starts_with(wordperch_crypto::tokens::API_KEY_PREFIX) => {
            return Err(Stop::Forward);
        }
        _ => {}
    }
    api.principal_of(token)
        .await?
        .ok_or(Stop::Fail(Error::Failure("sign_in_required")))
}

/// The route's `id()`: at most 64 characters, or as missing as an automation that never existed.
fn id(id: &str) -> Result<(), Stop> {
    if wordperch_domain::kotlin::utf16_len(id) <= 64 {
        Ok(())
    } else {
        Err(Stop::Reply(failure_after_private(&Error::Failure(
            "automation_not_found",
        ))))
    }
}

/// The hook targets `reader` is offered, while the front door runs plugins; none otherwise.
async fn hook_targets(api: &Arc<Api>, reader: &str) -> Result<Vec<Target>, Stop> {
    if !api.config.runs_plugins() {
        return Ok(Vec::new());
    }
    let running = api.plugin_host().await.hooks();
    let reader = reader.to_owned();
    Ok(api
        .db(move |store| store.read(|db| hooks::targets(db, &reader, &running)))
        .await?)
}

/// `AutomationService.list`: the reader's automations and what they can add, plugin hooks last.
async fn list(api: &Arc<Api>, parts: &Parts) -> Result<Response, Stop> {
    let reader = principal(api, parts).await?;
    let mut targets = store::built_in_targets(&api.config.automation, api.aead().is_some());
    targets.extend(hook_targets(api, &reader).await.map_err(privately)?);
    let automations = api
        .db(move |store| store.read(|db| store::list(db, &reader)))
        .await
        .map_err(|e| privately(Stop::Fail(e)))?;
    Ok(ok(&List { automations, targets }))
}

async fn create(api: &Arc<Api>, call: &mut Call) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    let reader = principal(api, &call.parts).await?;
    let input: Input = call.json(4_000).await?;
    if input.target == HOOK && !api.config.runs_plugins() {
        return Err(Stop::Forward);
    }
    let hooks = if input.target == HOOK {
        hook_targets(api, &reader).await.map_err(privately)?
    } else {
        Vec::new()
    };
    let aead = api.aead().ok_or(Stop::Forward)?;
    let options = api.config.automation.clone();
    let created = api
        .db(move |store| {
            store.write(|tx| {
                let record = store::create(tx, &reader, &input, &options, &hooks, now())?;
                let secret = match record.target.as_str() {
                    READWISE => Some(store::readwise_token(input.token.as_deref())?),
                    WEBHOOK => Some(
                        wordperch_crypto::tokens::prefixed_secret("whsec_")
                            .map_err(|e| Error::Random(e.to_string()))?,
                    ),
                    _ => None,
                };
                if let Some(secret) = &secret {
                    store::seal(tx, &aead, &record, secret)?;
                }
                Ok(Created {
                    automation: store::view(tx, &reader, &record.id)?,
                    secret: secret.filter(|_| record.target == WEBHOOK),
                })
            })
        })
        .await
        .map_err(|e| privately(Stop::Fail(e)))?;
    Ok(private_json(StatusCode::CREATED, &created))
}

async fn change(api: &Arc<Api>, call: &mut Call, automation: String) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    let reader = principal(api, &call.parts).await?;
    let change: Change = call.json(1_000).await?;
    id(&automation)?;
    let plugins = api.config.runs_plugins();
    let hooks = hook_targets(api, &reader).await.map_err(privately)?;
    let changed = api
        .db(move |store| {
            store.write(|tx| {
                let record = store::own(tx, &reader, &automation)?;
                if record.target == HOOK && !plugins {
                    return Ok(None);
                }
                store::change(tx, &record, &change, &hooks, now())?;
                Ok(Some(store::view(tx, &reader, &automation)?))
            })
        })
        .await
        .map_err(|e| privately(Stop::Fail(e)))?;
    changed.map_or(Err(Stop::Forward), |view| Ok(ok(&view)))
}

/// Kotlin's delete answers without `privateResponse`, so its refusals aren't private either.
async fn delete(api: &Arc<Api>, parts: &Parts, automation: String) -> Result<Response, Stop> {
    if !trusted(api, parts) {
        return Err(untrusted());
    }
    let reader = principal(api, parts).await?;
    if wordperch_domain::kotlin::utf16_len(&automation) > 64 {
        return Err(Stop::Fail(Error::Failure("automation_not_found")));
    }
    api.db(move |store| store.write(|tx| store::delete(tx, &reader, &automation)))
        .await?;
    Ok(no_content())
}

async fn deliveries(api: &Arc<Api>, parts: &Parts, automation: String) -> Result<Response, Stop> {
    let reader = principal(api, parts).await?;
    id(&automation)?;
    let deliveries = api
        .db(move |store| store.read(|db| store::deliveries(db, &reader, &automation)))
        .await
        .map_err(|e| privately(Stop::Fail(e)))?;
    Ok(ok(&Deliveries { deliveries }))
}

async fn retry(api: &Arc<Api>, parts: &Parts, automation: String) -> Result<Response, Stop> {
    if !trusted(api, parts) {
        return Err(untrusted());
    }
    let reader = principal(api, parts).await?;
    id(&automation)?;
    let view = api
        .db(move |store| {
            store.write(|tx| {
                store::retry(tx, &reader, &automation, now())?;
                store::view(tx, &reader, &automation)
            })
        })
        .await
        .map_err(|e| privately(Stop::Fail(e)))?;
    Ok(ok(&view))
}

/// Checks the automation can reach its target, without sending the reader's data.
async fn test(api: &Arc<Api>, parts: &Parts, automation: String) -> Result<Response, Stop> {
    if !trusted(api, parts) {
        return Err(untrusted());
    }
    let reader = principal(api, parts).await?;
    id(&automation)?;
    let aead = api.aead();
    let (record, secret) = api
        .db(move |store| {
            store.read(|db| {
                let record = store::own(db, &reader, &automation)?;
                let secret = match &aead {
                    Some(aead) if record.target != MARKDOWN && record.target != HOOK => {
                        store::secret(db, aead, &record)?
                    }
                    _ => None,
                };
                Ok((record, secret))
            })
        })
        .await
        .map_err(|e| privately(Stop::Fail(e)))?;
    if record.target == HOOK && !api.config.runs_plugins() {
        return Err(Stop::Forward);
    }
    let outcome = guarded(try_target(api, &record, secret)).await;
    Ok(ok(&TestResult {
        state: outcome.state().into(),
        detail: outcome.detail().map(str::to_owned),
    }))
}

async fn try_target(api: &Arc<Api>, record: &Record, secret: Option<String>) -> Result<Outcome, Stop> {
    let options = &api.config.automation;
    match record.target.as_str() {
        HOOK => {
            let chosen = hook_chosen(api, record).await?;
            Ok(hooks::test(&api.plugin_host().await, chosen, record, now()).await?)
        }
        WEBHOOK => {
            let kind = record.events.first().map_or("book.finished", String::as_str);
            let event = targets::sample(kind, now())?;
            webhook(record, &event, secret, options.allow_private).await
        }
        READWISE => Ok(targets::readwise_test(|| secret, &options.readwise).await),
        _ => {
            let folder = targets::markdown_folder(options.export_root.as_deref(), record);
            Ok(tokio::task::spawn_blocking(move || targets::markdown_test(folder))
                .await
                .unwrap_or_else(|_| Outcome::Retry("It couldn't be sent.".into(), None)))
        }
    }
}

async fn webhook(record: &Record, event: &Event, secret: Option<String>, allow_private: bool) -> Result<Outcome, Stop> {
    targets::webhook(record, event, || secret, allow_private, now())
        .await
        .map_err(|code| Stop::Fail(Error::Failure(code)))
}

/// `AutomationService.guarded`: a delivery or test that took too long or failed becomes the reader's outcome.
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

/// Starts the delivery round: every two seconds while a library is served. A failed round is tried again next time.
pub(super) fn spawn(api: &Arc<Api>) {
    let api = api.clone();
    tokio::spawn(async move {
        loop {
            if *api.upstream.ready_signal().borrow()
                && api.library_served().await == Some(true)
                && round(&api).await.is_err()
            {
                tracing::warn!("automation delivery round failed");
            }
            tokio::time::sleep(Duration::from_secs(2)).await;
        }
    });
}

/// Whether the reader still has the plugin of hook automation `record` on (`HookTarget`'s first check).
async fn hook_chosen(api: &Arc<Api>, record: &Record) -> Result<bool, Stop> {
    let record = record.clone();
    Ok(api
        .db(move |store| store.read(|db| hooks::record_chosen(db, &record)))
        .await?)
}

/// `AutomationService.round`: the next waiting event of each automation that is due, oldest first, sent and recorded.
/// Hooks are included while the front door runs plugins.
async fn round(api: &Arc<Api>) -> Result<(), Stop> {
    let plugins = api.config.runs_plugins();
    let due = api
        .db(move |store| store.read(|db| store::due(db, now(), 20, plugins)))
        .await?;
    let aead = api.aead();
    for item in &due {
        let (a, e, key) = (item.automation.clone(), item.event.clone(), aead.clone());
        let found = api
            .db(move |store| {
                store.read(|db| {
                    let (Some(record), Some(row)) = (store::record(db, &a)?, store::event_row(db, &e)?) else {
                        return Ok(None);
                    };
                    let secret = match &key {
                        Some(key) if record.target != MARKDOWN && record.target != HOOK => {
                            store::secret(db, key, &record)?
                        }
                        _ => None,
                    };
                    Ok(Some((record, row, secret)))
                })
            })
            .await?;
        let Some((record, row, secret)) = found else {
            continue;
        };
        let outcome = guarded(deliver(api, &record, &row, secret)).await;
        let item = item.clone();
        api.db(move |store| store.write(|tx| store::finish(tx, &item, &outcome, now(), store::jitter())))
            .await?;
    }
    if !due.is_empty() {
        api.db(|store| store.write(|tx| store::prune(tx))).await?;
    }
    Ok(())
}

/// The event as it goes out, then to its target.
async fn deliver(api: &Arc<Api>, record: &Record, row: &EventRow, secret: Option<String>) -> Result<Outcome, Stop> {
    let event = match build(api, record, row).await? {
        Ok(event) => event,
        Err(reason) => return Ok(Outcome::Skipped(reason.into())),
    };
    let options = &api.config.automation;
    match record.target.as_str() {
        HOOK => {
            let chosen = hook_chosen(api, record).await?;
            Ok(hooks::deliver(&api.plugin_host().await, chosen, record, &event).await)
        }
        WEBHOOK => webhook(record, &event, secret, options.allow_private).await,
        READWISE => Ok(targets::readwise(&event, || secret, &options.readwise).await),
        _ => markdown(api, record, event).await,
    }
}

/// `MarkdownTarget.deliver`: the book's file from what is true now.
async fn markdown(api: &Arc<Api>, record: &Record, event: Event) -> Result<Outcome, Stop> {
    let Some(folder) = targets::markdown_folder(api.config.automation.export_root.as_deref(), record) else {
        return Ok(Outcome::Failed(
            "The owner no longer exports to a folder on this server.".into(),
        ));
    };
    let (r, b) = (record.clone(), event.book.id.clone());
    let (notes, finished) = api
        .db(move |store| store.read(|db| Ok(markdown_notes(db, &r, &b)?)))
        .await?;
    tokio::task::spawn_blocking(move || targets::write_markdown(&folder, &event, &notes, finished, now()))
        .await
        .map_err(|_| Stop::Fail(Error::Internal("the Markdown writer stopped")))?
        .map_err(|_| Stop::Fail(Error::Internal("the Markdown file could not be written")))
}

/// The notes a book's file lists and when the reader last finished it.
fn markdown_notes(db: &Connection, record: &Record, book: &str) -> rusqlite::Result<(Vec<Note>, Option<i64>)> {
    let private = events::private_book(db, &record.principal, book)?;
    let notes = if private || !targets::lists_notes(record) {
        Vec::new()
    } else {
        let mut statement = db.prepare(
            "SELECT quote, body, chapter FROM reader_note WHERE principal_id=? AND book_id=? AND placement IS NOT 'left'
             ORDER BY chapter IS NULL, chapter, href, start_offset, created_at",
        )?;
        let rows = statement.query_map([record.principal.as_str(), book], |r| {
            Ok(Note {
                quote: r.get(0)?,
                body: r.get(1)?,
                chapter: r.get(2)?,
            })
        })?;
        targets::chosen_notes(record, rows.collect::<rusqlite::Result<_>>()?)
    };
    let finished = db.query_row(
        "SELECT MAX(at) FROM reader_finish_event WHERE principal_id=? AND book_id=?",
        [record.principal.as_str(), book],
        |r| r.get(0),
    )?;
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

/// `AutomationService.event`: the book as the reader may see it now, and their text as it is now. `Err` is why
/// nothing goes.
async fn build(api: &Arc<Api>, record: &Record, row: &EventRow) -> Result<Result<Event, &'static str>, Stop> {
    if !record.events.contains(&row.kind) {
        return Ok(Err("No longer chosen."));
    }
    let Some(book) = automation_book(api, &row.principal, &row.book).await? else {
        return Ok(Err("You can no longer see this book."));
    };
    let row = row.clone();
    Ok(api.db(move |store| store.read(|db| Ok(event(db, &row, book)?))).await?)
}

fn event(db: &Connection, row: &EventRow, book: Book) -> rusqlite::Result<Result<Event, &'static str>> {
    let private = events::private_book(db, &row.principal, &row.book)?;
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
            let Some((note, _)) = data(row, "note").map_or(Ok(None), |id| notes::one(db, &row.principal, &id))? else {
                return Ok(Err("The note was deleted."));
            };
            event.highlight = Some(Highlight {
                id: note.id,
                quote: targets::cap(&note.quote, QUOTE_CHARS),
                note: targets::cap(&note.body, NOTE_CHARS),
                href: note.href,
                chapter: note.chapter,
            });
        }
        "chapter.completed" => {
            event.chapter = Some(Chapter {
                href: data(row, "href").unwrap_or_default(),
                number: number(row, "number"),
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

/// `Library.automationBook`: the book as an automation names it, or `None` when the reader can no longer see it.
async fn automation_book(api: &Arc<Api>, principal: &str, book: &str) -> Result<Option<Book>, Stop> {
    let reader = match scheduled(api, principal).await {
        Ok(reader) => reader,
        Err(Stop::Fail(Error::Failure(_))) => return Ok(None),
        Err(other) => return Err(other),
    };
    let upstream = with_upstream(api, &reader).await?;
    let view = upstream.view(&reader.connection);
    let (p, c, b) = (principal.to_owned(), reader.connection.clone(), book.to_owned());
    let (ready, listed) = api
        .db(move |store| store.read(|db| Ok((sync::ready(db, &p, &c)?, query::book(db, &c, &b)?))))
        .await?;
    let visible = match &listed {
        Some(listed) if ready => view.allows(listed),
        _ => match with_book(api, &reader, book).await {
            // `Forward` is a book the reader borrowed: its lender's access, which Kotlin checks; the loan lets them
            // see it.
            Ok(()) | Err(Stop::Forward) => true,
            Err(Stop::Fail(Error::Failure(_))) => false,
            Err(other) => return Err(other),
        },
    };
    if !visible {
        return Ok(None);
    }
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
    fn routes_leave_the_list_to_kotlin_unless_the_front_door_runs_plugins() {
        assert!(route(&Method::GET, "me/automations", false).is_none());
        assert!(matches!(route(&Method::GET, "me/automations", true), Some(Route::List)));
        assert!(route(&Method::PUT, "me/automations", true).is_none());
        assert!(matches!(
            route(&Method::POST, "me/automations", false),
            Some(Route::Create)
        ));
        assert!(matches!(route(&Method::PATCH, "me/automations/a1", false), Some(Route::Change(id)) if id == "a1"));
        assert!(matches!(
            route(&Method::DELETE, "me/automations/a1", false),
            Some(Route::Delete(_))
        ));
        assert!(matches!(
            route(&Method::GET, "me/automations/a1/deliveries", false),
            Some(Route::Deliveries(_))
        ));
        assert!(matches!(
            route(&Method::POST, "me/automations/a1/test", false),
            Some(Route::Test(_))
        ));
        assert!(matches!(
            route(&Method::POST, "me/automations/a1/retry", false),
            Some(Route::Retry(_))
        ));
        assert!(route(&Method::POST, "me/automations/a1/other", false).is_none());
        assert!(route(&Method::GET, "me/automations/a1", false).is_none());
    }
}
