use wordperch_accounts_api::display::Display as _;
mod lending;

use std::sync::Arc;
use wordperch_accounts_api::reader::Reader as _;
use wordperch_audiobooks_api::Audiobooks as _;
use wordperch_kavita_api::client::Client as _;
use wordperch_library_api::bookmarks::Bookmarks as _;
use wordperch_library_api::cover_checks::CoverChecks as _;
use wordperch_library_api::notes::Notes as _;
use wordperch_library_api::recordings::Recordings as _;
use wordperch_reading_api::feedback::Feedback as _;
use wordperch_reading_api::marks::MarksCalls as _;
use wordperch_reading_api::stats::StatsCalls as _;

use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{Method, StatusCode};
use axum::response::Response;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::json;
use wordperch_accounts_api::reader::Grant;
use wordperch_core::utf16;
use wordperch_library_api::catalog::text::WHOLE_SERIES;
use wordperch_library_api::{bookmarks, notes};
use wordperch_reading_api::{feedback, marks, stats};
use wordperch_store::{Error, now};

use super::Api;
use super::access::Token;
use super::account::{Call, Private, Stop, act, early, finish, id_in, no_content, ok, token, trusted, untrusted};
use super::adding::book as details;
use super::book::with_book;
use super::catalog::{Reader, library_failed, reader, with_upstream};
use super::chapter_names;
use super::key_limit;
use super::lists::{is_book, summaries, upstream_of};
use super::own_cover;
use super::served::sent_later;
use super::starts;
use super::support::private_json;
use crate::Services;
use lending::{book_loans, lend};
use wordperch_library_api::notebook::Notebook as _;

#[derive(Debug, Clone)]
pub(super) enum Route {
    Notes { display: bool, book: String },
    AddNote { display: bool, book: String },
    NoteReviews(String),
    NoteDraft(String),
    Bookmarks { display: bool, book: String },
    AddBookmark { display: bool, book: String },
    Loans(String),
    Lend(String),
    Mark { display: bool, book: String },
    ChooseCover(String),
    OwnCover { book: String, asked: own_cover::Asked },
    Details { book: String, asked: details::Asked },
    StartOver { display: bool, book: String },
    Finish,
    Feedback { display: bool },
    AddToList(String),
    RemoveFromList { book: String, list: String },
}

pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
    let (display, rest) = match local.strip_prefix("display/") {
        Some(rest) => (true, rest),
        None => (false, local),
    };
    if let Some(rest) = rest.strip_prefix("me/") {
        return mine(method, rest, display);
    }
    let (book, action) = rest.strip_prefix("books/")?.split_once('/')?;
    let book = super::segment(book)?;
    Some(match (method, action) {
        (&Method::GET, "notes") => Route::Notes { display, book },
        (&Method::POST, "notes") => Route::AddNote { display, book },
        (&Method::GET, "notes/review") if !display => Route::NoteReviews(book),
        (&Method::POST, "note-drafts") if display => Route::NoteDraft(book),
        (&Method::GET, "bookmarks") => Route::Bookmarks { display, book },
        (&Method::POST, "bookmarks") => Route::AddBookmark { display, book },
        (&Method::GET, "loans") if !display => Route::Loans(book),
        (&Method::POST, "loans") if !display => Route::Lend(book),
        (method, action) if !display => match own_cover::asked(method, action) {
            Some(asked) => Route::OwnCover { book, asked },
            None => Route::Details {
                asked: details::asked(method, action)?,
                book,
            },
        },
        _ => return None,
    })
}

fn mine(method: &Method, rest: &str, display: bool) -> Option<Route> {
    match (method, rest) {
        (&Method::POST, "stats/finishes") if !display => return Some(Route::Finish),
        (&Method::POST, "feedback") => return Some(Route::Feedback { display }),
        _ => {}
    }
    let (book, action) = rest.strip_prefix("books/")?.split_once('/')?;
    let book = super::segment(book)?;
    Some(match (method, action) {
        (&Method::PUT, "marks") => Route::Mark { display, book },
        (&Method::PUT, "cover") if !display => Route::ChooseCover(book),
        (&Method::POST, "start-over") => Route::StartOver { display, book },
        (&Method::POST, "lists") if !display => Route::AddToList(book),
        (&Method::DELETE, list) if !display => Route::RemoveFromList {
            book,
            list: super::segment(list.strip_prefix("lists/")?)?,
        },
        _ => return None,
    })
}

