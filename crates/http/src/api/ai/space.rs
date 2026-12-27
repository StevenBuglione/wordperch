use std::collections::HashSet;
use std::sync::Arc;

use axum::http::request::Parts;
use axum::response::Response;
use rusqlite::Connection;
use serde::Deserialize;
use serde_json::{Value, json};
use wordperch_core::utf16;
use wordperch_intelligence_api::projects::ProjectsCalls as _;
use wordperch_intelligence_api::spaces::{Fence, Mark, SharedLedger, Shelf, Sight, Space, SpacesCalls as _, open};
use wordperch_intelligence_api::study::store::StoreCalls as _;
use wordperch_intelligence_api::tasks::model::Message;
use wordperch_intelligence_api::tasks::store::{Tasks as _, now_ms};
use wordperch_intelligence_api::tasks::wire::{Mode, Wire as _};
use wordperch_intelligence_api::threads::{Filter, Threads as _};
use wordperch_library_api::notebook::Notebook as _;
use wordperch_library_api::notes::{Note, Notes as _};
use wordperch_store::{Error, Store, now};

use super::super::Api;
use super::super::access::private_to_ai;
use super::super::account::{Call, Stop, id_in, no_content, ok};
use super::super::book::with_book_titled;
use super::super::catalog;
use super::{account_ids, accounts, again, early_reader, on_threads, reader_id, reply, trust};
use crate::{Ports, Services};

pub(in crate::api) mod noted;

const CHATS: usize = 50;
const NEWEST: usize = 3;
const LINE: usize = 300;

pub(in crate::api) fn settle<S: Services>(
    store: &Store,
    reader: &str,
    book: &str,
    renamed: Option<&str>,
) -> wordperch_store::Result<()> {
    let marks = store.read(|db| S::AiSpaces::unplaced::<Ports<S>>(db, reader, book, renamed))?;
    if marks.is_empty() {
        return Ok(());
    }
    store.write(|tx| S::AiSpaces::put_places(tx, &marks))
}

pub(in crate::api) fn settle_all<S: Services>(
    store: &Store,
    reader: &str,
    books: &[String],
    renamed: Option<&str>,
) -> wordperch_store::Result<()> {
    books
        .iter()
        .try_for_each(|book| settle::<S>(store, reader, book, renamed))
}

pub(in crate::api) fn fences<S: Services>(
    store: &Store,
    reader: &str,
    space: Option<&Space>,
) -> wordperch_store::Result<Vec<Fence>> {
    let books = store.read(|db| match space {
        Some(space) => S::AiSpaces::books_of(db, reader, space),
        None => S::AiSpaces::chat_books(db, reader),
    })?;
    settle_all::<S>(store, reader, &books, None)?;
    store.read(|db| Ok(S::AiSpaces::sight::<Ports<S>>(db, reader, &books)?.fences))
}

pub(super) fn name_sources<S: Services>(
    store: &Store,
    reader: &str,
    thread: &str,
    messages: &mut [Message],
) -> wordperch_store::Result<()> {
    noted::name_notes::<S>(store, reader, messages)?;
    let books = store.read(|db| S::AiSpaces::books_of_chat(db, reader, thread))?;
    if books.is_empty() {
        return Ok(());
    }
    settle_all::<S>(store, reader, &books, None)?;
    store.read(|db| {
        let sight = S::AiSpaces::sight::<Ports<S>>(db, reader, &books)?;
        S::AiSpaces::name_sources(db, reader, Some(&sight), messages)
    })
}

pub(in crate::api) async fn begin<S: Services>(api: &Arc<Api<S>>, reader: &str, space: &Space) -> Result<(), Stop> {
    let (reader, space) = (reader.to_owned(), space.clone());
    Ok(api
        .db(move |store| fences::<S>(store, &reader, Some(&space)).map(drop))
        .await?)
}

pub(super) async fn finish<S: Services>(api: &Arc<Api<S>>, reader: &str, thread: &str) -> Result<Vec<Mark>, Stop> {
    let (reader, thread) = (reader.to_owned(), thread.to_owned());
    Ok(api
        .db(move |store| {
            store.read(|db| {
                let books = S::AiSpaces::books_of_chat(db, &reader, &thread)?;
                S::AiSpaces::furthest::<Ports<S>>(db, &reader, &books)
            })
        })
        .await?)
}

