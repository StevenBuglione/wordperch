use std::collections::VecDeque;
use std::io::Read as _;
use std::sync::{Arc, Mutex, PoisonError};

use axum::body::{Body, Bytes};
use axum::http::request::Parts;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse as _, Response};
use wordperch_content::picture::{LARGEST_FILE, media_type};
use wordperch_video_api::{Films as _, PictureKind};

use super::play::opened;
use super::{Watcher, invalid, not_found, wire};
use crate::Services;
use crate::api::Api;
use crate::api::account::Stop;
use crate::api::plugins::blocking;
use crate::api::prepare::routes::fitted;
use crate::api::reading::signed_in;
use crate::api::support::{private, query};

const LARGEST: u32 = 1920;
const WIDTHS: [u32; 4] = [240, 480, 960, LARGEST];
const USUAL: u32 = 480;
const MOST_KEPT: usize = 48 << 20;

type Key = (String, String, String, String, u32);
type Shown = (Bytes, &'static str);

#[derive(Debug, Default)]
pub(super) struct Kept(Mutex<VecDeque<(Key, Shown)>>);

impl Kept {
    fn get(&self, key: &Key) -> Option<Shown> {
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let at = kept.iter().position(|(other, _)| other == key)?;
        let found = kept.remove(at)?;
        let shown = found.1.clone();
        kept.push_back(found);
        drop(kept);
        Some(shown)
    }

    fn add(&self, key: Key, shown: Shown) {
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        kept.retain(|(other, _)| *other != key);
        kept.push_back((key, shown));
        let mut size: usize = kept.iter().map(|(_, (bytes, _))| bytes.len()).sum();
        while size > MOST_KEPT
            && let Some((_, (bytes, _))) = kept.pop_front()
        {
            size -= bytes.len();
        }
    }
}

fn width(parts: &Parts) -> Option<u32> {
    let Some(asked) = query(&parts.uri, "width").filter(|value| !value.is_empty()) else {
        return Some(USUAL);
    };
    let asked: u32 = asked.parse().ok().filter(|asked| *asked > 0)?;
    let larger = WIDTHS.into_iter().find(|width| *width >= asked);
    Some(larger.unwrap_or(LARGEST))
}

async fn drawn<S: Services>(api: &Arc<Api<S>>, watcher: &Watcher, key: Key, at: &At) -> Result<Shown, Stop> {
    if let Some(shown) = api.screen.pictures.get(&key) {
        return Ok(shown);
    }
    let file = opened(api, watcher, &at.source, &at.place).await?.file;
    let most = u64::try_from(LARGEST_FILE).unwrap_or(u64::MAX);
    let bytes = blocking(move || {
        let mut bytes = Vec::new();
        Ok(file.take(most + 1).read_to_end(&mut bytes).map(|_| bytes))
    })
    .await?
    .ok()
    .filter(|bytes| bytes.len() <= LARGEST_FILE)
    .ok_or_else(not_found)?;
    let media = media_type(&bytes).ok_or_else(not_found)?;
    let bytes = fitted(api, bytes, media, key.4).await?;
    let media = media_type(&bytes).ok_or_else(not_found)?;
    let shown = (Bytes::from(bytes), media);
    api.screen.pictures.add(key, shown.clone());
    Ok(shown)
}

struct At {
    source: String,
    place: wordperch_video_api::FilePlace,
}

pub(super) async fn picture<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    display: bool,
    work: String,
    kind: Option<PictureKind>,
) -> Result<Response, Stop> {
    let reader = signed_in(api, parts, display, true).await?;
    let kind = kind.ok_or_else(not_found)?;
    let width = width(parts).ok_or_else(invalid)?;
    let watcher = Watcher::of(api, &reader, display).await?;
    let asked = watcher.clone();
    let (source, place) = api
        .db(move |store| store.read(|db| S::Video::picture(db, asked.viewer(), &work, kind)))
        .await?
        .ok_or_else(not_found)?;
    let current = query(&parts.uri, "v").is_some_and(|asked| asked == wire::version(&place.stamp));
    let key = (
        source.clone(),
        place.folder.clone(),
        place.path.clone(),
        place.stamp.clone(),
        width,
    );
    let (bytes, media) = drawn(api, &watcher, key, &At { source, place }).await?;
    let mut reply = (StatusCode::OK, Body::from(bytes)).into_response();
    let headers = reply.headers_mut();
    private(headers);
    if current {
        headers.insert(
            header::CACHE_CONTROL,
            HeaderValue::from_static("private, max-age=31536000, immutable"),
        );
    }
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(media));
    headers.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    Ok(reply)
}
