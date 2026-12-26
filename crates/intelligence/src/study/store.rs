use crate::rules::study::{StudyBlock, StudyHistory, StudyPage, clipped};
use rusqlite::{Connection, OptionalExtension as _, params};
use wordperch_core::thrown::Start;
use wordperch_core::utf16;
use wordperch_library_api::notes;
use wordperch_store::{Error, Result};

use super::operations::{STALE, Save};
use crate::assistant::unreadable;
use crate::tasks::wire::{Mode, Wire};
pub use wordperch_intelligence_api::study::store::Kept;

pub const QUIZ_COMPLETED: &str = "quiz.completed";

pub fn load(db: &Connection, reader: &str, book: &str, edition: &str) -> Result<StudyHistory> {
    let state: Option<String> = db
        .query_row(
            "SELECT state FROM reader_study WHERE principal_id=? AND book_id=? AND edition_id=?",
            params![reader, book, edition],
            |r| r.get(0),
        )
        .optional()?;
    match state {
        Some(state) => serde_json::from_str(&state).map_err(|_| unreadable(&state, Start::Object)),
        None => Ok(StudyHistory::default()),
    }
}

pub fn save(db: &Connection, reader: &str, book: &str, edition: &str, history: &StudyHistory) -> Result<()> {
    db.execute(
        "INSERT OR REPLACE INTO reader_study(principal_id,book_id,edition_id,revision,state) VALUES(?,?,?,?,?)",
        params![
            reader,
            book,
            edition,
            history.revision,
            history.wire(Mode::Lean).to_string()
        ],
    )?;
    Ok(())
}

pub fn quiz_completed<C: crate::Config>(
    db: &Connection,
    reader: &str,
    session: &str,
    book: &str,
    page: &StudyPage,
    now: i64,
) -> Result<()> {
    let correct = page.results.iter().filter(|r| **r).count();
    let data = serde_json::json!({ "correct": correct, "total": page.questions.len() }).to_string();
    <C::Events as wordperch_library_api::events::Events<wordperch_store::Sqlite>>::emit(
        db,
        wordperch_library_api::events::Event {
            principal: reader,
            kind: QUIZ_COMPLETED,
            subject: session,
            book,
            data: &data,
        },
        now,
    )
}

fn squeeze(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut space = false;
    for c in text.chars() {
        if matches!(c, ' ' | '\t'..='\r') {
            if !space {
                out.push(' ');
            }
            space = true;
        } else {
            out.push(c);
            space = false;
        }
    }
    out
}

fn recap_scope(page: &StudyPage, numbered: bool) -> Option<String> {
    if page.mode != "recap" || page.from.is_none() && page.person.is_none() {
        return None;
    }
    let up_to = page.up_to?;
    let start = page.from.unwrap_or(1);
    let span = if !numbered {
        "Recap of what you’ve read".to_owned()
    } else if start >= up_to {
        format!("Recap of chapter {up_to}")
    } else {
        format!("Recap of chapters {start}–{up_to}")
    };
    Some(match &page.person {
        Some(person) => format!("{span}, following {person}"),
        None => span,
    })
}

fn note_body(page: &StudyPage, block: &StudyBlock, quote: &str, card: bool, numbered: bool) -> String {
    if card {
        let quote = clipped(utf16::trim(&squeeze(quote)), 150);
        format!(
            "What does this passage mean?\n“{quote}”\n\n{}\n\n#flashcard",
            block.text
        )
    } else {
        let scope = recap_scope(page, numbered).map_or_else(String::new, |s| format!("\n\n{s}"));
        let tag = if page.mode == "explain" { "explanation" } else { "recap" };
        format!("{}{scope}\n\n#{tag}", block.text)
    }
}

pub fn save_paragraph<C: crate::Config>(
    db: &Connection,
    kept: &Kept<'_>,
    page: &StudyPage,
    selection: &Save,
    previous: Option<&str>,
    now: i64,
) -> Result<String> {
    let Kept { reader, book, edition } = *kept;
    let stale = || Error::Failure(STALE);
    let block = usize::try_from(selection.block)
        .ok()
        .and_then(|b| page.blocks.get(b))
        .ok_or_else(stale)?;
    if page.preparing
        || !page.valid()
        || !block.can_save(&page.mode)
        || !(selection.format == "note" || selection.format == "card")
    {
        return Err(stale());
    }
    let source = block
        .sources
        .first()
        .and_then(|&s| page.sources.get(s))
        .ok_or_else(stale)?;
    let text: Option<String> = db
        .query_row(
            "SELECT text FROM reading_resource WHERE edition_id=? AND href=?",
            params![edition, source.href],
            |r| r.get(0),
        )
        .optional()?;
    let text = text.ok_or_else(stale)?;
    let (start, end) = (
        usize::try_from(source.start).map_err(|_| stale())?,
        usize::try_from(source.end).map_err(|_| stale())?,
    );
    if utf16::substring(&text, start, end).as_deref() != Some(source.quote.as_str()) {
        return Err(stale());
    }
    if let Some(previous) = previous {
        let (note, kept_in) =
            <C::Notes as notes::Notes<wordperch_store::Sqlite>>::one(db, reader, previous)?.ok_or_else(stale)?;
        if note.book_id != book || kept_in != edition {
            return Err(stale());
        }
        return Ok(previous.to_owned());
    }
    let numbered = crate::assistant::last_printed::<C>(db, edition)?.is_some();
    let body = note_body(page, block, &source.quote, selection.format == "card", numbered);
    let same: Option<String> = db
        .query_row(
            "SELECT id FROM reader_note WHERE principal_id=? AND book_id=? AND edition_id=?
                AND href=? AND start_offset=? AND end_offset=? AND quote=? AND body=? AND placement IS NULL LIMIT 1",
            params![
                reader,
                book,
                edition,
                source.href,
                source.start,
                source.end,
                source.quote,
                body
            ],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(same) = same {
        return Ok(same);
    }
    let input = notes::Input {
        href: source.href.clone(),
        start: source.start,
        end: source.end,
        quote: source.quote.clone(),
        body,
        chapter: Some(source.chapter),
        id: None,
        author: None,
    };
    <C::Notes as notes::Notes<wordperch_store::Sqlite>>::validate(&input)?;
    Ok(<C::Notes as notes::Notes<wordperch_store::Sqlite>>::insert(db, reader, book, edition, &input, now)?.id)
}
