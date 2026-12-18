//! A reader's export (Kotlin `POST /api/v2/me/export-link` and `GET /api/v2/me/export`): the one-use link and the
//! file. Both live here because the link's ticket is kept in memory (S11): they move together or not at all.
//!
//! A ticket this server doesn't hold (used, from before a restart, or made up) is refused as Kotlin refuses it:
//! `sign_in_required`.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use axum::body::Body;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse as _, Response};
use rusqlite::OptionalExtension as _;
use serde_json::json;
use wordperch_accounts::Error;
use wordperch_domain::kotlin;
use wordperch_reading::export::{self, Options};

use super::Api;
use super::account::{Call, Private, Stop, act, library, ok, token, trusted, untrusted};
use super::support::{private, query};

/// How long a link works (`now + 300`).
const LIFETIME: i64 = 300;

/// The links handed out and not yet used: ticket to (reader, expiry, choices) (Kotlin's `exportTickets`).
#[derive(Default)]
pub(super) struct Tickets(Mutex<HashMap<String, (String, i64, Options)>>);

impl std::fmt::Debug for Tickets {
    /// The count alone: a ticket is a bearer credential until it is used.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let count = self.0.lock().unwrap_or_else(PoisonError::into_inner).len();
        f.debug_struct("Tickets").field("open", &count).finish()
    }
}

impl Tickets {
    fn take(&self, ticket: &str) -> Option<(String, i64, Options)> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).remove(ticket)
    }

    fn add(&self, ticket: String, reader: String, now: i64, options: Options) {
        let mut tickets = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        tickets.retain(|_, (_, expires, _)| *expires >= now);
        tickets.insert(ticket, (reader, now + LIFETIME, options));
    }
}

/// `POST /api/v2/me/export-link`: a five-minute, one-use link to the export, for a browser with no session.
pub(super) async fn link(api: &Arc<Api>, call: &mut Call) -> (Private, Result<Response, Stop>) {
    (Private::After, make_link(api, call).await)
}

async fn make_link(api: &Arc<Api>, call: &mut Call) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    // The choices are optional: an empty body exports everything.
    let length = call
        .parts
        .headers
        .get(header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<i64>().ok())
        .unwrap_or(0);
    let options: Options = if length > 0 {
        call.json(2_000, "invalid_export").await?
    } else {
        Options::default()
    };
    let token = token(api, &call.parts, false).await?;
    options.checked()?;
    let reader = act(api, token, false, false, |_, grant, now| Ok((grant.id.clone(), now))).await?;
    let ticket = wordperch_crypto::tokens::secret_token().map_err(|e| Error::Random(e.to_string()))?;
    let (reader, now) = reader;
    api.exports.add(ticket.clone(), reader, now, options);
    Ok(ok(&json!({"path": format!("api/v2/me/export?ticket={ticket}")})))
}

/// `GET /api/v2/me/export`: the export, by a link's ticket or the reader's session.
pub(super) async fn download(api: &Arc<Api>, call: &mut Call) -> (Private, Result<Response, Stop>) {
    (Private::After, export_file(api, call).await)
}

async fn export_file(api: &Arc<Api>, call: &mut Call) -> Result<Response, Stop> {
    let ticket = query(&call.parts.uri, "ticket").filter(|t| kotlin::utf16_len(t) == 43);
    let file = if let Some(ticket) = ticket {
        by_ticket(api, &ticket).await?
    } else {
        let token = token(api, &call.parts, false).await?;
        act(api, token, false, false, |db, grant, now| {
            export::export(db, &grant.id, &grant.name, now, &Options::default())
        })
        .await?
    };
    let mut reply = Response::new(Body::from(file.bytes));
    *reply.status_mut() = StatusCode::OK;
    let headers = reply.headers_mut();
    private(headers);
    let disposition = disposition(&file.name).map_err(|()| Error::Internal("the export's name can't be sent"))?;
    headers.insert(header::CONTENT_DISPOSITION, disposition);
    let kind = if file.zip {
        "application/zip"
    } else {
        "application/json"
    };
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(kind));
    Ok(reply.into_response())
}

/// Kotlin's `exportByTicket`: the ticket is used up whatever follows, then must not have expired, and its reader
/// must still be active. No session is needed.
async fn by_ticket(api: &Arc<Api>, ticket: &str) -> Result<export::File, Stop> {
    library(api).await?;
    let (reader, expires, options) = api
        .exports
        .take(ticket)
        .ok_or(Stop::Fail(Error::Failure("sign_in_required")))?;
    Ok(api
        .db(move |store| {
            let now = wordperch_accounts::now();
            if expires < now {
                return Err(Error::Failure("sign_in_required"));
            }
            store.read(|db| {
                let name: Option<String> = db
                    .query_row(
                        "SELECT name FROM library_reader WHERE id=? AND active=1",
                        [&reader],
                        |r| r.get(0),
                    )
                    .optional()?;
                let name = name.ok_or(Error::Failure("sign_in_required"))?;
                export::export(db, &reader, &name, now, &options)
            })
        })
        .await?)
}

/// Ktor's `ContentDisposition.Attachment.withParameter(FileName, name).toString()`, as Netty writes it: the name
/// quoted when it holds a separator or is empty, each UTF-16 unit as one byte (Latin-1, `?` above it).
pub(super) fn disposition(name: &str) -> Result<HeaderValue, ()> {
    const SEPARATORS: &[char] = &[
        '\t', '\n', '\r', ' ', '"', '(', ')', ',', '/', ':', ';', '<', '=', '>', '?', '@', '[', '\\', ']', '{', '}',
    ];
    let quoted = name.len() >= 2 && name.starts_with('"') && name.ends_with('"');
    let value = if !quoted && (name.is_empty() || name.contains(SEPARATORS)) {
        let mut out = String::from("\"");
        for c in name.chars() {
            match c {
                '\\' => out.push_str("\\\\"),
                '"' => out.push_str("\\\""),
                '\n' => out.push_str("\\n"),
                '\r' => out.push_str("\\r"),
                '\t' => out.push_str("\\t"),
                c => out.push(c),
            }
        }
        out.push('"');
        out
    } else {
        name.to_owned()
    };
    let text = format!("attachment; filename={value}");
    let bytes: Vec<u8> = text
        .encode_utf16()
        .map(|unit| u8::try_from(unit).unwrap_or(b'?'))
        .collect();
    HeaderValue::from_bytes(&bytes).map_err(|_| ())
}

#[cfg(test)]
mod tests {
    use super::disposition;

    #[test]
    fn names_are_written_as_ktor_and_netty_write_them() {
        let header = |name: &str| disposition(name).map(|v| v.as_bytes().to_vec());
        assert_eq!(
            header("wordperch-data.zip"),
            Ok(b"attachment; filename=wordperch-data.zip".to_vec())
        );
        assert_eq!(header("a(b).zip"), Ok(b"attachment; filename=\"a(b).zip\"".to_vec()));
        assert_eq!(header(""), Ok(b"attachment; filename=\"\"".to_vec()));
        assert_eq!(
            header("\u{e9}-\u{4e66}.zip"),
            Ok(b"attachment; filename=\xe9-?.zip".to_vec())
        );
        assert_eq!(header("\u{1f600}.json"), Ok(b"attachment; filename=??.json".to_vec()));
    }
}
