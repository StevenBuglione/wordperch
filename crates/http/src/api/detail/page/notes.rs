use rusqlite::Connection;
use wordperch_core::language::Language;
use wordperch_core::utf16;
use wordperch_library_api::notes::Note;
use wordperch_study_api::notes::Notes as _;

use super::CinemaNote;
use crate::Services;

pub(super) fn study_notes<S: Services>(
    db: &Connection,
    principal: &str,
    edition: &str,
    title: &str,
) -> wordperch_store::Result<Vec<CinemaNote>> {
    let rows = S::StudyNotes::recent_saved(db, principal, edition)?;
    Ok(rows
        .into_iter()
        .map(|(id, href, content, created_at)| {
            let raw = utf16::trim(&content);
            let first = utf16::lines(raw).first().map_or("", |line| {
                let line = utf16::trim(line);
                utf16::trim(line.strip_prefix('#').unwrap_or(line))
            });
            let heading = if first.is_empty() {
                untitled(Language::English)
            } else {
                first
            };
            CinemaNote {
                id,
                title: utf16::take(heading, 80).into_owned(),
                book_title: title.to_owned(),
                chapter: href,
                body: utf16::take(raw, 480).into_owned(),
                created_at,
                kind: "study",
                quote: None,
                book_id: None,
                href: None,
                revision: None,
                review: None,
                placement: None,
                author: None,
            }
        })
        .collect())
}

fn untitled(language: Language) -> &'static str {
    language.pick("Study note", "Nota de estudio")
}

pub(super) fn say_untitled(note: &mut CinemaNote, language: Language) {
    if note.kind == "study" && note.title == untitled(Language::English) {
        untitled(language).clone_into(&mut note.title);
    }
}

pub(super) fn note_card(note: &Note, title: &str) -> CinemaNote {
    let chapter = note.chapter.map(|c| format!("Chapter {c}"));
    CinemaNote {
        id: note.id.clone(),
        title: chapter.clone().unwrap_or_else(|| "Highlight".into()),
        book_title: title.to_owned(),
        chapter: chapter.unwrap_or_else(|| note.href.clone()),
        body: note.body.clone(),
        created_at: note.updated_at,
        kind: if utf16::is_blank(&note.body) {
            "highlight"
        } else {
            "note"
        },
        quote: Some(note.quote.clone()),
        book_id: Some(note.book_id.clone()),
        href: note
            .placement
            .is_none()
            .then(|| format!("{}#{}", note.href, note.start)),
        revision: Some(note.revision),
        review: None,
        placement: note.placement.clone(),
        author: note.author.clone(),
    }
}
