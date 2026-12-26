use rusqlite::Connection;
use std::collections::HashMap;
use wordperch_core::reading::kavita::{KavitaProgress, kavita_time};
use wordperch_core::utf16;
use wordperch_library_api::catalog::query::{Query, View};
use wordperch_library_api::home::books;
use wordperch_library_api::home::books::Series;
use wordperch_library_api::home::cinema::{Book, Summary};
use wordperch_library_api::{
    catalog::query::QueryCalls as _, catalog::states::States as _, copies::Copies as _, home::books::Books as _,
    home::cinema::Cinema as _, recordings::Recordings as _, works::Works as _,
};
use wordperch_store::now;

use super::{Ask, Source, started};
use crate::Services;

pub(in crate::api::home) type Progress = HashMap<String, KavitaProgress>;

pub(in crate::api::home) fn last_read(progress: &Progress, id: &str) -> i64 {
    kavita_time(progress.get(id).and_then(|p| p.last_read_at.as_deref()))
}

pub(in crate::api::home) struct Listed {
    pub(super) books: Vec<Book>,
    pub(super) summaries: HashMap<String, Summary>,
    pub(in crate::api::home) progress: Progress,
    pub(in crate::api::home) ordered: Vec<(String, KavitaProgress)>,
    pub(in crate::api::home) started: Vec<(Book, i64)>,
    pub(in crate::api::home) kavita_only: Vec<(Book, i64)>,
}

pub(super) fn placed<S: Services>(
    db: &Connection,
    principal: &str,
    book: Book,
    summary: Option<&Summary>,
    within: Option<&View>,
) -> wordperch_store::Result<Book> {
    if summary.is_some_and(|s| s.checkpoint) {
        return Ok(book);
    }
    let edition = summary.map(|s| s.edition.as_str());
    Ok(
        match S::LibraryCatalogStates::library_standing(db, principal, &book.id, edition, within)? {
            Some(progress) => book.from_library(progress),
            None => book,
        },
    )
}

fn listed<S: Services>(
    tx: &Connection,
    ask: &Ask,
    every: &books::Every,
) -> wordperch_store::Result<(Vec<Book>, HashMap<String, Summary>)> {
    let (connection, libraries) = (&ask.reader.connection, ask.library_ids());
    let mut paired: Vec<(String, &Series)> = Vec::new();
    for row in &ask.rows {
        let id = if ask.source.ready() {
            row.id.clone()
        } else {
            wordperch_library_api::catalog::query::scoped(connection, &row.id)
        };
        let all: Vec<String> = every
            .of_series(&id)
            .filter(|b| b.allowed(&libraries, ask.age, &ask.shown))
            .take(60)
            .map(|b| b.id.clone())
            .collect();
        let ids = if !all.is_empty() {
            all
        } else if ask.source.ready() {
            continue;
        } else {
            let first = match S::LibraryCopies::first_of(tx, connection, &row.id)? {
                Some(copy) => S::LibraryWorks::canonical(tx, &copy.work)?,
                None => S::LibraryCopies::find_or_create(tx, connection, &row.id, "0", now(), || Ok(None))?.work,
            };
            vec![first]
        };
        for id in ids {
            if paired.iter().all(|(known, _)| *known != id) {
                paired.push((id, row));
            }
        }
    }
    let ids: Vec<String> = paired.iter().map(|(id, _)| id.clone()).collect();
    let summaries = S::LibraryHomeCinema::summaries(tx, &ask.reader.grant.id, &ids)?;
    let mut list = Vec::with_capacity(paired.len());
    for (id, row) in &paired {
        let known = match every
            .copies(id)
            .next_back()
            .filter(|b| b.allowed(&libraries, ask.age, &ask.shown))
        {
            Some(b) => Some(b.title.clone()),
            None if !ask.source.ready() => S::LibraryCatalogQuery::book(tx, connection, id)?.map(|b| b.title),
            None => None,
        };
        let title = known
            .filter(|t| !utf16::is_blank(t))
            .unwrap_or_else(|| row.name.clone());
        let library = ask.library(&row.library_id).unwrap_or_default();
        let mut book = Book::cinema(id, &title, library, summaries.get(id), ask.cover(id));
        if book.author.is_none() {
            book.author = ask.authors.get(&row.id).cloned().flatten();
        }
        list.push(placed::<S>(
            tx,
            &ask.reader.grant.id,
            book,
            summaries.get(id),
            ask.view.limit(),
        )?);
    }
    Ok((list, summaries))
}