pub(super) async fn serve<S: Services>(api: &Arc<Api<S>>, request: Request, route: Route) -> Result<Response, Request> {
    let (parts, body) = request.into_parts();
    let mut call = Call { parts, body };
    let c = &mut call;
    let (private, result) = match route {
        Route::Notes { display, book } => (Private::Before, book_notes(api, &c.parts, display, book).await),
        Route::AddNote { display, book } => (Private::Before, add_note(api, c, display, book).await),
        Route::NoteReviews(book) => (Private::Before, reviews(api, &c.parts, book).await),
        Route::NoteDraft(book) => (Private::Before, add_draft(api, c, book).await),
        Route::Bookmarks { display, book } => (Private::Before, book_bookmarks(api, &c.parts, display, book).await),
        Route::AddBookmark { display, book } => (Private::Before, add_bookmark(api, c, display, book).await),
        Route::Loans(book) => (Private::Before, book_loans(api, &c.parts, book).await),
        Route::Lend(book) => (Private::Before, lend(api, c, book).await),
        Route::Mark { display, book } => (Private::Before, mark(api, c, display, book).await),
        Route::ChooseCover(book) => (Private::Before, choose_cover(api, c, book).await),
        Route::OwnCover { book, asked } => (Private::Before, own_cover::serve(api, c, book, asked).await),
        Route::Details { book, asked } => (Private::Before, details::serve(api, c, book, asked).await),
        Route::StartOver { display, book } => (Private::After, start_over(api, &c.parts, display, book).await),
        Route::Finish => (Private::Before, change_finish(api, c).await),
        Route::Feedback { display } => (Private::Before, send_feedback(api, c, display).await),
        Route::AddToList(book) => (Private::Before, add_to_list(api, c, book).await),
        Route::RemoveFromList { book, list } => (Private::Before, remove_from_list(api, &c.parts, book, list).await),
    };
    Ok(finish(private, result))
}

async fn signed_in<S: Services>(api: &Arc<Api<S>>, parts: &Parts, display: bool) -> Result<Reader, Stop> {
    let token = early(token(api, parts, display).await)?;
    reader(api, token, display).await
}

async fn in_book<S: Services, T: Send + 'static>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    write: bool,
    block: impl FnOnce(&Connection, &Grant, i64) -> wordperch_store::Result<T> + Send + 'static,
) -> Result<T, Stop> {
    let grant = reader.grant.clone();
    Ok(api
        .db(move |store| {
            let now = now();
            S::AccountsReader::account(store, &grant, write, now, |db| block(db, &grant, now))
        })
        .await?)
}

fn created<T: Serialize>(value: &T) -> Response {
    private_json(StatusCode::CREATED, value)
}

fn refused(code: &'static str) -> Stop {
    Stop::Fail(Error::Failure(code))
}

async fn book_notes<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    display: bool,
    book: String,
) -> Result<Response, Stop> {
    let reader = signed_in(api, parts, display).await?;
    with_book(api, &reader, &book).await?;
    let (listed, editions) = in_book(api, &reader, false, move |db, g, _| {
        let listed = S::LibraryNotes::for_book(db, &g.id, &book)?;
        let editions = chapter_names::editions::<S>(db, &g.id, listed.iter().map(|note| &note.book_id))?;
        Ok((listed, editions))
    })
    .await?;
    let listed = chapter_names::notes(api, &editions, listed).await;
    Ok(ok(&json!({ "notes": listed, "forms": S::LibraryNotebook::forms() })))
}

async fn reviews<S: Services>(api: &Arc<Api<S>>, parts: &Parts, book: String) -> Result<Response, Stop> {
    let reader = signed_in(api, parts, false).await?;
    with_book(api, &reader, &book).await?;
    let found = in_book(api, &reader, false, move |db, g, _| {
        Ok(match S::LibraryNotes::edition_for(db, &g.id, &book)? {
            None => Vec::new(),
            Some(edition) => S::LibraryNotes::reviews(db, &g.id, &book, &edition)?,
        })
    })
    .await?;
    Ok(ok(&json!({ "reviews": found })))
}

