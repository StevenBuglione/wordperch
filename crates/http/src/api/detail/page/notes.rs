#![expect(clippy::disallowed_methods, reason = "this SQL moves into its domain crate")]

use rusqlite::Connection;
use wordperch_core::utf16;
use wordperch_library_api::notes::Note;

use super::CinemaNote;

pub(super) fn study_notes(
    db: &Connection,
    principal: &str,
    edition: &str,
    title: &str,
) -> wordperch_store::Result<Vec<CinemaNote>> {
    let rows = db
        .prepare(
            "SELECT id, href, content, created_at FROM saved_study_note WHERE principal_id = ? AND edition_id = ?
            ORDER BY created_at DESC LIMIT 24",
        )?
        .query_map([principal, edition], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, i64>(3)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows
        .into_iter()
        .map(|(id, href, content, created_at)| {
            let raw = utf16::trim(&content);
            let first = utf16::lines(raw).first().map_or("", |line| {
                let line = utf16::trim(line);
                utf16::trim(line.strip_prefix('#').unwrap_or(line))
            });
            let heading = if first.is_empty() { "Study note" } else { first };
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
            }
        })
        .collect())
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
    }
}
