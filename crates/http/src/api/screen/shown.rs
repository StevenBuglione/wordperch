use std::sync::Arc;

use axum::http::request::Parts;
use axum::response::Response;
use wordperch_contract::types::{BookFilm, BookScreen, BookTrailer, BookTrailers, ScreenKind};
use wordperch_library_api::catalog::query::QueryCalls as _;
use wordperch_video_api::{Films as _, Trailers as _};

use super::links::{relation, subjects};
use super::{Watcher, ages, wire};
use crate::Services;
use crate::api::Api;
use crate::api::account::{Stop, ok};
use crate::api::book::with_book;
use crate::api::browse::view;
use crate::api::reading::signed_in;

pub(super) async fn of_book<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    display: bool,
    book: &str,
) -> Result<Response, Stop> {
    let reader = signed_in(api, parts, display, true).await?;
    with_book(api, &reader, book).await?;
    let (upstream, view, _) = view(api, &reader).await?;
    let mut watcher = Watcher::unlimited(api, &reader).await?;
    watcher.ages = ages(upstream.age, display);
    watcher.shared = display;
    let book = book.to_owned();
    let films = api
        .db(move |store| {
            store.read(|db| {
                let subjects = subjects::<S>(db, &view, &reader.connection, &book)?;
                let films = S::Video::films(db, watcher.viewer(), &subjects.all())?;
                let shown = films.into_iter().map(|film| {
                    let card = S::Video::card(db, watcher.viewer(), &film.work)?;
                    Ok((film, card))
                });
                shown.collect::<wordperch_store::Result<Vec<_>>>()
            })
        })
        .await?;
    let films = films.into_iter().map(|(film, card)| BookFilm {
        work: film.work,
        kind: if film.series {
            ScreenKind::Series
        } else {
            ScreenKind::Film
        },
        title: film.title,
        year: film.year.map(i64::from),
        relation: relation(film.relation),
        trailer: film.trailer,
        watchable: card.is_some(),
        pictures: card.map_or_else(Vec::new, wire::pictures),
    });
    Ok(ok(&BookScreen { films: films.collect() }))
}

pub(super) async fn trailers<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    let reader = signed_in(api, parts, true, true).await?;
    let mut watcher = Watcher::unlimited(api, &reader).await?;
    let asked = watcher.clone();
    let any = !asked.sources.is_empty()
        && api
            .db(move |store| store.read(|db| Ok(!S::Video::books(db, asked.viewer())?.is_empty())))
            .await?;
    if !any {
        return Ok(ok(&BookTrailers { books: Vec::new() }));
    }
    let (upstream, view, _) = view(api, &reader).await?;
    watcher.ages = ages(upstream.age, true);
    watcher.shared = true;
    let books = api
        .db(move |store| {
            store.read(|db| {
                let mut books = S::Video::books(db, watcher.viewer())?;
                let ids: Vec<String> = books.iter().map(|one| one.book.clone()).collect();
                let seen = S::LibraryCatalogQuery::view_visible_books(&view, db, &ids)?;
                books.retain(|one| seen.contains(&one.book));
                Ok(books)
            })
        })
        .await?;
    let books = books.into_iter().map(|one| BookTrailer {
        book: one.book,
        work: one.work,
    });
    Ok(ok(&BookTrailers { books: books.collect() }))
}