async fn book_bookmarks<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    display: bool,
    book: String,
) -> Result<Response, Stop> {
    let reader = signed_in(api, parts, display).await?;
    with_book(api, &reader, &book).await?;
    let mut listed = in_book(api, &reader, false, move |db, g, _| {
        Ok(S::LibraryBookmarks::for_book(db, &g.id, &book)?)
    })
    .await?;
    chapter_names::bookmarks(api, &mut listed).await;
    Ok(ok(&json!({ "bookmarks": listed })))
}

async fn write_request<S: Services, T: serde::de::DeserializeOwned>(
    api: &Arc<Api<S>>,
    call: &mut Call,
    display: bool,
    maximum: usize,
    code: &str,
) -> Result<(Option<Token>, T), Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    let token = early(token(api, &call.parts, display).await)?;
    let input = call.json(maximum, code).await?;
    Ok((token, input))
}

pub(super) async fn edition<S: Services>(api: &Arc<Api<S>>, reader: &Reader, book: &str) -> Result<String, Stop> {
    let (p, b) = (reader.grant.id.clone(), book.to_owned());
    let found = api
        .db(move |store| store.read(|db| Ok(S::LibraryNotes::edition_for(db, &p, &b)?)))
        .await?;
    match found {
        Some(edition) => Ok(edition),
        None => Ok(
            super::prepare::prepare(api, reader, book, super::prepare::Purpose::Background)
                .await?
                .edition_id,
        ),
    }
}

fn placed<S: Services>(db: &Connection, edition: &str, input: &notes::Input) -> wordperch_store::Result<notes::Input> {
    let known = S::LibraryNotes::section_length(db, edition, &input.href)?;
    if known.is_none_or(|length| i64::from(input.end) > i64::try_from(length).unwrap_or(i64::MAX)) {
        return Err(Error::Failure("invalid_note"));
    }
    let mut input = input.clone();
    input.chapter = S::LibraryNotes::chapter(db, edition, &input.href)?.or(input.chapter);
    Ok(input)
}

async fn add_note<S: Services>(
    api: &Arc<Api<S>>,
    call: &mut Call,
    display: bool,
    book: String,
) -> Result<Response, Stop> {
    let (token, input): (_, notes::Input) = write_request(api, call, display, 16_000, "invalid_note").await?;
    S::LibraryNotes::validate(&input)?;
    let reader = reader(api, token, display).await.map_err(sent_later)?;
    if !display
        && let Some(expected) = call.parts.headers.get("X-WordPerch-Reader")
        && expected.as_bytes() != reader.grant.id.as_bytes()
    {
        return Err(refused("checkpoint_reader_changed"));
    }
    with_book(api, &reader, &book).await?;
    let edition = edition(api, &reader, &book).await?;
    let limit = key_limit::of_request(api, &call.parts).await?;
    let note = in_book(api, &reader, true, move |db, g, now| {
        let within = |book: String| limit.checks::<S>(db, "invalid_note", |_| Ok(book));
        if let Some(id) = &input.id
            && let Some(drafted) = S::LibraryNotes::draft_book(db, &g.id, id)?
        {
            within(drafted)?;
        }
        let input = placed::<S>(db, &edition, &input)?;
        let note = S::LibraryNotes::insert(db, &g.id, &book, &edition, &input, now)?;
        within(note.book_id.clone())?;
        Ok(note)
    })
    .await?;
    api.space_changed(&reader.grant.id, &note.book_id);
    Ok(created(&note))
}

async fn add_draft<S: Services>(api: &Arc<Api<S>>, call: &mut Call, book: String) -> Result<Response, Stop> {
    let (token, input): (_, notes::Input) = write_request(api, call, true, 16_000, "invalid_note").await?;
    S::LibraryNotes::validate(&input)?;
    if input.id.is_none() {
        return Err(refused("invalid_note"));
    }
    let reader = reader(api, token, true).await?;
    with_book(api, &reader, &book).await?;
    let edition = edition(api, &reader, &book).await?;
    let device = reader.device.clone();
    let draft = in_book(api, &reader, true, move |db, g, now| {
        let name: Option<String> = match &device {
            Some(id) => S::AccountsDisplay::device_name(db, id)?,
            None => None,
        };
        let input = placed::<S>(db, &edition, &input)?;
        let at = wordperch_library_api::ReaderEdition {
            principal: &g.id,
            book: &book,
            edition: &edition,
        };
        S::LibraryNotes::save_draft(db, at, &input, name.as_deref(), now)
    })
    .await?;
    Ok(created(&draft))
}

