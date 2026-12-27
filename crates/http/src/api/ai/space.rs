use std::collections::HashSet;
use std::sync::Arc;

use axum::http::request::Parts;
use axum::response::Response;
use rusqlite::Connection;
use serde::Deserialize;
use serde_json::{Value, json};
use wordperch_core::utf16;
use wordperch_intelligence_api::spaces::{Fence, Mark, SharedLedger, Shelf, Space, SpacesCalls as _, open};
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

pub(super) fn fences<S: Services>(
    store: &Store,
    reader: &str,
    book: Option<&str>,
) -> wordperch_store::Result<Vec<Fence>> {
    let mut books = store.read(|db| S::AiSpaces::chat_books(db, reader))?;
    books.retain(|known| book.is_none_or(|only| only == known));
    for book in &books {
        settle::<S>(store, reader, book, None)?;
    }
    store.read(|db| {
        let found = books
            .iter()
            .filter_map(|book| S::AiSpaces::fence::<Ports<S>>(db, reader, book).transpose());
        found.collect()
    })
}

pub(super) fn name_sources<S: Services>(
    store: &Store,
    reader: &str,
    book: Option<&str>,
    messages: &mut [Message],
) -> wordperch_store::Result<()> {
    noted::name_notes::<S>(store, reader, messages)?;
    let Some(book) = book else {
        return Ok(());
    };
    settle::<S>(store, reader, book, None)?;
    store.read(|db| {
        let fence = S::AiSpaces::fence::<Ports<S>>(db, reader, book)?.unwrap_or_else(|| Fence {
            book: book.to_owned(),
            edition: String::new(),
            section: 0,
            offset: 0,
        });
        S::AiSpaces::name_sources(db, reader, Some(&fence), messages)
    })
}

pub(in crate::api) async fn begin<S: Services>(api: &Arc<Api<S>>, reader: &str, book: &str) -> Result<(), Stop> {
    let (reader, book) = (reader.to_owned(), book.to_owned());
    Ok(api.db(move |store| settle::<S>(store, &reader, &book, None)).await?)
}

pub(super) async fn finish<S: Services>(api: &Arc<Api<S>>, reader: &str, book: &str) -> Result<Option<Mark>, Stop> {
    let (reader, book) = (reader.to_owned(), book.to_owned());
    Ok(api
        .db(move |store| store.read(|db| S::AiSpaces::furthest::<Ports<S>>(db, &reader, &book)))
        .await?)
}

pub(in crate::api) fn brief<S: Services>(
    db: &Connection,
    reader: &str,
    book: &str,
    ledger: &SharedLedger,
) -> wordperch_store::Result<Option<String>> {
    let fence = S::AiSpaces::fence::<Ports<S>>(db, reader, book)?;
    let space = Space::Book(book.to_owned());
    S::AiSpaces::brief(db, &space, fence.as_ref(), &mut open(ledger), now_ms())
}

pub(in crate::api) fn ai_on<S: Services>(db: &Connection, reader: &str, book: &str) -> wordperch_store::Result<bool> {
    match private_to_ai::<S>(db, reader, &[book]) {
        Err(Error::Failure("permission_denied")) => Ok(false),
        private => private.map(|private| private == [false]),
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
        if ai {
            settle::<S>(store, &reader, &book, None)?;
        }
        store.read(|db| {
            let fence = S::AiSpaces::fence::<Ports<S>>(db, &reader, &book)?;
            let kept = kept::<S>(db, &reader, &book, fence.as_ref())?;
            let (mut chats, shelf) = if ai {
                let filter = Filter {
                    book: Some(book.clone()),
                    fences: Some(fence.iter().cloned().collect()),
                    ..Filter::default()
                };
                let listed = t.list(db, &reader, &filter, &accounts::<S>(reader.clone(), ids.clone()))?;
                let shelf = S::AiSpaces::shelf(db, &reader, &Space::Book(book.clone()), fence.as_ref())?;
                (listed.threads, shelf)
            } else {
                (Vec::new(), Shelf::default())
            };
            let all = chats.len();
            chats.retain(|chat| !chat.later);
            let count = chats.len();
            chats.truncate(CHATS);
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

async fn book_of_item<S: Services>(api: &Arc<Api<S>>, reader: &str, item: &str) -> Result<String, Stop> {
    let (reader, item) = (reader.to_owned(), item.to_owned());
    let Space::Book(book) = api
        .db(move |store| store.read(|db| S::AiSpaces::space_of(db, &reader, &item)))
        .await?;
    Ok(book)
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
    let book = book_of_item(api, &reader, &id).await?;
    let opened = catalog::reader(api, token, false).await?;
    with_book_titled(api, &opened, &book).await?;
    let (who, at) = (reader.clone(), book.clone());
    let known = api
        .db(move |store| {
            if !store.read(|db| ai_on::<S>(db, &who, &at))? {
                return Err(Error::Failure("ai_known_not_found"));
            }
            settle::<S>(store, &who, &at, None)?;
            store.write(|tx| S::AiSpaces::correct::<Ports<S>>(tx, &who, &id, &input.text, now_ms()))
        })
        .await?;
    api.space_changed(&reader, &book);
    Ok(reply(&known))
}

pub(super) async fn forget_route<S: Services>(api: &Arc<Api<S>>, parts: &Parts, id: String) -> Result<Response, Stop> {
    trust(api, parts)?;
    let (reader, _) = reader_id(api, parts, false).await?;
    id_in(&id, 1..=64, "ai_known_not_found")?;
    let book = book_of_item(api, &reader, &id).await?;
    let who = reader.clone();
    api.db(move |store| store.write(|tx| S::AiSpaces::forget(tx, &who, &id, now_ms())))
        .await?;
    api.space_changed(&reader, &book);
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
