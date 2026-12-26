use std::io::SeekFrom;
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::body::Body;
use axum::http::request::Parts;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse as _, Response};
use futures_util::stream;
use tokio::io::{AsyncReadExt as _, AsyncSeekExt as _};
use tokio::sync::OwnedSemaphorePermit;
use wordperch_audiobooks_api::Audiobooks as _;
use wordperch_store::Error;

use super::{asking, changed, media_type, no_audiobook, opened, scanning};
use crate::Services;
use crate::api::Api;
use crate::api::account::Stop;
use crate::api::catalog::Reader;
use crate::api::prepare::ranges::{Asked, range};
use crate::api::reading::signed_in;
use crate::api::support::{error, private};

const AT_ONCE: usize = 64 << 10;
const CHECKED_EVERY: Duration = Duration::from_secs(30);

struct Listening<S: Services> {
    api: Arc<Api<S>>,
    reader: Reader,
    id: String,
    part: u32,
    file: tokio::fs::File,
    left: u64,
    checked: Instant,
    _place: OwnedSemaphorePermit,
}

impl<S: Services> Listening<S> {
    async fn may_go_on(&mut self) -> bool {
        if self.checked.elapsed() < CHECKED_EVERY {
            return true;
        }
        self.checked = Instant::now();
        let (id, part) = (self.id.clone(), self.part);
        let found = asking(&self.api, &self.reader, move |db, asked| {
            S::Audiobooks::part(db, asked, &id, part)
        });
        matches!(found.await, Ok(Some(_)))
    }

    async fn next(&mut self) -> std::io::Result<Option<Vec<u8>>> {
        if self.left == 0 {
            return Ok(None);
        }
        if !self.may_go_on().await {
            return Err(std::io::Error::other("audiobook_not_found"));
        }
        let size = usize::try_from(self.left).unwrap_or(AT_ONCE).min(AT_ONCE);
        let mut bytes = vec![0; size];
        let count = self.file.read(&mut bytes).await?;
        if count == 0 {
            return Err(std::io::Error::other("audiobook_ended_early"));
        }
        bytes.truncate(count);
        self.left -= u64::try_from(count).unwrap_or(self.left);
        Ok(Some(bytes))
    }
}

fn body<S: Services>(listening: Listening<S>) -> Body {
    Body::from_stream(stream::unfold(Some(listening), |held| async move {
        let mut listening = held?;
        match listening.next().await {
            Ok(Some(bytes)) => Some((Ok(bytes), Some(listening))),
            Ok(None) => None,
            Err(error) => {
                tracing::info!(%error, "an audiobook stopped before its end");
                Some((Err(error), None))
            }
        }
    }))
}

fn internal(error: impl std::fmt::Display) -> Stop {
    tracing::warn!(%error, "a part of an audiobook could not be sent");
    Stop::Fail(Error::Internal("the audiobook could not be sent"))
}

fn span(parts: &Parts, tag: &str, size: u64) -> (StatusCode, Option<(u64, u64)>) {
    let sent = |name| parts.headers.get(name).and_then(|value| value.to_str().ok());
    let same = sent(header::IF_RANGE).is_none_or(|known| known == tag);
    let asked = sent(header::RANGE).filter(|_| same);
    match asked.and_then(|asked| range(asked, size)) {
        None => (StatusCode::OK, size.checked_sub(1).map(|last| (0, last))),
        Some(Asked::Span(from, to)) => (StatusCode::PARTIAL_CONTENT, Some((from, to))),
        Some(Asked::Outside) => (StatusCode::RANGE_NOT_SATISFIABLE, None),
    }
}

pub(super) async fn part<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    display: bool,
    id: String,
    part: Option<u32>,
) -> Result<Response, Stop> {
    let reader = signed_in(api, parts, display, true).await?;
    let part = part.ok_or_else(no_audiobook)?;
    let place = Arc::clone(&api.audiobooks.listeners).try_acquire_owned().map_err(|_| {
        let mut reply = error(StatusCode::TOO_MANY_REQUESTS, "audiobooks_busy");
        reply
            .headers_mut()
            .insert(header::RETRY_AFTER, HeaderValue::from_static("5"));
        Stop::Reply(reply)
    })?;
    let wanted = id.clone();
    let found = asking(api, &reader, move |db, asked| {
        S::Audiobooks::part(db, asked, &wanted, part)
    })
    .await?;
    let stored = found.ok_or_else(no_audiobook)?;
    let library = stored.file.connection.clone();
    let found = opened(api, stored.file).await?;
    let Some((file, stamp)) = found.filter(|(_, stamp)| *stamp == stored.stamp) else {
        scanning::look_now(api, library);
        return Err(changed());
    };
    let size = file.metadata().map_err(internal)?.len();
    let tag = format!("\"{stamp}\"");
    let (status, span) = span(parts, &tag, size);
    let left = span.map_or(0, |(from, to)| to - from + 1);
    let body = if let Some((from, _)) = span {
        let mut file = tokio::fs::File::from_std(file);
        file.seek(SeekFrom::Start(from)).await.map_err(internal)?;
        body(Listening {
            api: Arc::clone(api),
            reader,
            id,
            part,
            file,
            left,
            checked: Instant::now(),
            _place: place,
        })
    } else {
        Body::empty()
    };
    let mut reply = (status, body).into_response();
    let headers = reply.headers_mut();
    private(headers);
    headers.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    headers.insert(header::CONTENT_LENGTH, HeaderValue::from(left));
    headers.insert(header::ETAG, HeaderValue::from_str(&tag).map_err(internal)?);
    let kept = match (status, span) {
        (StatusCode::PARTIAL_CONTENT, Some((from, to))) => Some(format!("bytes {from}-{to}/{size}")),
        (StatusCode::RANGE_NOT_SATISFIABLE, _) => Some(format!("bytes */{size}")),
        _ => None,
    };
    if let Some(kept) = kept {
        headers.insert(header::CONTENT_RANGE, HeaderValue::from_str(&kept).map_err(internal)?);
    }
    if status != StatusCode::RANGE_NOT_SATISFIABLE {
        let kind = HeaderValue::from_static(media_type(&stored.format));
        headers.insert(header::CONTENT_TYPE, kind);
    }
    Ok(reply)
}