async fn add_bookmark<S: Services>(
    api: &Arc<Api<S>>,
    call: &mut Call,
    display: bool,
    book: String,
) -> Result<Response, Stop> {
    let (token, input): (_, bookmarks::Input) = write_request(api, call, display, 4_000, "invalid_bookmark").await?;
    S::LibraryBookmarks::validate(&input)?;
    let reader = reader(api, token, display).await?;
    with_book(api, &reader, &book).await?;
    let edition = edition(api, &reader, &book).await?;
    let mut mark = in_book(api, &reader, true, move |db, g, now| {
        let known = S::LibraryNotes::section_length(db, &edition, &input.href)?;
        let limit = match known {
            Some(0) if S::LibraryBookmarks::scan_page(&input.href) => Some(bookmarks::SCAN_PAGE_DEPTH),
            known => known,
        };
        let offset = usize::try_from(input.offset).unwrap_or(0);
        if limit.is_none_or(|limit| offset > limit) {
            return Err(Error::Failure("invalid_bookmark"));
        }
        let chapter = S::LibraryNotes::chapter(db, &edition, &input.href)?;
        let at = wordperch_library_api::ReaderEdition {
            principal: &g.id,
            book: &book,
            edition: &edition,
        };
        S::LibraryBookmarks::insert(db, at, &input, chapter, now)
    })
    .await?;
    chapter_names::bookmarks(api, std::slice::from_mut(&mut mark)).await;
    Ok(created(&mark))
}

async fn mark<S: Services>(api: &Arc<Api<S>>, call: &mut Call, display: bool, book: String) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    early(id_in(&book, 1..=64, "book_not_found"))?;
    let change: marks::Change = call.json(1_000, "invalid_preferences").await?;
    let token = token(api, &call.parts, display).await?;
    if !display {
        let reader = reader(api, token.clone(), false).await?;
        with_book(api, &reader, &book).await?;
    }
    let ended = starts::finished_at(&call.parts).filter(|_| change.finished == Some(true));
    let marked = act(api, token, display, true, move |db, g, now| {
        let Some(ended) = ended else {
            return S::ReadingMarks::mark(db, &g.id, &book, &change, now);
        };
        let recorded = S::LibraryRecordings::audiobooks_of(db, &book)?;
        let begun = S::Audiobooks::begun_at(db, &g.id, &recorded)?;
        S::ReadingMarks::finished_on(db, &g.id, &book, marks::Ended { at: ended, begun }, now)
    })
    .await?;
    Ok(ok(&marked))
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CoverChoice {
    original: bool,
}

async fn choose_cover<S: Services>(api: &Arc<Api<S>>, call: &mut Call, book: String) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    early(id_in(&book, 1..=64, "book_not_found"))?;
    let choice: CoverChoice = call.json(1_000, "invalid_preferences").await?;
    let token = token(api, &call.parts, false).await?;
    let reader = reader(api, token.clone(), false).await?;
    with_book(api, &reader, &book).await?;
    act(api, token, false, true, move |db, g, now| {
        Ok(S::LibraryCoverChecks::choose_cover(
            db,
            &g.id,
            &book,
            choice.original,
            now,
        )?)
    })
    .await?;
    Ok(no_content())
}

async fn start_over<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    display: bool,
    book: String,
) -> Result<Response, Stop> {
    if !trusted(api, parts) {
        return Err(untrusted());
    }
    id_in(&book, 1..=64, "book_not_found")?;
    let token = token(api, parts, display).await?;
    if !display {
        let reader = reader(api, token.clone(), false).await?;
        with_book(api, &reader, &book).await?;
    }
    act(api, token, display, true, move |db, g, _| {
        let recorded = S::LibraryRecordings::audiobooks_of(db, &book)?;
        S::Audiobooks::start_over(db, &g.id, &recorded)?;
        Ok(S::ReadingMarks::start_over(db, &g.id, &book)?)
    })
    .await?;
    Ok(no_content())
}

