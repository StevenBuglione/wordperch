use axum::response::Response;
use rusqlite::Connection;
use std::collections::HashMap;
use std::sync::Arc;
use wordperch_accounts_api::reader::Reader as _;
use wordperch_library_api::home::cinema::{Book, Home, Summary};
use wordperch_library_api::{
    catalog::query::QueryCalls as _, home::cinema::Cinema as _, notebook::Notebook as _, offline::Offline as _,
};
use wordperch_store::now;

use super::super::super::Api;
use super::super::super::account::{Stop, ok};
use super::super::super::catalog::{Reader, out_of_reach};
use super::super::super::chapter_names;
use crate::Services;
use std::path::Path;

use super::{device_name, leave_off, link_again, started, with_facts, without};

pub(super) async fn offline_home<S: Services>(api: &Arc<Api<S>>, reader: Reader, code: &str) -> Result<Response, Stop> {
    let first = out_of_reach(api, &reader, code).await?;
    let originals = api.prepare.dirs.originals();
    let mut home = api
        .db(move |store| {
            store.read(|db| {
                let page = offline_page::<S>(db, &reader, &originals)?;
                Ok(Home {
                    arriving: first.arriving,
                    arriving_from: first.from,
                    silent_for_a_while: first.silent_for_a_while,
                    ..page
                })
            })
        })
        .await?;
    chapter_names::home(api, &mut home).await;
    Ok(ok(&home))
}

fn offline_page<S: Services>(db: &Connection, reader: &Reader, originals: &Path) -> wordperch_store::Result<Home> {
    let now = now();
    S::AccountsReader::require_current(db, &reader.grant, &reader.connection, now)?;
    let readable = readable::<S>(db, &reader.grant.id, originals, now)?;
    let ids: Vec<String> = readable.iter().map(|(w, _)| w.clone()).collect();
    let summaries = S::LibraryHomeCinema::summaries(db, &reader.grant.id, &ids)?;
    let mut list = Vec::new();
    for (work, title) in &readable {
        list.push(offline_book::<S>(db, reader, work, title, &summaries)?);
    }
    let leave_off = leave_off::<S>(db, &reader.grant.id)?;
    let mut reading: Vec<Book> = list
        .iter()
        .filter(|b| started(&summaries, b) && !leave_off.contains(&b.id))
        .cloned()
        .collect();
    reading.sort_by_key(|b| std::cmp::Reverse(summaries.get(&b.id).map_or(0, |s| s.recency)));
    let featured = reading
        .first()
        .or_else(|| list.iter().find(|b| !leave_off.contains(&b.id)))
        .cloned();
    let home = Home {
        device_name: device_name::<S>(db, reader)?,
        reader_name: reader.grant.name.clone(),
        can_read: true,
        reading: without(reading, featured.as_ref()),
        featured,
        books: list,
        notes: S::LibraryNotebook::brief(db, &reader.grant.id, 24, None)?,
        presentation: None,
        up_next: Vec::new(),
        catch_up: Vec::new(),
        passage: None,
        shelves: Vec::new(),
        highlight: None,
        library_offline: true,
        no_library: false,
        arriving: None,
        arriving_from: Vec::new(),
        silent_for_a_while: false,
        link_again: link_again::libraries::<S>(db, &reader.grant, now)?,
    };
    with_facts::<S>(db, &reader.grant.id, None, home)
}

fn readable<S: Services>(
    db: &Connection,
    principal: &str,
    originals: &Path,
    now: i64,
) -> wordperch_store::Result<Vec<(String, String)>> {
    let mut readable = Vec::new();
    for (work, title) in S::LibraryOffline::books(db, principal, now)? {
        if S::LibraryOffline::copy(db, &work, originals)?.is_some() {
            readable.push((work, title));
        }
    }
    Ok(readable)
}

fn offline_book<S: Services>(
    db: &Connection,
    reader: &Reader,
    work: &str,
    title: &str,
    summaries: &HashMap<String, Summary>,
) -> wordperch_store::Result<Book> {
    let cover = if reader.device.is_some() {
        format!("display/covers/{work}")
    } else {
        format!("books/{work}/cover")
    };
    let mut book = Book::cinema(work, title, "", summaries.get(work), cover);
    book.author =
        S::LibraryCatalogQuery::book_of(db, &reader.grant.id, work)?.and_then(|b| b.author().map(str::to_owned));
    super::progress::placed::<S>(db, &reader.grant.id, book, summaries.get(work), None)
}
