//! A kept original sent as Ktor sends a `LocalPathContent` under its `PartialContent` plugin with one range at most:
//! the whole file with `Accept-Ranges: bytes`, or the one range asked for (several are merged into the one that
//! covers them) as a 206 with its `Content-Range`, or a 416 when none of it is in the file. An `If-Range` that
//! doesn't name the file's tag sends the whole file.

use std::io::SeekFrom;
use std::path::Path;

use axum::body::Body;
use axum::http::request::Parts;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse as _, Response};
use tokio::io::{AsyncReadExt as _, AsyncSeekExt as _};
use wordperch_accounts::Error;

use crate::api::account::Stop;
use crate::api::support::private;

/// The file to send.
pub(in crate::api) struct File<'a> {
    pub(in crate::api) path: &'a Path,
    pub(in crate::api) size: u64,
    /// The original's digest, its tag.
    pub(in crate::api) tag: &'a str,
    pub(in crate::api) media: &'static str,
    pub(in crate::api) name: &'a str,
}

/// What a `Range` header asks for.
#[derive(Debug, PartialEq, Eq)]
enum Asked {
    /// The one range covering every range asked for.
    Span(u64, u64),
    /// None of it is in the file.
    Outside,
}

/// The one range `Range` asks for within `size` bytes: `None` for no usable header.
fn range(header: &str, size: u64) -> Option<Asked> {
    let specs = header.trim().strip_prefix("bytes=")?;
    let mut merged: Option<(u64, u64)> = None;
    for spec in specs.split(',') {
        let (from, to) = spec.trim().split_once('-')?;
        let (from, to) = (from.trim(), to.trim());
        let (start, end) = if from.is_empty() {
            let last = to.parse::<u64>().ok()?;
            if last == 0 {
                continue;
            }
            (size.saturating_sub(last), size.saturating_sub(1))
        } else {
            let start = from.parse::<u64>().ok()?;
            // An open range starting past the end is outside the file, not malformed.
            let end = if to.is_empty() {
                u64::MAX
            } else {
                to.parse::<u64>().ok()?
            };
            if end < start {
                return None;
            }
            (start, end.min(size.saturating_sub(1)))
        };
        if start >= size || size == 0 {
            continue;
        }
        merged = Some(match merged {
            None => (start, end),
            Some((a, b)) => (a.min(start), b.max(end)),
        });
    }
    Some(merged.map_or(Asked::Outside, |(a, b)| Asked::Span(a, b)))
}

/// The reply: headers as Kotlin's route sets them, then the body.
pub(in crate::api) async fn reply(parts: &Parts, file: &File<'_>) -> Result<Response, Stop> {
    let tag = format!("\"{}\"", file.tag);
    let asked = parts
        .headers
        .get(header::RANGE)
        .and_then(|v| v.to_str().ok())
        .and_then(|r| range(r, file.size));
    let if_range = parts.headers.get(header::IF_RANGE).and_then(|v| v.to_str().ok());
    let asked = if if_range.is_some_and(|v| v != tag) {
        None
    } else {
        asked
    };
    let (status, span) = match asked {
        None => (StatusCode::OK, Some((0, file.size.saturating_sub(1)))),
        Some(Asked::Span(a, b)) => (StatusCode::PARTIAL_CONTENT, Some((a, b))),
        Some(Asked::Outside) => (StatusCode::RANGE_NOT_SATISFIABLE, None),
    };
    let mut reply = match span {
        Some((start, end)) if file.size > 0 => {
            let mut opened = tokio::fs::File::open(file.path).await.map_err(internal)?;
            opened.seek(SeekFrom::Start(start)).await.map_err(internal)?;
            let stream = tokio_util::io::ReaderStream::new(opened.take(end - start + 1));
            let mut reply = (status, Body::from_stream(stream)).into_response();
            reply
                .headers_mut()
                .insert(header::CONTENT_LENGTH, HeaderValue::from(end - start + 1));
            if status == StatusCode::PARTIAL_CONTENT {
                let range = format!("bytes {start}-{end}/{}", file.size);
                reply
                    .headers_mut()
                    .insert(header::CONTENT_RANGE, HeaderValue::from_str(&range).map_err(internal)?);
            }
            reply
        }
        _ => {
            let mut reply = status.into_response();
            if status == StatusCode::RANGE_NOT_SATISFIABLE {
                let range = format!("bytes */{}", file.size);
                reply
                    .headers_mut()
                    .insert(header::CONTENT_RANGE, HeaderValue::from_str(&range).map_err(internal)?);
            }
            reply
        }
    };
    let headers = reply.headers_mut();
    private(headers);
    let disposition = crate::api::export::disposition(file.name).map_err(|()| internal("unsendable name"))?;
    headers.insert(header::CONTENT_DISPOSITION, disposition);
    headers.insert(header::ETAG, HeaderValue::from_str(&tag).map_err(internal)?);
    headers.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    if status != StatusCode::RANGE_NOT_SATISFIABLE {
        headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(file.media));
    }
    Ok(reply)
}

fn internal(error: impl std::fmt::Display) -> Stop {
    tracing::warn!(%error, "An original could not be sent");
    Stop::Fail(Error::Internal("the original could not be sent"))
}

#[cfg(test)]
mod tests {
    use super::{Asked, range};

    #[test]
    fn ranges_are_read_as_ktor_reads_them() {
        assert_eq!(range("bytes=0-9", 100), Some(Asked::Span(0, 9)));
        assert_eq!(range("bytes=90-", 100), Some(Asked::Span(90, 99)));
        assert_eq!(range("bytes=-10", 100), Some(Asked::Span(90, 99)));
        assert_eq!(range("bytes=95-200", 100), Some(Asked::Span(95, 99)));
        assert_eq!(range("bytes=0-1,5-9", 100), Some(Asked::Span(0, 9)));
        assert_eq!(range("bytes=200-300", 100), Some(Asked::Outside));
        assert_eq!(range("bytes=99999999-", 100), Some(Asked::Outside));
        assert_eq!(range("items=0-1", 100), None);
        assert_eq!(range("bytes=5-1", 100), None);
    }
}