async fn change_finish<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    let change: stats::FinishChange = call.json(1_000, "invalid_finish").await?;
    let token = token(api, &call.parts, false).await?;
    if !change.valid() {
        return Err(refused("invalid_finish"));
    }
    if change.at.is_none() {
        let reader = reader(api, token.clone(), false).await?;
        with_book(api, &reader, &change.book_id).await?;
    }
    let finishes = act(api, token, false, true, move |db, g, now| {
        S::ReadingStats::change_finish(db, &g.id, &change, now)
    })
    .await?;
    Ok(ok(&json!({ "finishes": finishes })))
}

async fn send_feedback<S: Services>(api: &Arc<Api<S>>, call: &mut Call, display: bool) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    let input: feedback::Input = call.json(16_000, "invalid_feedback").await?;
    let token = token(api, &call.parts, display).await?;
    if let Some(book) = &input.book_id {
        let reader = reader(api, token.clone(), display).await?;
        if !display {
            with_book(api, &reader, book).await?;
        }
    }
    let item = act(api, token, display, true, move |db, g, now| {
        S::ReadingFeedback::send(db, &g.id, &g.name, &input, now)
    })
    .await?;
    Ok(created(&item))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct ListAdd {
    #[serde(default)]
    list_id: Option<wordperch_core::json::Literal>,
    #[serde(default)]
    title: Option<String>,
}

async fn kavita<S: Services, T>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    answer: Result<T, wordperch_kavita_api::Failure>,
) -> Result<T, Stop> {
    match answer {
        Ok(value) => Ok(value),
        Err(failure) => Err(library_failed(api, reader, failure.0).await),
    }
}

async fn add_to_list<S: Services>(api: &Arc<Api<S>>, call: &mut Call, book: String) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    early(id_in(&book, 1..=64, "book_not_found"))?;
    let input: ListAdd = call.json(1_000, "invalid_list").await?;
    let list_id = input.list_id.map(|id| id.0);
    let token = token(api, &call.parts, false).await?;
    let reader = reader(api, token.clone(), false).await?;
    let title = input
        .title
        .as_deref()
        .map(utf16::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_owned);
    let bad_title = title
        .as_deref()
        .is_some_and(|t| utf16::utf16_len(t) > 120 || t.chars().any(utf16::is_iso_control));
    if list_id.is_none() == title.is_none() || bad_title {
        return Err(refused("invalid_list"));
    }
    with_book(api, &reader, &book).await?;
    let (series, chapter) = upstream_of(api, &reader, book.clone()).await?;
    let upstream = with_upstream(api, &reader).await?;
    let (k, key) = (&upstream.kavita, &upstream.key);
    let list = match (list_id, title) {
        (Some(id), _) => id,
        (None, title) => {
            let made = k.create_reading_list(key, &title.unwrap_or_default()).await;
            kavita(api, &reader, made).await?.id.to_string()
        }
    };
    let items = kavita(api, &reader, k.reading_list_items(key, &list).await).await?;
    if !items.iter().any(|i| is_book(i, &series, &chapter)) {
        let whole = chapter == WHOLE_SERIES;
        let added = k
            .add_to_reading_list(key, &list, &series, (!whole).then_some(chapter.as_str()))
            .await;
        kavita(api, &reader, added).await?;
    }
    let again = super::catalog::reader(api, token, false).await?;
    summaries(api, &again, Some(book)).await
}

async fn remove_from_list<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    book: String,
    list: String,
) -> Result<Response, Stop> {
    if !trusted(api, parts) {
        return Err(untrusted());
    }
    early(id_in(&book, 1..=64, "book_not_found"))?;
    if !super::browse::provider_id(&list) {
        return Err(Stop::Reply(super::support::failure(&Error::Failure("list_not_found"))));
    }
    let token = token(api, parts, false).await?;
    let reader = reader(api, token.clone(), false).await?;
    let (series, chapter) = upstream_of(api, &reader, book.clone()).await?;
    let upstream = with_upstream(api, &reader).await?;
    let (k, key) = (&upstream.kavita, &upstream.key);
    let items = kavita(api, &reader, k.reading_list_items(key, &list).await).await?;
    for item in items.iter().filter(|i| is_book(i, &series, &chapter)) {
        let removed = k.remove_from_reading_list(key, &list, &item.id.to_string()).await;
        kavita(api, &reader, removed).await?;
    }
    let again = super::catalog::reader(api, token, false).await?;
    summaries(api, &again, Some(book)).await
}
