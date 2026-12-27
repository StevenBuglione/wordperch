use std::sync::Arc;

use rusqlite::Connection;
use serde::Serialize;
use wordperch_accounts_api::permissions::Permissions as _;
use wordperch_library_api::catalog::query::View;
use wordperch_library_api::copies::{Copies as _, Gone, Held};
use wordperch_library_api::members::Members as _;

use super::super::Api;
use super::super::account::Stop;
use super::super::catalog::{Reader, combined};
use super::page::{BookDetail, gone_page};
use crate::Services;

#[derive(Debug, Serialize)]
pub(super) struct BookCopy {
    id: String,
    library: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    format: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    bytes: Option<i64>,
}

pub(in crate::api) fn may_know_of_gone<S: Services>(
    db: &Connection,
    reader: &Reader,
    view: &View,
) -> wordperch_store::Result<bool> {
    let limited = reader.key_libraries.is_some()
        || view.limit().is_some()
        || view.sources.iter().any(|source| source.age.is_some());
    Ok(!limited
        && S::AccountsPermissions::read_stored(db, &reader.grant.id)?
            .libraries
            .is_none())
}

fn told(copies: Vec<Held>, libraries: &[(String, String)], silent: &[(String, String)]) -> Vec<BookCopy> {
    let named = |known: &[(String, String)], id: &str| {
        known
            .iter()
            .find(|(library, _)| library == id)
            .map(|(_, name)| name.clone())
    };
    let choices: Vec<BookCopy> = copies
        .into_iter()
        .filter_map(|copy| {
            Some(BookCopy {
                library: named(libraries, &copy.section).or_else(|| named(silent, &copy.connection))?,
                id: copy.id,
                format: copy.format,
                bytes: copy.bytes,
            })
        })
        .collect();
    if choices.len() > 1 { choices } else { Vec::new() }
}

pub(super) async fn copies<S: Services>(api: &Arc<Api<S>>, reader: &Reader, book: &str) -> Result<Vec<BookCopy>, Stop> {
    let (principal, id) = (reader.grant.id.clone(), book.to_owned());
    let several = api
        .db(move |store| store.read(|db| Ok(S::LibraryCopies::candidates(db, &id, &principal, None)?.len() > 1)))
        .await?;
    if !several {
        return Ok(Vec::new());
    }
    let upstream = combined(api, reader).await?;
    let missed: Vec<String> = upstream
        .missed
        .iter()
        .map(|(connection, _)| connection.clone())
        .collect();
    let (view, reader, book) = (upstream.view(), reader.clone(), book.to_owned());
    let (held, silent) = api
        .db(move |store| {
            store.read(|db| {
                let silent: Vec<(String, String)> = if missed.is_empty() || !may_know_of_gone::<S>(db, &reader, &view)?
                {
                    Vec::new()
                } else {
                    S::LibraryMembers::names(db)?
                        .into_iter()
                        .filter(|(id, _)| missed.contains(id))
                        .collect()
                };
                let ids: Vec<String> = silent.iter().map(|(id, _)| id.clone()).collect();
                Ok((
                    S::LibraryCopies::held(db, &view, &reader.grant.id, &book, &ids)?,
                    silent,
                ))
            })
        })
        .await?;
    Ok(told(held, &upstream.libraries, &silent))
}

pub(super) async fn unavailable<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    book: &str,
    display: bool,
) -> Result<Option<BookDetail>, Stop> {
    let view = combined(api, reader).await?.view();
    let (reader, book) = (reader.clone(), book.to_owned());
    Ok(api
        .db(move |store| {
            store.read(|db| {
                if !may_know_of_gone::<S>(db, &reader, &view)? {
                    return Ok(None);
                }
                gone_of::<S>(db, &reader, &book)?
                    .map(|gone| gone_page::<S>(db, &reader.grant.id, gone, display))
                    .transpose()
            })
        })
        .await?)
}

fn gone_of<S: Services>(db: &Connection, reader: &Reader, book: &str) -> rusqlite::Result<Option<Gone>> {
    let gone = S::LibraryCopies::gone(db, &reader.grant.id)?;
    Ok(gone.into_iter().find(|gone| gone.book == book))
}
