use wordperch_library_api::catalog::query::QueryCalls as _;
use wordperch_library_api::catalog::states::States as _;
use wordperch_library_api::events::Events as _;
use wordperch_library_api::shelves::Shelves as _;

use std::sync::Arc;

use rusqlite::Connection;
use wordperch_library_api::catalog::query::{Book, Query, View};
use wordperch_library_api::shelves;
use wordperch_store::Error;

use super::super::Api;
use super::super::account::Stop;
use super::super::catalog::Reader;
use super::shelf::{Lists, Owner, shelf_query, split};
use super::{ShelfBook, shelf_book, view};
use crate::Services;

const PAGE: i64 = 200;

pub(in crate::api) struct Listing {
    pub(in crate::api) shelf: shelves::Shelf,
    pub(in crate::api) books: Vec<ShelfBook>,
    pub(in crate::api) more: bool,
}

pub(in crate::api) fn own_shelf<S: Services>(
    db: &Connection,
    reader: &Reader,
    id: &str,
) -> wordperch_store::Result<shelves::Shelf> {
    S::LibraryShelves::list(db, &reader.grant.id, &reader.connection, None)?
        .mine
        .into_iter()
        .find(|shelf| shelf.id == id)
        .ok_or(Error::Failure("shelf_not_found"))
}

struct Asked<'a> {
    view: &'a View,
    libraries: &'a [(String, String)],
    reader: &'a Reader,
    is_ready: bool,
}

pub(in crate::api) async fn listing<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    id: String,
    window: (usize, usize),
) -> Result<Listing, Stop> {
    let (upstream, view, is_ready) = view(api, reader).await?;
    let (reader, libraries) = (reader.clone(), upstream.libraries.clone());
    let listed = api.db(move |store| {
        let asked = Asked {
            view: &view,
            libraries: &libraries,
            reader: &reader,
            is_ready,
        };
        store.read(|db| listed::<S>(db, &asked, &id, window))
    });
    Ok(listed.await?)
}

fn listed<S: Services>(
    db: &Connection,
    asked: &Asked<'_>,
    id: &str,
    (skip, take): (usize, usize),
) -> wordperch_store::Result<Listing> {
    let reader = asked.reader;
    if !super::super::prepare::still::<S>(db, reader)? {
        return Err(Error::Failure("sign_in_required"));
    }
    let shelf = own_shelf::<S>(db, reader, id)?;
    if !asked.is_ready {
        return Err(Error::Failure("catalog_not_ready"));
    }
    let owner = Owner {
        principal: &reader.grant.id,
        connection: &reader.connection,
    };
    let states = S::LibraryCatalogStates::reading_states(db, owner.principal, owner.connection)?;
    let (reading, finished) = split(&states);
    let lists = Lists {
        reading: &reading,
        finished: &finished,
    };
    let by_shelf = Query {
        sort: "shelf".into(),
        ..Query::default()
    };
    let query = shelf_query::<S>(db, owner, id, by_shelf, lists, None)?;
    let found = open_books::<S>(db, asked.view, owner.principal, &query, skip + take + 1)?;
    let books = found.iter().skip(skip).take(take);
    Ok(Listing {
        shelf,
        more: found.len() > skip + take,
        books: books
            .map(|book| shelf_book(book, asked.libraries, states.get(&book.id)))
            .collect(),
    })
}

fn shown_to_ai<S: Services>(db: &Connection, principal: &str, books: Vec<Book>) -> wordperch_store::Result<Vec<Book>> {
    let mut shown = Vec::new();
    for book in books {
        if !S::LibraryEvents::private_book(db, principal, &book.id)? {
            shown.push(book);
        }
    }
    Ok(shown)
}

fn open_books<S: Services>(
    db: &Connection,
    view: &View,
    principal: &str,
    query: &Query,
    wanted: usize,
) -> wordperch_store::Result<Vec<Book>> {
    let mut open = Vec::new();
    let mut after = None;
    while open.len() < wanted {
        let page = Query {
            after,
            limit: PAGE,
            ..query.clone()
        };
        let mut found = S::LibraryCatalogQuery::view_books(view, db, &page)?;
        let is_last = i64::try_from(found.rows.len()).unwrap_or(i64::MAX) < PAGE;
        after = found.keys.pop();
        open.extend(shown_to_ai::<S>(db, principal, found.rows)?);
        if is_last || after.is_none() {
            break;
        }
    }
    Ok(open)
}