pub(super) fn in_progress<S: Services>(
    tx: &Connection,
    ask: &Ask,
    every: &books::Every,
) -> wordperch_store::Result<Listed> {
    let (list, summaries) = listed::<S>(tx, ask, every)?;
    let principal = &ask.reader.grant.id;
    let ordered = if ask.source == Source::Catalogue {
        let mut all = Vec::new();
        for scope in &ask.view.sources {
            all.extend(S::LibraryHomeBooks::kavita_progress(tx, principal, &scope.connection)?);
        }
        all
    } else {
        Vec::new()
    };
    let progress: Progress = ordered.iter().cloned().collect();
    let mut started = Vec::new();
    for book in list.iter().filter(|b| started_book(&summaries, b)) {
        let Some(s) = summaries.get(&book.id) else {
            continue;
        };
        started.push((book.clone(), s.saved_at.max(last_read(&progress, &book.id))));
    }
    let mut elsewhere: Vec<&(String, KavitaProgress)> = ordered
        .iter()
        .filter(|(_, p)| p.pages > 0 && p.pages_read < p.pages)
        .collect();
    elsewhere.sort_by(|a, b| {
        let at = |p: &KavitaProgress| p.last_read_at.clone().unwrap_or_default();
        utf16::compare(&at(&b.1), &at(&a.1))
    });
    let mut kavita_only = heard_last::<S>(tx, ask, &mut started)?;
    for (id, _) in elsewhere {
        let Some(b) = S::LibraryCatalogQuery::book(tx, &ask.reader.connection, id)? else {
            continue;
        };
        if !S::LibraryCatalogQuery::view_allows(&ask.view, tx, &b)? {
            continue;
        }
        if started.iter().chain(&kavita_only).any(|(s, _)| s.id == b.id) {
            continue;
        }
        let summary = summaries.get(&b.id);
        let library = ask.library(&b.library_id).unwrap_or_default();
        let mut book = Book::cinema(&b.id, &b.title, library, summary, ask.cover(&b.id));
        book.author = b.author().map(str::to_owned);
        let book = placed::<S>(tx, principal, book, summary, ask.view.limit())?;
        kavita_only.push((book, last_read(&progress, &b.id)));
    }
    Ok(Listed {
        books: list,
        summaries,
        progress,
        ordered,
        started,
        kavita_only,
    })
}

fn heard_last<S: Services>(
    tx: &Connection,
    ask: &Ask,
    started: &mut [(Book, i64)],
) -> wordperch_store::Result<Vec<(Book, i64)>> {
    let mut only_heard = Vec::new();
    if ask.source != Source::Catalogue {
        return Ok(only_heard);
    }
    for (id, at) in S::LibraryRecordings::listening(tx, &ask.view, &ask.reader.grant.id)? {
        if let Some((_, last)) = started.iter_mut().find(|(book, _)| book.id == id) {
            *last = at.max(*last);
            continue;
        }
        let asked = Query {
            only: Some(vec![id]),
            limit: 1,
            ..Query::default()
        };
        let Some(found) = S::LibraryCatalogQuery::view_books(&ask.view, tx, &asked)?.rows.pop() else {
            continue;
        };
        let library = ask.library(&found.library_id).unwrap_or_default();
        let mut book = Book::cinema(&found.id, &found.title, library, None, ask.cover(&found.id));
        book.author = found.author().map(str::to_owned);
        only_heard.push((book, at));
    }
    Ok(only_heard)
}

fn started_book(summaries: &HashMap<String, Summary>, book: &Book) -> bool {
    started(summaries, book)
}
