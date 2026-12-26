use wordperch_library_api::catalog::query::QueryCalls as _;
use wordperch_library_api::catalog::states::States as _;
use wordperch_library_api::events::Events as _;
use wordperch_library_api::shelves::Shelves as _;

use std::sync::Arc;

use rusqlite::Connection;
use wordperch_library_api::catalog::query::{Query, View};
use wordperch_library_api::shelves;
use wordperch_store::Error;

use super::super::Api;
use super::super::account::Stop;
use super::super::catalog::Reader;
use super::shelf::{Lists, Owner, shelf_query, split};
use super::{ShelfBook, add_own_facts, shelf_book, view};
use crate::Services;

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
    let states = S::LibraryCatalogStates::reading_states(db, owner.principal, asked.view.limit())?;
    let (reading, finished) = split(&states);
    let lists = Lists {
        reading: &reading,
        finished: &finished,
        recorded: &[],
    };
    let by_shelf = Query {
        sort: "shelf".into(),
        ..Query::default()
    };
    let mut query = shelf_query::<S>(db, owner, id, by_shelf, lists, None)?;
    query
        .except
        .get_or_insert_default()
        .extend(S::LibraryEvents::private_books(db, owner.principal)?);
    let page = Query {
        offset: i64::try_from(skip).unwrap_or(i64::MAX),
        limit: i64::try_from(take + 1).unwrap_or(i64::MAX),
        ..query
    };
    let found = S::LibraryCatalogQuery::view_books(asked.view, db, &page)?.rows;
    let mut books: Vec<ShelfBook> = found
        .iter()
        .take(take)
        .map(|book| shelf_book(book, asked.libraries, states.get(&book.id)))
        .collect();
    add_own_facts::<S>(db, asked.view, owner.principal, &mut books)?;
    Ok(Listing {
        shelf,
        more: found.len() > take,
        books,
    })
}