pub(in crate::api) fn brief<S: Services>(
    db: &Connection,
    reader: &str,
    book: &str,
    ledger: &SharedLedger,
) -> wordperch_store::Result<Option<String>> {
    if S::AiSpaces::fence::<Ports<S>>(db, reader, book)?.is_none() {
        return Ok(None);
    }
    let space = Space::Book(book.to_owned());
    let books = S::AiSpaces::books_of(db, reader, &space)?;
    let sight = S::AiSpaces::sight::<Ports<S>>(db, reader, &books)?;
    S::AiSpaces::brief(db, &space, &sight, &mut open(ledger), now_ms())
}

pub(in crate::api) fn ai_on<S: Services>(db: &Connection, reader: &str, book: &str) -> wordperch_store::Result<bool> {
    match private_to_ai::<S>(db, reader, &[book]) {
        Err(Error::Failure("permission_denied")) => Ok(false),
        private => private.map(|private| private == [false]),
    }
}

pub(super) fn may_use_ai<S: Services>(db: &Connection, reader: &str) -> wordperch_store::Result<bool> {
    match private_to_ai::<S>(db, reader, &[]) {
        Err(Error::Failure("permission_denied")) => Ok(false),
        allowed => allowed.map(|_| true),
    }
}

struct Kept {
    notes: Vec<Note>,
    cards_due: usize,
    recap: bool,
    quiz: bool,
}

fn kept<S: Services>(
    db: &Connection,
    reader: &str,
    book: &str,
    fence: Option<&Fence>,
) -> wordperch_store::Result<Kept> {
    let Some(fence) = fence else {
        return Ok(Kept {
            notes: Vec::new(),
            cards_due: 0,
            recap: false,
            quiz: false,
        });
    };
    let mut notes = S::LibraryNotes::for_book(db, reader, book)?;
    notes.retain(|note| note.placement.is_none());
    let spots: Vec<(String, i32)> = notes.iter().map(|note| (note.href.clone(), note.start)).collect();
    let mut reached = S::AiSpaces::places::<Ports<S>>(db, fence, &spots)?.into_iter();
    notes.retain(|_| reached.next().unwrap_or(false));
    notes.sort_by_key(|note| std::cmp::Reverse(note.updated_at));
    let due = S::LibraryNotebook::notes_due(db, reader, book, now())?;
    let seen: HashSet<&str> = notes.iter().map(|note| note.id.as_str()).collect();
    let study = S::AiStudyStore::load(db, reader, book, &fence.edition)?;
    Ok(Kept {
        cards_due: due.iter().filter(|id| seen.contains(id.as_str())).count(),
        recap: notes.iter().any(|note| note.body.ends_with("#recap")),
        quiz: study.active.is_some_and(|page| page.mode == "quiz") || study.record.attempts > 0,
        notes,
    })
}

fn shown(notes: &[Note], highlights: bool) -> Value {
    let mine = |note: &&Note| utf16::is_blank(&note.body) == highlights;
    let newest: Vec<Value> = notes
        .iter()
        .filter(mine)
        .take(NEWEST)
        .map(|note| {
            json!({
                "id": note.id,
                "quote": utf16::take(&note.quote, LINE),
                "text": utf16::take(&note.body, LINE),
                "chapter": note.chapter,
                "href": note.href,
                "start": note.start,
                "end": note.end,
                "updatedAt": note.updated_at,
            })
        })
        .collect();
    json!({"count": notes.iter().filter(mine).count(), "newest": newest})
}

