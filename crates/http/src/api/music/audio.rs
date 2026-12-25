use std::sync::Arc;

use axum::body::Body;
use axum::http::request::Parts;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse as _, Response};
use futures_util::stream;
use tokio::sync::{OwnedSemaphorePermit, watch};
use wordperch_music_api::{Audio, Failure, Info};
use wordperch_store::Error;

use super::{Found, asked, may_use, refused};
use crate::Services;
use crate::api::Api;
use crate::api::account::Stop;
use crate::api::prepare::ranges::{Asked, range};
use crate::api::support::private;

fn text(headers: &HeaderMap, name: header::HeaderName) -> Option<&str> {
    headers.get(name).and_then(|value| value.to_str().ok())
}

fn likely_start(asked: Option<&str>) -> u64 {
    asked
        .and_then(|asked| asked.trim().strip_prefix("bytes="))
        .filter(|specs| !specs.contains(','))
        .and_then(|spec| spec.split_once('-'))
        .and_then(|(from, _)| from.trim().parse().ok())
        .unwrap_or(0)
}

fn tag(info: &Info) -> Option<String> {
    info.version.as_ref().map(|version| format!("\"{version}\""))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    Whole,
    Span(u64, u64),
    Outside,
}

fn part(headers: &HeaderMap, info: &Info) -> Part {
    let same = text(headers, header::IF_RANGE).is_none_or(|known| tag(info).as_deref() == Some(known));
    let asked = text(headers, header::RANGE).filter(|_| same);
    match asked.and_then(|asked| range(asked, info.length)) {
        None => Part::Whole,
        Some(Asked::Span(from, to)) => Part::Span(from, to),
        Some(Asked::Outside) => Part::Outside,
    }
}

struct Listening<S: Services> {
    api: Arc<Api<S>>,
    reader: String,
    source: String,
    audio: Box<dyn Audio>,
    left: u64,
    access: watch::Receiver<()>,
    _place: OwnedSemaphorePermit,
}

impl<S: Services> Listening<S> {
    async fn next(&mut self) -> Result<Option<Vec<u8>>, &'static str> {
        if self.left == 0 {
            return Ok(None);
        }
        if self.access.has_changed().unwrap_or(false) {
            self.access.mark_unchanged();
            if !may_use(&self.api, &self.reader, &self.source).await.unwrap_or(false) {
                return Err("music_source_not_found");
            }
        }
        let next = self.audio.next().await.map_err(|failure| failure.code())?;
        let mut bytes = next.ok_or("music_ended_early")?;
        let left = usize::try_from(self.left).unwrap_or(usize::MAX);
        bytes.truncate(left);
        self.left -= u64::try_from(bytes.len()).unwrap_or(self.left);
        Ok(Some(bytes))
    }
}

fn body<S: Services>(listening: Listening<S>) -> Body {
    Body::from_stream(stream::unfold(Some(listening), |held| async move {
        let mut listening = held?;
        match listening.next().await {
            Ok(Some(bytes)) => Some((Ok(bytes), Some(listening))),
            Ok(None) => None,
            Err(code) => {
                tracing::info!(source = listening.source, code, "a track stopped before its end");
                Some((Err(std::io::Error::other(code)), None))
            }
        }
    }))
}

fn sendable(text: &str) -> Result<HeaderValue, Stop> {
    HeaderValue::from_str(text).map_err(|_| Stop::Fail(Error::Internal("the track could not be described")))
}

async fn opened(found: &Found, track: &str, headers: &HeaderMap) -> Result<(Box<dyn Audio>, Part), Failure> {
    let start = likely_start(text(headers, header::RANGE));
    let audio = found.source.open(track, start).await?;
    let part = part(headers, audio.info());
    let from = match part {
        Part::Whole => 0,
        Part::Span(from, _) => from,
        Part::Outside => start,
    };
    if from == start {
        return Ok((audio, part));
    }
    let known = audio.info().clone();
    drop(audio);
    let audio = found.source.open(track, from).await?;
    if *audio.info() == known {
        Ok((audio, part))
    } else {
        Err(Failure::Busy(Some(1)))
    }
}

pub(super) async fn track<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    display: bool,
    source: &str,
    track: &str,
) -> Result<Response, Stop> {
    let access = api.music.access.subscribe();
    let (reader, found) = asked(api, parts, display, source).await?;
    if !found.can().streams() {
        return Err(refused(&Failure::NotSupported));
    }
    let place = Arc::clone(&api.music.listeners)
        .try_acquire_owned()
        .map_err(|_| refused(&Failure::Busy(Some(5))))?;
    let (audio, part) = opened(&found, track, &parts.headers)
        .await
        .map_err(|failure| refused(&failure))?;
    let info = audio.info().clone();
    let (status, left, range) = match part {
        Part::Whole => (StatusCode::OK, info.length, None),
        Part::Span(from, to) => {
            let range = format!("bytes {from}-{to}/{}", info.length);
            (StatusCode::PARTIAL_CONTENT, to - from + 1, Some(range))
        }
        Part::Outside => {
            let range = format!("bytes */{}", info.length);
            (StatusCode::RANGE_NOT_SATISFIABLE, 0, Some(range))
        }
    };
    let body = if left == 0 {
        Body::empty()
    } else {
        body(Listening {
            api: Arc::clone(api),
            reader,
            source: found.id,
            audio,
            left,
            access,
            _place: place,
        })
    };
    let mut reply = (status, body).into_response();
    let headers = reply.headers_mut();
    private(headers);
    headers.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    headers.insert(header::CONTENT_LENGTH, HeaderValue::from(left));
    if let Some(range) = range {
        headers.insert(header::CONTENT_RANGE, sendable(&range)?);
    }
    if let Some(tag) = tag(&info) {
        headers.insert(header::ETAG, sendable(&tag)?);
    }
    if status != StatusCode::RANGE_NOT_SATISFIABLE {
        let kind = HeaderValue::from_static(info.format.content_type());
        headers.insert(header::CONTENT_TYPE, kind);
    }
    Ok(reply)
}
