use std::io::SeekFrom;
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::body::Body;
use axum::http::request::Parts;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse as _, Response};
use futures_util::stream;
use sha2::{Digest as _, Sha256};
use tokio::io::{AsyncReadExt as _, AsyncSeekExt as _};
use wordperch_store::Error;
use wordperch_video_api::{Films as _, Trailers as _};

use super::play::{Play, Sending, WHOLE, opened};
use super::{installed, not_found};
use crate::Services;
use crate::api::Api;
use crate::api::account::Stop;
use crate::api::catalog::reader;
use crate::api::prepare::ranges::{Asked, range};
use crate::api::support::private;

const AT_ONCE: usize = 64 << 10;
const CHECKED_EVERY: Duration = Duration::from_secs(30);

async fn may_go_on<S: Services>(api: &Arc<Api<S>>, play: &Play) -> Result<(), Stop> {
    let reader = reader(api, play.token.clone(), play.display).await?;
    if reader.grant.id != play.watcher.reader {
        return Err(not_found());
    }
    let running = installed(api, Some(&reader.grant.id)).await?;
    if running.iter().all(|plugin| plugin.id != play.video.source) {
        return Err(Stop::Fail(Error::Failure("video_source_off")));
    }
    let (watcher, video, film) = (play.watcher.clone(), play.video.clone(), play.film.clone());
    let allowed = api
        .db(move |store| {
            store.read(|db| match film {
                Some(work) => Ok(S::Video::playable(db, watcher.viewer(), &work)?.is_some()),
                None => S::Video::may_go_on(db, watcher.viewer(), &video),
            })
        })
        .await?;
    allowed.then_some(()).ok_or_else(not_found)
}

struct Watching<S: Services> {
    api: Arc<Api<S>>,
    sending: Sending,
    file: tokio::fs::File,
    left: u64,
    checked: Instant,
}

impl<S: Services> Watching<S> {
    async fn next(&mut self) -> std::io::Result<Option<Vec<u8>>> {
        if self.left == 0 {
            return Ok(None);
        }
        if self.checked.elapsed() >= CHECKED_EVERY {
            self.checked = Instant::now();
            if may_go_on(&self.api, &self.sending.play).await.is_err() {
                self.sending.end();
                return Err(std::io::Error::other("the video may not go on"));
            }
        }
        let size = usize::try_from(self.left).unwrap_or(AT_ONCE).min(AT_ONCE);
        let mut bytes = vec![0; size];
        let count = self.file.read(&mut bytes).await?;
        if count == 0 {
            return Err(std::io::Error::other("the file ended early"));
        }
        bytes.truncate(count);
        self.left -= u64::try_from(count).unwrap_or(self.left);
        Ok(Some(bytes))
    }
}

fn body<S: Services>(watching: Watching<S>) -> Body {
    Body::from_stream(stream::unfold(Some(watching), |held| async move {
        let mut watching = held?;
        match watching.next().await {
            Ok(Some(bytes)) => Some((Ok(bytes), Some(watching))),
            Ok(None) => None,
            Err(error) => {
                tracing::info!(%error, "a video stopped before its end");
                Some((Err(error), None))
            }
        }
    }))
}

fn internal(error: impl std::fmt::Display) -> Stop {
    tracing::warn!(%error, "a video could not be sent");
    Stop::Fail(Error::Internal("the video could not be sent"))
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

pub(super) async fn admitted<S: Services>(api: &Arc<Api<S>>, parts: &Parts, part: &str) -> Result<Sending, Stop> {
    let ticket = crate::api::access::ticket(&parts.uri).ok_or_else(not_found)?;
    if part != WHOLE {
        return Err(not_found());
    }
    let sending = api.screen.playing.send(&ticket)?;
    if let Err(stop) = may_go_on(api, &sending.play).await {
        sending.end();
        return Err(stop);
    }
    Ok(sending)
}

pub(super) async fn part<S: Services>(api: &Arc<Api<S>>, parts: &Parts, part: &str) -> Result<Response, Stop> {
    let sending = admitted(api, parts, part).await?;
    let play = Arc::clone(&sending.play);
    let file = opened(api, &play.watcher, &play.video.source, &play.video.file.place).await?;
    let size = file.size;
    let stamp = Sha256::digest(play.video.file.place.stamp.as_bytes());
    let tag = format!("\"{}\"", wordperch_crypto::tokens::to_hex(&stamp));
    let (status, span) = span(parts, &tag, size);
    let left = span.map_or(0, |(from, to)| to - from + 1);
    let body = if let Some((from, _)) = span {
        let mut file = tokio::fs::File::from_std(file.file);
        file.seek(SeekFrom::Start(from)).await.map_err(internal)?;
        body(Watching {
            api: Arc::clone(api),
            sending,
            file,
            left,
            checked: Instant::now(),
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
        let kind = HeaderValue::from_static(play.format.content_type());
        headers.insert(header::CONTENT_TYPE, kind);
    }
    Ok(reply)
}