pub(super) async fn space_route<S: Services>(api: &Arc<Api<S>>, parts: &Parts, book: String) -> Result<Response, Stop> {
    let (reader, token) = early_reader(api, parts, false).await?;
    id_in(&book, 1..=128, "book_not_found")?;
    let opened = catalog::reader(api, token, false).await?;
    let title = with_book_titled(api, &opened, &book).await?;
    let ids = account_ids(api, &reader).await?;
    let page = on_threads(api, move |t| {
        let store = t.tasks().store();
        let ai = store.read(|db| ai_on::<S>(db, &reader, &book))?;
        let space = Space::Book(book.clone());
        let seen = if ai {
            fences::<S>(store, &reader, Some(&space))?
        } else {
            Vec::new()
        };
        store.read(|db| {
            let fence = S::AiSpaces::fence::<Ports<S>>(db, &reader, &book)?;
            let kept = kept::<S>(db, &reader, &book, fence.as_ref())?;
            let (mut chats, shelf) = if ai {
                let filter = Filter {
                    book: Some(book.clone()),
                    fences: Some(seen.clone()),
                    ..Filter::default()
                };
                let listed = t.list(db, &reader, &filter, &accounts::<S>(reader.clone(), ids.clone()))?;
                let sight = Sight {
                    fences: seen,
                    shut: Vec::new(),
                };
                let shelf = S::AiSpaces::shelf(db, &reader, &space, &sight)?;
                (listed.threads, shelf)
            } else {
                (Vec::new(), Shelf::default())
            };
            let all = chats.len();
            chats.retain(|chat| !chat.later);
            let count = chats.len();
            chats.truncate(CHATS);
            let moved = S::AiProjects::moved(db, &reader, &book)?;
            Ok::<_, Error>(json!({
                "book": book,
                "title": title,
                "ai": ai,
                "chats": chats.wire(Mode::Full),
                "chatCount": count,
                "laterChats": all - count,
                "archivedChats": shelf.archived_chats,
                "known": shelf.known.wire(Mode::Full),
                "laterKnown": shelf.later,
                "notes": shown(&kept.notes, false),
                "highlights": shown(&kept.notes, true),
                "cardsDue": kept.cards_due,
                "hasRecap": kept.recap,
                "hasQuiz": kept.quiz,
                "moved": moved.wire(Mode::Full),
            }))
        })
    })
    .await?;
    Ok(ok(&page))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Correction {
    text: String,
}

async fn space_of_item<S: Services>(api: &Arc<Api<S>>, reader: &str, item: &str) -> Result<Space, Stop> {
    let (reader, item) = (reader.to_owned(), item.to_owned());
    Ok(api
        .db(move |store| store.read(|db| S::AiSpaces::space_of(db, &reader, &item)))
        .await?)
}

pub(super) async fn correct_route<S: Services>(
    api: &Arc<Api<S>>,
    call: &mut Call,
    id: String,
) -> Result<Response, Stop> {
    trust(api, &call.parts)?;
    let (reader, token) = reader_id(api, &call.parts, false).await?;
    let input: Correction = call.json(4096, "invalid_ai_known").await.map_err(again)?;
    id_in(&id, 1..=64, "ai_known_not_found")?;
    let space = space_of_item(api, &reader, &id).await?;
    let opened = catalog::reader(api, token, false).await?;
    if let Space::Book(book) = &space {
        with_book_titled(api, &opened, book).await?;
    }
    let (who, at) = (reader.clone(), space.clone());
    let known = api
        .db(move |store| {
            let on = store.read(|db| match &at {
                Space::Book(book) => ai_on::<S>(db, &who, book),
                Space::Project(_) => may_use_ai::<S>(db, &who),
            })?;
            if !on {
                return Err(Error::Failure("ai_known_not_found"));
            }
            fences::<S>(store, &who, Some(&at))?;
            store.write(|tx| S::AiSpaces::correct::<Ports<S>>(tx, &who, &id, &input.text, now_ms()))
        })
        .await?;
    api.shared_changed(&reader, space);
    Ok(reply(&known))
}

pub(super) async fn forget_route<S: Services>(api: &Arc<Api<S>>, parts: &Parts, id: String) -> Result<Response, Stop> {
    trust(api, parts)?;
    let (reader, _) = reader_id(api, parts, false).await?;
    id_in(&id, 1..=64, "ai_known_not_found")?;
    let space = space_of_item(api, &reader, &id).await?;
    let who = reader.clone();
    api.db(move |store| store.write(|tx| S::AiSpaces::forget(tx, &who, &id, now_ms())))
        .await?;
    api.shared_changed(&reader, space);
    Ok(no_content())
}

pub(super) async fn forget_all_route<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    book: String,
) -> Result<Response, Stop> {
    trust(api, parts)?;
    let (reader, _) = reader_id(api, parts, false).await?;
    id_in(&book, 1..=128, "book_not_found")?;
    let (who, space) = (reader.clone(), Space::Book(book.clone()));
    api.db(move |store| store.write(|tx| S::AiSpaces::forget_all(tx, &who, &space, now_ms())))
        .await?;
    api.space_changed(&reader, &book);
    Ok(no_content())
}

#[cfg(test)]
#[expect(clippy::disallowed_methods, reason = "the tests seed the database directly")]
pub(in crate::api) mod tests;
