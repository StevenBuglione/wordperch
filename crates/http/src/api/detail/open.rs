use std::sync::Arc;
use wordperch_kavita_api::client::Client as _;
use wordperch_library_api::catalog::states::LivePlace;
use wordperch_reading_api::edition::Edition as _;
use wordperch_reading_api::position::Position as _;
use wordperch_reading_api::prepared::Elsewhere;

use serde::Serialize;
use wordperch_core::reading::kavita::ProgressLocator;
use wordperch_core::utf16;
use wordperch_kavita_api::Failure;
use wordperch_store::Error;

use super::super::Api;
use super::super::account::Stop;
use super::super::book::{book_copy, closed, keep_place, library_chapter};
use super::super::catalog::{Reader, current, library_failed};
use super::super::prepare;
use super::names;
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
    #[serde(skip_serializing_if = "Option::is_none")]
    place_notice: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    place_elsewhere: Option<Elsewhere>,
}

async fn live<S: Services>(api: &Arc<Api<S>>, reader: &Reader, book: &str) -> Option<(String, ProgressLocator)> {
    let (own, loan) = book_copy(api, reader, book).await.ok()?;
    if loan.is_some() {
        drop(closed(api, reader, loan.as_ref(), Ok(())).await);
        return None;
    }
    let chapter = library_chapter(api, &own.upstream, book).await?;
    let found = match own.upstream.kavita.progress(&own.upstream.key, &chapter).await {
        Ok(found) => found,
        Err(Failure(code)) => {
            drop(library_failed(api, reader, code).await);
            return None;
        }
    };
    current(api, reader).await.ok()?;
    let place = found.map(|p| ProgressLocator {
        section: p.section,
        anchor: p.anchor,
        updated_at: p.updated_at,
    })?;
    let connection = own.upstream.source.connection;
    keep_place(api, (&reader.grant.id, &connection), book, &chapter, &place).await;
    Some((connection, place))
}

fn creator(fields: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(fields).ok()?;
    match value.get("creators")?.as_array()?.first()? {
        serde_json::Value::String(s) => Some(s.clone()),
        serde_json::Value::Null => Some("null".into()),
        serde_json::Value::Number(n) => Some(n.to_string()),
        serde_json::Value::Bool(b) => Some(b.to_string()),
        serde_json::Value::Array(_) | serde_json::Value::Object(_) => None,
    }
}

pub(super) async fn open<S: Services>(api: &Arc<Api<S>>, reader: &Reader, id: &str) -> Result<BookOpen, Stop> {
    let copy = prepare::prepare(api, reader, id, prepare::Purpose::Opening).await?;
    let live = live(api, reader, id).await;
    let reader = reader.clone();
    let named = prepare::contents::of_edition(api, &copy.edition_id).await;
    let mut opened = api
        .db(move |store| {
            store.read(|db| {
                prepare::require_current::<S>(db, &reader)?;
                let edition = copy.edition_id.as_str();
                let lengths = S::ReadingEdition::resource_lengths(db, edition)?;
                let live = live.as_ref().map(|(connection, place)| LivePlace { connection, place });
                let place = S::ReadingPosition::opening(db, &reader.grant.id, edition, live, None)?.map(|o| o.place);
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
                let (text, sha256) =
                    S::ReadingEdition::resource(db, edition, &href)?.ok_or(Error::Failure("book_not_found"))?;
                let author = S::ReadingEdition::fields(db, edition)?.and_then(|f| creator(&f));
                let revision = place.as_ref().map_or(0, |p| p.revision);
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
                    place_notice: copy.place_notice.clone(),
                    place_elsewhere: copy.place_elsewhere.clone(),
                })
            })
        })
        .await?;
    if let Some(contents) = named {
        names::name_sections(&contents, &mut opened.sections);
        let edition = opened.edition_id.clone();
        names::say_openings(api, &edition, &mut opened.sections).await;
    }
    Ok(opened)
}
