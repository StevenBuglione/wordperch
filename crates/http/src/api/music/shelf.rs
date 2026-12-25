use std::collections::HashMap;
use std::sync::Arc;

use axum::body::Body;
use axum::http::request::Parts;
use axum::http::{HeaderValue, header};
use axum::response::{IntoResponse as _, Response};
use wordperch_contract::types::{MusicDetails, MusicItem, MusicItemKind, MusicPage};
use wordperch_music_api::{
    Details, Extra, Failure, Item, Kind, LARGEST_SIZE, LONGEST_ID, LONGEST_SEARCH, MOST_ITEMS, SMALLEST_SIZE, Source,
    View,
};
use wordperch_store::Error;

use super::{asked, refused};
use crate::Services;
use crate::api::Api;
use crate::api::account::{Stop, ok};
use crate::api::reading::{param, private_no_content};
use crate::api::support::private;

const PAGE: u32 = 50;
const COVER: u32 = 320;

pub(super) fn invalid() -> Stop {
    Stop::Fail(Error::Failure("invalid_music_request"))
}

fn number(parts: &Parts, name: &str, usual: u32, range: std::ops::RangeInclusive<u32>) -> Result<u32, Stop> {
    let Some(text) = param(parts, name) else {
        return Ok(usual);
    };
    text.parse().ok().filter(|n| range.contains(n)).ok_or_else(invalid)
}

fn sized(text: Option<String>, most: usize) -> Result<String, Stop> {
    text.filter(|text| !text.trim().is_empty() && text.len() <= most)
        .ok_or_else(invalid)
}

fn view(parts: &Parts) -> Result<View, Stop> {
    Ok(match param(parts, "view").as_deref() {
        Some("albums") => View::Albums,
        Some("playlists") => View::Playlists,
        Some("tracks") => View::Tracks,
        Some("search") => View::Search(sized(param(parts, "q"), LONGEST_SEARCH)?),
        Some("inside") => View::Inside(sized(param(parts, "inside"), LONGEST_ID)?),
        _ => return Err(invalid()),
    })
}

fn details(details: Details) -> MusicDetails {
    MusicDetails {
        artist: details.artist,
        album: details.album,
        track: details.track,
        disc: details.disc,
        seconds: details.seconds,
        year: details.year,
        genre: details.genre,
    }
}

pub(super) fn shown(item: Item, known: Option<Details>) -> MusicItem {
    MusicItem {
        id: item.id,
        kind: match item.kind {
            Kind::Album => MusicItemKind::Album,
            Kind::Playlist => MusicItemKind::Playlist,
            Kind::Track => MusicItemKind::Track,
        },
        title: item.title,
        details: known.map(details),
    }
}

async fn described(source: &dyn Source, items: Vec<Item>) -> Vec<MusicItem> {
    let ids: Vec<String> = items.iter().map(|item| item.id.clone()).collect();
    let known = if source.capabilities().has(Extra::Metadata) && !ids.is_empty() {
        source.describe(&ids).await.unwrap_or_else(|failure| {
            tracing::info!(code = failure.code(), "music is listed by its titles alone");
            Vec::new()
        })
    } else {
        Vec::new()
    };
    let mut known: HashMap<String, Details> = known.into_iter().map(|one| (one.id.clone(), one)).collect();
    items
        .into_iter()
        .map(|item| {
            let details = known.remove(&item.id);
            shown(item, details)
        })
        .collect()
}

pub(super) async fn items<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    display: bool,
    source: &str,
) -> Result<Response, Stop> {
    let (_, found) = asked(api, parts, display, source).await?;
    let view = view(parts)?;
    let limit = number(parts, "limit", PAGE, 1..=MOST_ITEMS)?;
    let cursor = param(parts, "cursor").filter(|cursor| !cursor.is_empty());
    if cursor.as_ref().is_some_and(|cursor| cursor.len() > LONGEST_ID) {
        return Err(invalid());
    }
    if !found.can().offers(&view) {
        return Err(refused(&Failure::NotSupported));
    }
    let page = found.source.browse(&view, cursor.as_deref(), limit).await;
    let page = page.map_err(|failure| refused(&failure))?;
    Ok(ok(&MusicPage {
        items: described(found.source.as_ref(), page.items).await,
        next: page.next,
    }))
}

pub(super) async fn item<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    display: bool,
    source: &str,
    item: &str,
) -> Result<Response, Stop> {
    let (_, found) = asked(api, parts, display, source).await?;
    let item = found.source.find(item).await.map_err(|failure| refused(&failure))?;
    let mut items = described(found.source.as_ref(), vec![item]).await;
    let item = items.pop().ok_or_else(|| refused(&Failure::NotFound))?;
    Ok(ok(&item))
}

pub(super) async fn artwork<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    display: bool,
    source: &str,
    item: &str,
) -> Result<Response, Stop> {
    let (_, found) = asked(api, parts, display, source).await?;
    let size = number(parts, "size", COVER, SMALLEST_SIZE..=LARGEST_SIZE)?;
    if !found.can().has(Extra::Artwork) {
        return Err(refused(&Failure::NotSupported));
    }
    let picture = found.source.artwork(item, size).await;
    let Some(picture) = picture.map_err(|failure| refused(&failure))? else {
        return Ok(private_no_content());
    };
    let mut reply = Body::from(picture.bytes).into_response();
    private(reply.headers_mut());
    let kind = HeaderValue::from_static(picture.kind.content_type());
    reply.headers_mut().insert(header::CONTENT_TYPE, kind);
    Ok(reply)
}
