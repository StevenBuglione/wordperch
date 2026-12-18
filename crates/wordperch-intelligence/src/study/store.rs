//! What study keeps (Kotlin `StudyHistory.kt`'s `loadStudy`/`saveStudy`, `StudySaves.kt` and the quiz's automation
//! event): the quiz record per edition in `reader_study`, and a paragraph of a finished result kept as a note.

use rusqlite::{Connection, OptionalExtension as _, params};
use wordperch_accounts::{Error, Result};
use wordperch_domain::intelligence::study::{StudyHistory, StudyPage, clipped};
use wordperch_domain::kotlin;
use wordperch_domain::thrown::Start;
use wordperch_library::notes;

use super::operations::{STALE, Save};
use crate::assistant::unreadable;
use crate::tasks::wire::{Mode, Wire};

/// `ReaderEvents.QUIZ_COMPLETED`.
pub const QUIZ_COMPLETED: &str = "quiz.completed";

/// `loadStudy`: the reader's quiz record for this edition, or a new one. A record Kotlin couldn't read fails with its exception.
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

/// `saveStudy`.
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

/// The last answer completes the quiz (#108): `quiz.completed` for the round, with its score.
pub fn quiz_completed(
    db: &Connection,
    reader: &str,
    session: &str,
    book: &str,
    page: &StudyPage,
    now: i64,
) -> Result<()> {
    let correct = page.results.iter().filter(|r| **r).count();
    let data = serde_json::json!({ "correct": correct, "total": page.questions.len() }).to_string();
    wordperch_library::events::emit(db, reader, QUIZ_COMPLETED, session, book, &data, now)
}

/// `replace(Regex("\\s+"), " ")`: each run of ASCII whitespace as one space.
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

/// `recapScope()`: the scope a personal recap was asked for, kept with a moment saved from it (#61).
fn recap_scope(page: &StudyPage) -> Option<String> {
    if page.mode != "recap" || page.from.is_none() && page.person.is_none() {
        return None;
    }
    let up_to = page.up_to?;
    let start = page.from.unwrap_or(1);
    let span = if start >= up_to {
        format!("Recap of chapter {up_to}")
    } else {
        format!("Recap of chapters {start}–{up_to}")
    };
    Some(match &page.person {
        Some(person) => format!("{span}, following {person}"),
        None => span,
    })
}

/// Where a study's record or paragraph is kept: the reader, the book and the edition it was read in.
#[derive(Debug, Clone, Copy)]
pub struct Kept<'a> {
    pub reader: &'a str,
    pub book: &'a str,
    pub edition: &'a str,
}

/// `saveStudyParagraph`: one approved, single-source paragraph as a note, the passage it explains checked against the
/// edition's text. A replay returns the note it made; the same paragraph saved before is that note.
pub fn save_paragraph(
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
    let source = &page.sources[block.sources[0]];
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
    if kotlin::substring(&text, start, end).as_deref() != Some(source.quote.as_str()) {
        return Err(stale());
    }
    if let Some(previous) = previous {
        let (note, kept_in) = notes::one(db, reader, previous)?.ok_or_else(stale)?;
        if note.book_id != book || kept_in != edition {
            return Err(stale());
        }
        return Ok(previous.to_owned());
    }
    let body = if selection.format == "card" {
        let quote = clipped(kotlin::trim(&squeeze(&source.quote)), 150);
        format!(
            "What does this passage mean?\n“{quote}”\n\n{}\n\n#flashcard",
            block.text
        )
    } else {
        let scope = recap_scope(page).map_or_else(String::new, |s| format!("\n\n{s}"));
        let tag = if page.mode == "explain" { "explanation" } else { "recap" };
        format!("{}{scope}\n\n#{tag}", block.text)
    };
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
    };
    notes::validate(&input)?;
    Ok(notes::insert(db, reader, book, edition, &input, now)?.id)
}
