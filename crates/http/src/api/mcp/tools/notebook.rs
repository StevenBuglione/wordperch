use rusqlite::Connection;
use serde_json::{Map, Value, json};
use std::collections::HashSet;
use std::sync::Arc;
use wordperch_core::utf16;
use wordperch_library_api::catalog::query::QueryCalls as _;
use wordperch_library_api::catalog::sync::Sync as _;
use wordperch_library_api::notebook::Notebook as _;
use wordperch_library_api::notes::Notes as _;

use wordperch_library_api::catalog::query::View;
use wordperch_library_api::notes;
use wordperch_library_provider_api::AgeLimit;
use wordperch_mcp_api::rpc::Arguments;
use wordperch_mcp_api::tokens::AgentAccess;
use wordperch_store::Error;

use super::super::super::Api;
use super::super::super::account::Stop;
use super::super::super::book::with_book;
use super::super::super::catalog::{Reader, Upstream, combined, for_agent};
use super::{Fail, failure, open_to_ai};
use crate::Services;
use crate::api::access::private_to_ai;

pub(super) fn agent_note(note: &notes::Note, title: Option<String>) -> Value {
    let mut out = Map::new();
    out.insert("id".into(), note.id.clone().into());
    out.insert("bookId".into(), note.book_id.clone().into());
    if let Some(title) = title {
        out.insert("bookTitle".into(), title.into());
    }
    if let Some(chapter) = note.chapter {
        out.insert("chapter".into(), chapter.into());
    }
    out.insert("quote".into(), note.quote.clone().into());
    out.insert("note".into(), note.body.clone().into());
    if let Some(author) = &note.author {
        out.insert("author".into(), author.clone().into());
    }
    out.insert("createdAt".into(), note.created_at.into());
    out.insert("updatedAt".into(), note.updated_at.into());
    Value::Object(out)
}

pub(in crate::api) async fn visible<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    ids: Vec<String>,
) -> Result<HashSet<String>, Stop> {
    if ids.is_empty() {
        return Ok(HashSet::new());
    }
    seen_in(api, &combined(api, reader).await?, reader, ids).await
}

pub(in crate::api) async fn seen_in<S: Services>(
    api: &Arc<Api<S>>,
    upstream: &Upstream<S::KavitaClient>,
    reader: &Reader,
    ids: Vec<String>,
) -> Result<HashSet<String>, Stop> {
    let (view, age) = (upstream.view(), upstream.age);
    let (p, c, asked) = (reader.grant.id.clone(), reader.connection.clone(), ids.clone());
    let decided: Vec<Option<bool>> = api
        .db(move |store| store.read(|db| decided::<S>(db, (&view, age), &p, &c, &asked)))
        .await?;
    let mut out = HashSet::new();
    for (id, known) in ids.into_iter().zip(decided) {
        let sees = match known {
            Some(sees) => sees,
            None => match with_book(api, reader, &id).await {
                Ok(()) => true,
                Err(Stop::Fail(Error::Failure(_))) => false,
                Err(other) => return Err(other),
            },
        };
        if sees {
            out.insert(id);
        }
    }
    Ok(out)
}

pub(super) fn decided<S: Services>(
    db: &Connection,
    (view, age): (&View, Option<AgeLimit>),
    principal: &str,
    connection: &str,
    asked: &[String],
) -> wordperch_store::Result<Vec<Option<bool>>> {
    if !S::LibraryCatalogSync::browsable(db, principal, connection, age)? {
        return Ok(vec![None; asked.len()]);
    }
    let mut listed = Vec::new();
    for id in asked {
        if S::LibraryCatalogQuery::book(db, connection, id)?.is_some() {
            listed.push(id.clone());
        }
    }
    let seen: HashSet<String> = S::LibraryCatalogQuery::view_visible_books(view, db, &listed)?
        .into_iter()
        .collect();
    Ok(asked
        .iter()
        .map(|id| listed.contains(id).then(|| seen.contains(id)))
        .collect())
}

pub(super) async fn titles<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    books: Vec<String>,
) -> Result<Vec<Option<String>>, Stop> {
    let person = reader.grant.id.clone();
    Ok(api
        .db(move |store| {
            store.read(|db| {
                books
                    .iter()
                    .map(|b| Ok(S::LibraryCatalogQuery::book_of(db, &person, b)?.map(|l| l.title)))
                    .collect()
            })
        })
        .await?)
}

pub(super) async fn notes_of<S: Services>(
    api: &Arc<Api<S>>,
    access: &AgentAccess,
    args: &Arguments<'_>,
    words: bool,
) -> Result<String, Fail> {
    let book = args.string("book_id", 200)?.filter(|b| !utf16::is_blank(b));
    let limit = args.int("limit", 1, 100)?.unwrap_or(30);
    let reader = for_agent(api, &access.principal).await?;
    if let Some(book) = &book {
        with_book(api, &reader, book).await?;
    }
    let p = access.principal.clone();
    let rows = api
        .db(move |store| store.read(|db| kept_notes::<S>(db, &p, book.as_deref(), limit, words)))
        .await?;
    let seen = visible(api, &reader, distinct(rows.iter().map(|n| &n.book_id))).await?;
    let shown: Vec<notes::Note> = rows
        .into_iter()
        .filter(|n| seen.contains(&n.book_id))
        .take(usize::try_from(limit).unwrap_or(0))
        .collect();
    let named = titles(api, &reader, shown.iter().map(|n| n.book_id.clone()).collect()).await?;
    let listed: Vec<Value> = shown.iter().zip(named).map(|(n, t)| agent_note(n, t)).collect();
    let key = if words { "notes" } else { "highlights" };
    Ok(json!({ key: listed }).to_string())
}

pub(super) fn kept_notes<S: Services>(
    db: &Connection,
    principal: &str,
    book: Option<&str>,
    limit: i32,
    words: bool,
) -> wordperch_store::Result<Vec<notes::Note>> {
    let mut rows = match book {
        Some(book) => {
            open_to_ai::<S>(db, principal, book)?;
            S::LibraryNotes::for_book(db, principal, book)?
        }
        None => S::LibraryNotebook::recent_notes(db, principal, (limit * 4).min(400))?,
    };
    rows.retain(|note| !words || !utf16::is_blank(&note.body));
    Ok(rows)
}

pub(super) fn distinct<'a>(ids: impl Iterator<Item = &'a String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for id in ids {
        if !out.contains(id) {
            out.push(id.clone());
        }
    }
    out
}

pub(super) async fn note<S: Services>(
    api: &Arc<Api<S>>,
    access: &AgentAccess,
    args: &Arguments<'_>,
) -> Result<String, Fail> {
    let id = args.required("note_id", 64)?;
    let reader = for_agent(api, &access.principal).await?;
    let p = access.principal.clone();
    let found = api
        .db(move |store| {
            store.read(|db| {
                let note = S::LibraryNotes::one(db, &p, &id)?.map(|(note, _)| note);
                let book = note.as_ref().map_or("", |note| note.book_id.as_str());
                let private = private_to_ai::<S>(db, &p, &[book])?.contains(&true);
                Ok(note.filter(|_| !private))
            })
        })
        .await?;
    let note = found.ok_or_else(|| failure("note_not_found"))?;
    if !visible(api, &reader, vec![note.book_id.clone()])
        .await?
        .contains(&note.book_id)
    {
        return Err(failure("note_not_found"));
    }
    let title = titles(api, &reader, vec![note.book_id.clone()]).await?.pop().flatten();
    Ok(agent_note(&note, title).to_string())
}
