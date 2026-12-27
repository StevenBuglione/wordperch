use crate::rules::study::{StudyBlock, StudyHistory, StudyPage, StudySource, clipped};
use rusqlite::{Connection, OptionalExtension as _, params};
use wordperch_core::language::Language;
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

fn recap_scope(page: &StudyPage, numbered: bool, language: Language) -> Option<String> {
    if page.mode != "recap" || page.from.is_none() && page.person.is_none() {
        return None;
    }
    let up_to = page.up_to?;
    let start = page.from.unwrap_or(1);
    let span = match language {
        Language::English if !numbered => "Recap of what you’ve read".to_owned(),
        Language::English if start >= up_to => format!("Recap of chapter {up_to}"),
        Language::English => format!("Recap of chapters {start}–{up_to}"),
        Language::Spanish if !numbered => "Resumen de lo que has leído".to_owned(),
        Language::Spanish if start >= up_to => format!("Resumen del capítulo {up_to}"),
        Language::Spanish => format!("Resumen de los capítulos {start}–{up_to}"),
    };
    let following = language.pick("following", "siguiendo a");
    Some(match &page.person {
        Some(person) => format!("{span}, {following} {person}"),
        None => span,
    })
}

#[derive(Clone, Copy)]
struct Kind {
    card: bool,
    numbered: bool,
}

fn note_body(page: &StudyPage, block: &StudyBlock, quote: &str, kind: Kind, language: Language) -> String {
    if kind.card {
        let asked = language.pick("What does this passage mean?", "¿Qué significa este pasaje?");
        let quote = clipped(utf16::trim(&squeeze(quote)), 150);
        format!("{asked}\n“{quote}”\n\n{}\n\n#flashcard", block.text)
    } else {
        let scope = recap_scope(page, kind.numbered, language).map_or_else(String::new, |s| format!("\n\n{s}"));
        let tag = if page.mode == "explain" { "explanation" } else { "recap" };
        format!("{}{scope}\n\n#{tag}", block.text)
    }
}

fn already_kept(db: &Connection, kept: &Kept<'_>, source: &StudySource, bodies: [&str; 2]) -> Result<Option<String>> {
    let [english, spanish] = bodies;
    let same = db
        .query_row(
            "SELECT id FROM reader_note WHERE principal_id=? AND book_id=? AND edition_id=?
                AND href=? AND start_offset=? AND end_offset=? AND quote=? AND body IN (?,?) AND placement IS NULL LIMIT 1",
            params![
                kept.reader,
                kept.book,
                kept.edition,
                source.href,
                source.start,
                source.end,
                source.quote,
                english,
                spanish
            ],
            |r| r.get(0),
        )
        .optional()?;
    Ok(same)
}

pub fn save_paragraph<C: crate::Config>(
    db: &Connection,
    kept: &Kept<'_>,
    page: &StudyPage,
    selection: &Save,
    previous: Option<&str>,
    now: i64,
) -> Result<String> {
    let Kept {
        reader,
        book,
        edition,
        language,
    } = *kept;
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
    let kind = Kind {
        card: selection.format == "card",
        numbered,
    };
    let [english, spanish] = Language::ALL.map(|each| note_body(page, block, &source.quote, kind, each));
    if let Some(same) = already_kept(db, kept, source, [&english, &spanish])? {
        return Ok(same);
    }
    let input = notes::Input {
        href: source.href.clone(),
        start: source.start,
        end: source.end,
        quote: source.quote.clone(),
        body: language.pick(english, spanish),
        chapter: Some(source.chapter),
        id: None,
        author: None,
    };
    <C::Notes as notes::Notes<wordperch_store::Sqlite>>::validate(&input)?;
    Ok(<C::Notes as notes::Notes<wordperch_store::Sqlite>>::insert(db, reader, book, edition, &input, now)?.id)
}
