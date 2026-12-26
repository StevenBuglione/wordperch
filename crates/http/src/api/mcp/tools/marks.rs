use serde_json::{Map, Value};
use std::sync::Arc;
use wordperch_core::utf16;
use wordperch_library_api::bookmarks::Bookmarks as _;
use wordperch_library_api::notes::Notes as _;
use wordperch_mcp_api::tokens::Tokens as _;
use wordperch_reading_api::evidence::Evidence as _;
use wordperch_reading_api::position::Position as _;

use wordperch_library_api::{bookmarks, notes};
use wordperch_mcp_api::rpc::Arguments;
use wordperch_mcp_api::tokens::{Activity, AgentAccess};
use wordperch_store::Error;

use super::super::super::Api;
use super::super::super::book::{in_edition, with_book_titled};
use super::super::super::catalog::for_agent;
use super::super::super::changes::Change;
use super::{Fail, failure, find_read, is_high_surrogate, open_to_ai, unit};
use crate::Services;

pub(super) async fn create_note<S: Services>(
    api: &Arc<Api<S>>,
    access: &AgentAccess,
    args: &Arguments<'_>,
) -> Result<String, Fail> {
    let book = args.required("book_id", 200)?;
    let quote = args.required("quote", 1000)?;
    let body = args.required("note", 4000)?;
    if !access.allow_changes {
        return Err(failure("agent_changes_off"));
    }
    let text = utf16::trim(&quote).to_owned();
    if !(4..=1000).contains(&utf16::utf16_len(&text)) || utf16::utf16_len(&body) > 4000 || utf16::is_blank(&body) {
        return Err(failure("invalid_note"));
    }
    let reader = for_agent(api, &access.principal).await?;
    let title = with_book_titled(api, &reader, &book).await?;
    let access = access.clone();
    let made = in_edition(api, &reader, move |db, principal, now| {
        open_to_ai::<S>(db, principal, &book)?;
        let edition = S::LibraryNotes::edition_for(db, principal, &book)?.ok_or(Error::Failure("passage_not_read"))?;
        let (href, start, end) =
            find_read::<S>(db, principal, &edition, &text)?.ok_or(Error::Failure("passage_not_read"))?;
        let mut input = notes::Input {
            href,
            start,
            end,
            quote: text,
            body: utf16::trim(&body).to_owned(),
            chapter: None,
            id: None,
            author: Some(access.label.clone()),
        };
        S::LibraryNotes::validate(&input)?;
        input.chapter = S::LibraryNotes::chapter(db, &edition, &input.href)?;
        let note = S::LibraryNotes::insert(db, principal, &book, &edition, &input, now)?;
        let summary = format!("Added a note in {title}");
        let activity = Activity {
            tool: "create_note",
            book: Some(&book),
            summary: &summary,
            chars: 0,
        };
        S::McpTokens::log(db, &access, activity, now)?;
        Ok(note)
    })
    .await?;
    api.space_changed(&reader.grant.id, &made.book_id);
    let _nobody_waits = api.live.changed(&reader.grant.id, Change::Shelf);
    let mut out = Map::new();
    out.insert("id".into(), made.id.into());
    out.insert("bookId".into(), made.book_id.into());
    if let Some(chapter) = made.chapter {
        out.insert("chapter".into(), chapter.into());
    }
    out.insert("quote".into(), made.quote.into());
    out.insert("note".into(), made.body.into());
    if let Some(author) = made.author {
        out.insert("author".into(), author.into());
    }
    Ok(Value::Object(out).to_string())
}

pub(super) async fn bookmark<S: Services>(
    api: &Arc<Api<S>>,
    access: &AgentAccess,
    args: &Arguments<'_>,
) -> Result<String, Fail> {
    let book = args.required("book_id", 200)?;
    let quote = args.string("quote", 1000)?.filter(|q| !utf16::is_blank(q));
    if !access.allow_changes {
        return Err(failure("agent_changes_off"));
    }
    let reader = for_agent(api, &access.principal).await?;
    let title = with_book_titled(api, &reader, &book).await?;
    let access = access.clone();
    let mark = in_edition(api, &reader, move |db, principal, now| {
        open_to_ai::<S>(db, principal, &book)?;
        let edition =
            S::LibraryNotes::edition_for(db, principal, &book)?.ok_or(Error::Failure("reading_place_required"))?;
        let (href, offset) = match quote {
            None => {
                let place = S::ReadingPosition::checkpoint(db, principal, &edition)?
                    .ok_or(Error::Failure("reading_place_required"))?;
                (place.href, place.offset)
            }
            Some(quote) => {
                let text = utf16::trim(&quote);
                if !(4..=1000).contains(&utf16::utf16_len(text)) {
                    return Err(Error::Failure("invalid_bookmark"));
                }
                let (href, start, _) =
                    find_read::<S>(db, principal, &edition, text)?.ok_or(Error::Failure("passage_not_read"))?;
                (href, start)
            }
        };
        let source = S::ReadingEvidence::evidence_text(db, &edition, &href)?;
        let input = bookmarks::Input {
            excerpt: excerpt(&source, offset, &title),
            href,
            offset,
        };
        S::LibraryBookmarks::validate(&input)?;
        let chapter = S::LibraryNotes::chapter(db, &edition, &input.href)?;
        let at = wordperch_library_api::ReaderEdition {
            principal,
            book: &book,
            edition: &edition,
        };
        let mark = S::LibraryBookmarks::insert(db, at, &input, chapter, now)?;
        let summary = format!("Added a bookmark in {title}");
        let activity = Activity {
            tool: "add_bookmark",
            book: Some(&book),
            summary: &summary,
            chars: 0,
        };
        S::McpTokens::log(db, &access, activity, now)?;
        Ok(mark)
    })
    .await?;
    let _nobody_waits = api.live.changed(&reader.grant.id, Change::Shelf);
    let mut out = Map::new();
    out.insert("id".into(), mark.id.into());
    out.insert("bookId".into(), mark.book_id.into());
    if let Some(chapter) = mark.chapter {
        out.insert("chapter".into(), chapter.into());
    }
    out.insert("excerpt".into(), mark.excerpt.into());
    Ok(Value::Object(out).to_string())
}

pub(super) fn excerpt(source: &str, offset: i32, title: &str) -> String {
    let units: Vec<u16> = source.encode_utf16().collect();
    let space = |u: &u16| char::from_u32(u32::from(*u)).is_some_and(utf16::is_whitespace);
    let from = unit(offset).min(units.len());
    let rest = units.get(from..).unwrap_or_default();
    let rest = rest
        .get(rest.iter().take_while(|u| space(u)).count()..)
        .unwrap_or_default();
    let mut cut = rest.get(..rest.len().min(120)).unwrap_or_default();
    while let Some((last, before)) = cut.split_last()
        && space(last)
    {
        cut = before;
    }
    if let Some((last, before)) = cut.split_last()
        && is_high_surrogate(*last)
    {
        cut = before;
    }
    if cut.is_empty() {
        title.to_owned()
    } else {
        utf16::from_units(cut)
    }
}
