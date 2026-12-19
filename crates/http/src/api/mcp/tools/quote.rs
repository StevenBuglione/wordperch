use crate::Services;
use rusqlite::Connection;
use serde_json::json;
use wordperch_core::utf16;
use wordperch_library_api::events::Events as _;
use wordperch_library_api::notes::Notes as _;
use wordperch_mcp_api::tokens::Tokens as _;
use wordperch_reading_api::evidence::Evidence as _;
use wordperch_reading_api::position::Position as _;

use wordperch_mcp_api::tokens::{Activity, AgentAccess};
use wordperch_mcp_api::tools::AGENT_BOOK_CHARS;
use wordperch_store::Error;

use super::Ask;

#[derive(Clone, Copy)]
pub(super) struct Quoted<'a> {
    pub(super) book: &'a str,
    pub(super) title: &'a str,
}

pub(super) fn quote<S: Services>(
    db: &Connection,
    principal: &str,
    access: &AgentAccess,
    quoted: Quoted<'_>,
    ask: Ask,
    now: i64,
) -> wordperch_store::Result<String> {
    let Quoted { book, title } = quoted;
    if S::LibraryEvents::private_book(db, principal, book)? {
        return Err(Error::Failure("book_private_from_ai"));
    }
    let edition = S::LibraryNotes::edition_for(db, principal, book)?.ok_or(Error::Failure("passage_not_read"))?;
    let hrefs = S::ReadingPosition::section_hrefs(db, &edition)?;
    let href = usize::try_from(ask.section)
        .ok()
        .and_then(|i| hrefs.get(i))
        .ok_or(Error::Failure("invalid_passage"))?;
    let readable = S::ReadingEvidence::confirmed_reach(db, principal, &edition)?.prefix(href);
    if ask.offset >= readable {
        return Err(Error::Failure("passage_not_read"));
    }
    let used = S::McpTokens::quoted(db, &access.token, book, now - 86_400)?;
    let allowed = ask.length.min(readable - ask.offset).min(AGENT_BOOK_CHARS - used);
    if allowed <= 0 {
        return Err(Error::Failure("passage_allowance_used"));
    }
    let text: Vec<u16> = S::ReadingEvidence::evidence_text(db, &edition, href)?
        .encode_utf16()
        .collect();
    let length = i32::try_from(text.len()).unwrap_or(i32::MAX);
    if ask.offset > length {
        return Err(Error::Internal("the passage starts past its section"));
    }
    let mut end = (ask.offset + allowed).min(length);
    if end < length && end > ask.offset && text.get(unit(end - 1)).is_some_and(|u| is_high_surrogate(*u)) {
        end -= 1;
    }
    let quoted = utf16::from_units(
        text.get(unit(ask.offset)..unit(end))
            .ok_or(Error::Internal("the passage ends before it starts"))?,
    );
    let size = end - ask.offset;
    let summary = format!("Quoted {size} characters from {title}");
    let activity = Activity {
        tool: "get_passage",
        book: Some(book),
        summary: &summary,
        chars: size,
    };
    S::McpTokens::log(db, access, activity, now)?;
    Ok(json!({
        "bookId": book,
        "title": title,
        "section": ask.section,
        "start": ask.offset,
        "end": end,
        "text": quoted,
        "more": end < readable,
        "allowanceLeft": AGENT_BOOK_CHARS - used - size,
    })
    .to_string())
}

pub(super) fn unit(at: i32) -> usize {
    usize::try_from(at).unwrap_or(0)
}

pub(super) const fn is_high_surrogate(u: u16) -> bool {
    matches!(u, 0xD800..=0xDBFF)
}

pub(super) fn find_read<S: Services>(
    db: &Connection,
    principal: &str,
    edition: &str,
    quote: &str,
) -> wordperch_store::Result<Option<(String, i32, i32)>> {
    let reach = S::ReadingEvidence::confirmed_reach(db, principal, edition)?;
    let wanted: Vec<u16> = quote.encode_utf16().collect();
    for href in S::ReadingPosition::section_hrefs(db, edition)? {
        let readable = reach.prefix(&href);
        if readable <= 0 {
            continue;
        }
        let text: Vec<u16> = S::ReadingEvidence::evidence_text(db, edition, &href)?
            .encode_utf16()
            .collect();
        let read = text.get(..unit(readable).min(text.len())).unwrap_or_default();
        if let Some(at) = read.windows(wanted.len()).position(|w| w == wanted.as_slice()) {
            let at = i32::try_from(at).unwrap_or(i32::MAX);
            let end = at + i32::try_from(wanted.len()).unwrap_or(0);
            return Ok(Some((href, at, end)));
        }
    }
    Ok(None)
}
