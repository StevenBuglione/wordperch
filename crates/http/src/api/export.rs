use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use wordperch_accounts_api::reader::Reader as _;
use wordperch_audiobooks_api::Audiobooks as _;
use wordperch_helpers_api::Helpers as _;
use wordperch_library_api::recordings::Recordings as _;
use wordperch_notebook_api::Notebook as _;
use wordperch_reading_api::export::Export as _;

use axum::body::Body;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse as _, Response};
use serde_json::json;
use wordperch_reading_api::export;
use wordperch_reading_api::export::Options;
use wordperch_store::Error;

use super::Api;
use super::account::{Call, Private, Stop, act, library, ok, token, trusted, untrusted};
use super::support::private;
use crate::{Ports, Services};

const LIFETIME: i64 = 300;

#[derive(Default)]
pub(super) struct Tickets(Mutex<HashMap<String, (String, i64, Options)>>);

impl std::fmt::Debug for Tickets {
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

pub(super) async fn link<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> (Private, Result<Response, Stop>) {
    (Private::After, make_link(api, call).await)
}

async fn make_link<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    let length = call
        .parts
        .headers
        .get(header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<i64>().ok())
        .unwrap_or(0);
    let mut options: Options = if length > 0 {
        call.json(2_000, "invalid_export").await?
    } else {
        Options::default()
    };
    options.language = super::support::language(&call.parts);
    let token = token(api, &call.parts, false).await?;
    S::ReadingExport::options_checked(&options)?;
    let reader = act(api, token, false, false, |_, grant, now| Ok((grant.id.clone(), now))).await?;
    let ticket = wordperch_crypto::tokens::secret_token().map_err(|e| Error::Random(e.to_string()))?;
    let (reader, now) = reader;
    api.exports.add(ticket.clone(), reader, now, options);
    Ok(ok(&json!({"path": format!("api/v2/me/export?ticket={ticket}")})))
}

pub(super) async fn download<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> (Private, Result<Response, Stop>) {
    (Private::After, export_file(api, call).await)
}

async fn export_file<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> Result<Response, Stop> {
    let ticket = super::access::ticket(&call.parts.uri);
    let file = if let Some(ticket) = ticket {
        by_ticket(api, &ticket).await?
    } else {
        let token = token(api, &call.parts, false).await?;
        act(api, token, false, false, |db, grant, now| {
            exported::<S>(db, &grant.id, &grant.name, now, &Options::default())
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

pub(super) fn exported<S: Services>(
    db: &rusqlite::Connection,
    reader: &str,
    name: &str,
    now: i64,
    options: &Options,
) -> wordperch_store::Result<export::File> {
    let book = options.book.as_deref();
    let archived = S::Notebook::export::<Ports<S>>(db, reader, book)?;
    let empty = archived
        .get("pages")
        .and_then(|pages| pages.as_array())
        .is_none_or(Vec::is_empty);
    let pages = if empty || !options.notes || options.format == "json" {
        Vec::new()
    } else {
        S::Notebook::exported_markdown::<Ports<S>>(db, reader, book, options.language)?
    };
    let helpers = if book.is_some() {
        Vec::new()
    } else {
        S::Helpers::archive(db, reader)?
    };
    let helpers = (!helpers.is_empty())
        .then(|| serde_json::to_value(helpers))
        .transpose()
        .map_err(|_| Error::Internal("the helpers could not be exported"))?;
    let notebook = export::Notebook {
        archived: (!empty).then_some(archived),
        pages: pages.into_iter().map(|page| (page.file, page.text)).collect(),
    };
    let mut recordings = S::Audiobooks::exported(db, reader)?;
    for recording in &mut recordings {
        recording.book_id = S::LibraryRecordings::book_of(db, &recording.audiobook_id)?.unwrap_or_default();
    }
    let others = export::Others {
        notebook,
        recordings,
        helpers,
    };
    S::ReadingExport::export(db, reader, name, now, options, others)
}

async fn by_ticket<S: Services>(api: &Arc<Api<S>>, ticket: &str) -> Result<export::File, Stop> {
    library(api).await?;
    let (reader, expires, options) = api
        .exports
        .take(ticket)
        .ok_or(Stop::Fail(Error::Failure("sign_in_required")))?;
    Ok(api
        .db(move |store| {
            let now = wordperch_store::now();
            if expires < now {
                return Err(Error::Failure("sign_in_required"));
            }
            store.read(|db| {
                let name = S::AccountsReader::active_name(db, &reader)?;
                let name = name.ok_or(Error::Failure("sign_in_required"))?;
                exported::<S>(db, &reader, &name, now, &options)
            })
        })
        .await?)
}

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
    fn names_are_written_quoted_and_as_latin_1() {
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
