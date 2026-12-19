#![expect(clippy::disallowed_methods, reason = "this SQL moves into its domain crate")]

use std::sync::Arc;
use wordperch_kavita_api::client::Client as _;
use wordperch_library_api::catalog::query::QueryCalls as _;
use wordperch_library_api::copies::Copies as _;
use wordperch_reading_api::position::Position as _;

use rusqlite::OptionalExtension as _;
use serde::Serialize;
use wordperch_core::reading::kavita::ProgressLocator;
use wordperch_core::utf16;
use wordperch_kavita_api::Failure;
use wordperch_library_api::catalog::text::WHOLE_SERIES;
use wordperch_store::Error;

use super::super::Api;
use super::super::account::Stop;
use super::super::book::{book_copy, closed};
use super::super::catalog::{Reader, current, library_failed};
use super::super::prepare;
use super::page::SectionInfo;
use crate::Services;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct BookOpen {
    edition_id: String,
    title: String,
    author: Option<String>,
    href: String,
    offset: i32,
    sections: Vec<SectionInfo>,
    text: String,
    sha256: String,
    revision: i32,
    layout: Option<String>,
}

async fn live<S: Services>(api: &Arc<Api<S>>, reader: &Reader, book: &str) -> Option<ProgressLocator> {
    let (c, b) = (reader.connection.clone(), book.to_owned());
    let chapter = api
        .db(move |store| {
            store.read(|db| {
                let copy = S::LibraryCopies::of(db, &c, &b)?.map(|copy| copy.chapter);
                if let Some(chapter) = copy.filter(|ch| ch != WHOLE_SERIES) {
                    return Ok(Some(chapter));
                }
                Ok(S::LibraryCatalogQuery::book(db, &c, &b)?
                    .map(|listed| listed.upstream_chapter)
                    .filter(|ch| ch != WHOLE_SERIES))
            })
        })
        .await
        .ok()
        .flatten()?;
    let (own, loan) = book_copy(api, reader, book).await.ok()?;
    if loan.is_some() {
        let _ = closed(api, reader, loan.as_ref(), Ok(())).await;
        return None;
    }
    let found = match own.upstream.kavita.progress(&own.upstream.key, &chapter).await {
        Ok(found) => found,
        Err(Failure(code)) => {
            let _ = library_failed(api, reader, code).await;
            return None;
        }
    };
    current(api, reader).await.ok()?;
    found.map(|p| ProgressLocator {
        section: p.section,
        anchor: p.anchor,
        updated_at: p.updated_at,
    })
}

fn creator(fields: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(fields).ok()?;
    match value.get("creators")?.as_array()?.first()? {
        serde_json::Value::String(s) => Some(s.clone()),
        serde_json::Value::Null => Some("null".into()),
        serde_json::Value::Number(n) => Some(n.to_string()),
        serde_json::Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

pub(super) async fn open<S: Services>(api: &Arc<Api<S>>, reader: &Reader, id: &str) -> Result<BookOpen, Stop> {
    let copy = prepare::prepare(api, reader, id, true).await?;
    let live = live(api, reader, id).await;
    let reader = reader.clone();
    Ok(api
        .db(move |store| {
            store.read(|db| {
                if !prepare::still::<S>(db, &reader)? {
                    return Err(Error::Failure("sign_in_required"));
                }
                let edition = copy.edition_id.as_str();
                let lengths: Vec<(String, i32)> = db
                    .prepare("SELECT href, LENGTH(text) FROM reading_resource WHERE edition_id=? ORDER BY rowid")?
                    .query_map([edition], |r| Ok((r.get(0)?, r.get::<_, Option<i32>>(1)?.unwrap_or(0))))?
                    .collect::<rusqlite::Result<_>>()?;
                let place = S::ReadingPosition::opening_place(
                    db,
                    &reader.grant.id,
                    edition,
                    &reader.connection,
                    live.as_ref(),
                )?;
                let first = lengths
                    .iter()
                    .find(|(_, length)| *length > 0)
                    .or_else(|| lengths.first())
                    .ok_or(Error::Failure("book_not_found"))?;
                let href = place
                    .as_ref()
                    .map(|p| &p.href)
                    .filter(|h| lengths.iter().any(|(href, _)| href == *h))
                    .unwrap_or(&first.0)
                    .clone();
                let offset = place.as_ref().filter(|p| p.href == href).map_or(0, |p| p.offset);
                let (text, sha256): (String, String) = db
                    .query_row(
                        "SELECT text, sha256 FROM reading_resource WHERE edition_id=? AND href=?",
                        [edition, &href],
                        |r| Ok((r.get(0)?, r.get(1)?)),
                    )
                    .optional()?
                    .ok_or(Error::Failure("book_not_found"))?;
                let author = db
                    .query_row(
                        "SELECT fields FROM edition_metadata WHERE edition_id=?",
                        [edition],
                        |r| r.get::<_, Option<String>>(0),
                    )
                    .optional()?
                    .flatten()
                    .and_then(|f| creator(&f));
                let revision = S::ReadingPosition::checkpoint(db, &reader.grant.id, edition)?.map_or(0, |c| c.revision);
                let length = i32::try_from(utf16::utf16_len(&text)).unwrap_or(i32::MAX);
                Ok(BookOpen {
                    edition_id: copy.edition_id.clone(),
                    title: copy.title.clone(),
                    author,
                    offset: offset.clamp(0, length),
                    sections: lengths
                        .into_iter()
                        .zip(0..)
                        .map(|((href, length), index)| SectionInfo::plain(href, index, length))
                        .collect(),
                    href,
                    text,
                    sha256,
                    revision,
                    layout: copy.layout.clone(),
                })
            })
        })
        .await?)
}
