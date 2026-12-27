use std::sync::Arc;

use axum::http::request::Parts;
use axum::response::Response;
use wordperch_contract::types::{
    VideoBook, VideoCards, VideoFile, VideoHistory, VideoOffTvChange, VideoSeason, VideoShelf, VideoWatched,
    VideoWatchedChange, VideoWork,
};
use wordperch_library_api::catalog::query::QueryCalls as _;
use wordperch_store::now;
use wordperch_video_api::{About, Films as _, Format, Kind, Order, Page, Playable, Shelf, Watching as _};

use super::links::relation;
use super::play::named;
use super::{Watcher, ages, invalid, not_found, wire};
use crate::Services;
use crate::api::Api;
use crate::api::account::{Call, Stop, no_content, ok, sent_from_here};
use crate::api::browse::view;
use crate::api::reading::signed_in;
use crate::api::support::query;

const A_PAGE: u32 = 50;
const MOST_SEEN: usize = 50;
const MOST_A_PAGE: u32 = 100;
const MOST_CONTINUED: usize = 20;
const LONGEST_AFTER: usize = 1_000;
const LONGEST_WORDS: usize = 100;

struct Asked {
    kind: Option<Kind>,
    order: Order,
    words: Option<String>,
    after: Option<String>,
    most: u32,
}

fn page(parts: &Parts) -> Option<Asked> {
    let asked = |name| query(&parts.uri, name).filter(|value| !value.is_empty());
    let kind = match asked("kind").as_deref() {
        None => None,
        Some("film") => Some(Kind::Film),
        Some("series") => Some(Kind::Series),
        Some(_) => return None,
    };
    let order = match asked("order").as_deref() {
        None | Some("title") => Order::Title,
        Some("added") => Order::Added,
        Some(_) => return None,
    };
    let after = asked("after");
    if after.as_ref().is_some_and(|after| after.len() > LONGEST_AFTER) {
        return None;
    }
    let words = asked("query");
    if words
        .as_ref()
        .is_some_and(|words| words.chars().count() > LONGEST_WORDS)
    {
        return None;
    }
    let most = asked("limit").map_or(Some(A_PAGE), |limit| limit.parse().ok())?;
    (1..=MOST_A_PAGE).contains(&most).then_some(Asked {
        kind,
        order,
        words,
        after,
        most,
    })
}

pub(super) async fn shelf<S: Services>(api: &Arc<Api<S>>, parts: &Parts, display: bool) -> Result<Response, Stop> {
    let reader = signed_in(api, parts, display, true).await?;
    let asked = page(parts).ok_or_else(invalid)?;
    let watcher = Watcher::of(api, &reader, display).await?;
    let (films, series, shelf) = if watcher.sources.is_empty() {
        (false, false, Shelf::default())
    } else {
        api.db(move |store| {
            store.read(|db| {
                let viewer = watcher.viewer();
                let page = Page {
                    kind: asked.kind,
                    order: asked.order,
                    words: asked.words.as_deref(),
                    after: asked.after.as_deref(),
                    most: asked.most,
                };
                Ok((
                    S::Video::there_are(db, viewer, Kind::Film)?,
                    S::Video::there_are(db, viewer, Kind::Series)?,
                    S::Video::shelf(db, viewer, &page)?,
                ))
            })
        })
        .await?
    };
    Ok(ok(&VideoShelf {
        films,
        series,
        works: wire::cards(shelf.cards),
        after: shelf.after,
    }))
}

pub(super) async fn going<S: Services>(api: &Arc<Api<S>>, parts: &Parts, display: bool) -> Result<Response, Stop> {
    let reader = signed_in(api, parts, display, true).await?;
    let watcher = Watcher::of(api, &reader, display).await?;
    let (found, last_watched_at) = api
        .db(move |store| {
            store.read(|db| {
                let found = S::Video::going(db, watcher.viewer(), MOST_CONTINUED)?;
                let last = match found.first() {
                    Some(first) => S::Video::last_watched(db, watcher.viewer(), first)?,
                    None => None,
                };
                Ok((found, last))
            })
        })
        .await?;
    let works = wire::cards(found);
    Ok(ok(&VideoCards { works, last_watched_at }))
}

fn file(found: &Playable) -> Option<VideoFile> {
    let contents = &found.contents;
    Some(VideoFile {
        media_type: Format::of(&found.file.place.path)?.content_type().to_owned(),
        picture: contents.picture.clone(),
        width: i64::from(contents.width),
        height: i64::from(contents.height),
        sounds: contents.sounds.clone(),
    })
}

fn elsewhere(work: &mut VideoWork, here: &str) {
    let episodes = work.seasons.iter_mut().flat_map(|season| &mut season.episodes);
    for place in episodes.chain([&mut work.card]).filter_map(|card| card.place.as_mut()) {
        place.device.take_if(|device| device == here);
    }
}

fn whole(about: About, books: Vec<VideoBook>) -> VideoWork {
    let seasons = about.seasons.into_iter().map(|season| VideoSeason {
        work: season.work,
        number: season.number.map(i64::from),
        title: season.title,
        episodes: wire::cards(season.episodes),
    });
    VideoWork {
        card: wire::card(about.card),
        summary: about.summary,
        genres: about.genres,
        trailer: about.trailer,
        file: about.playable.as_ref().and_then(file),
        marks: about
            .playable
            .map_or_else(Vec::new, |one| wire::marks(one.contents.marks)),
        books,
        seasons: seasons.collect(),
        next: about.next,
        off_tv: about.off_tv,
    }
}

pub(super) async fn work<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    display: bool,
    work: String,
) -> Result<Response, Stop> {
    let reader = signed_in(api, parts, display, true).await?;
    let mut watcher = Watcher::unlimited(api, &reader).await?;
    if watcher.sources.is_empty() {
        return Err(not_found());
    }
    let (upstream, view, _) = view(api, &reader).await?;
    watcher.ages = ages(upstream.age, display);
    watcher.shared = display;
    let (device, session) = (reader.device, reader.grant.digest);
    let found = api
        .db(move |store| {
            store.read(|db| {
                let Some(about) = S::Video::about(db, watcher.viewer(), &work)? else {
                    return Ok(None);
                };
                let ids: Vec<String> = about.books.iter().map(|(book, _)| book.clone()).collect();
                let seen = S::LibraryCatalogQuery::view_visible_books(&view, db, &ids)?;
                let asked: Vec<&str> = seen.iter().map(String::as_str).collect();
                let mut briefs = S::LibraryCatalogQuery::view_briefs(&view, db, &asked)?;
                let books = about.books.iter().filter_map(|(book, related)| {
                    let brief = briefs.remove(book)?;
                    Some(VideoBook {
                        book: book.clone(),
                        title: brief.title,
                        author: brief.author,
                        relation: relation(*related),
                    })
                });
                let books = books.collect();
                Ok(Some((about, books, named::<S>(db, device.as_deref(), &session)?)))
            })
        })
        .await?;
    let (about, books, here) = found.ok_or_else(not_found)?;
    let mut work = whole(about, books);
    if let Some(here) = here {
        elsewhere(&mut work, &here);
    }
    Ok(ok(&work))
}

async fn may_see<S: Services>(api: &Arc<Api<S>>, watcher: Watcher, work: String) -> Result<(), Stop> {
    let card = api
        .db(move |store| store.read(|db| S::Video::card(db, watcher.viewer(), &work)))
        .await?;
    card.map(drop).ok_or_else(not_found)
}

pub(super) async fn watched<S: Services>(
    api: &Arc<Api<S>>,
    call: &mut Call,
    display: bool,
    work: String,
) -> Result<Response, Stop> {
    sent_from_here(api, &call.parts)?;
    let VideoWatchedChange { watched } = call.json(1024, "invalid_screen_request").await?;
    let reader = signed_in(api, &call.parts, display, true).await?;
    let watcher = Watcher::of(api, &reader, display).await?;
    may_see(api, watcher, work.clone()).await?;
    api.db(move |store| store.write(|tx| S::Video::mark(tx, &reader.grant.id, &work, watched, now())))
        .await?;
    Ok(no_content())
}

pub(super) async fn off_tv<S: Services>(api: &Arc<Api<S>>, call: &mut Call, work: String) -> Result<Response, Stop> {
    sent_from_here(api, &call.parts)?;
    let VideoOffTvChange { off_tv } = call.json(1024, "invalid_screen_request").await?;
    let reader = signed_in(api, &call.parts, false, true).await?;
    let watcher = Watcher::of(api, &reader, false).await?;
    may_see(api, watcher, work.clone()).await?;
    api.db(move |store| store.write(|tx| S::Video::keep_off_tv(tx, &reader.grant.id, &work, off_tv)))
        .await?;
    Ok(no_content())
}

pub(super) async fn history<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    let reader = signed_in(api, parts, false, true).await?;
    let before = query(&parts.uri, "before").filter(|value| !value.is_empty());
    let before = before
        .map(|value| value.parse::<i64>())
        .transpose()
        .map_err(|_| invalid())?;
    let watcher = Watcher::of(api, &reader, false).await?;
    let found = api
        .db(move |store| store.read(|db| S::Video::history(db, watcher.viewer(), before, MOST_SEEN)))
        .await?;
    let seen = found.into_iter().map(|one| VideoWatched {
        card: wire::card(one.card),
        started_at: one.started_at,
        ended_at: one.ended_at,
    });
    Ok(ok(&VideoHistory {
        watched: seen.collect(),
    }))
}

pub(super) async fn forget_history<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    sent_from_here(api, parts)?;
    let reader = signed_in(api, parts, false, true).await?;
    api.db(move |store| store.write(|tx| S::Video::forget_history(tx, &reader.grant.id)))
        .await?;
    Ok(no_content())
}
