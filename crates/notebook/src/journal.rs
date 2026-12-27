use std::collections::{HashMap, HashSet};

use rusqlite::params;
use wordperch_contract::types::{BookJournal, NoteQuestion, NoteScrap, NotebookBook, NotebookHome, NotebookInsight};
use wordperch_core::language::Language;
use wordperch_core::utf16;
use wordperch_library_api::notes::Note;
use wordperch_notebook_api::{Asked, Ports};
use wordperch_store::{Connection, Error, Result, Sqlite};

use crate::model::{clip, written};
use crate::printed::{self, OF_BLOCK, OF_PAGE, TITLE_OF_BLOCK, TITLE_OF_PAGE};
use crate::read::{self, Only, after, cursor};
use crate::telling;

const RECENT: usize = 12;
const BOOKS: usize = 100;
const LISTED: usize = 60;
const SAID: usize = 200;
const WORTH: i64 = 14 * 24 * 60 * 60 * 1_000;

pub(crate) fn home<P: Ports<Sqlite>>(
    db: &Connection,
    reader: &str,
    now: i64,
    language: Language,
) -> Result<NotebookHome> {
    Ok(NotebookHome {
        recent: read::listed(db, reader, &Only::default(), RECENT)?.pages,
        books: books::<P>(db, reader)?,
        worth_knowing: worth_knowing(db, reader, now, language)?,
        resting: None,
    })
}

fn books<P: Ports<Sqlite>>(db: &Connection, reader: &str) -> Result<Vec<NotebookBook>> {
    let paged = db
        .prepare_cached(
            "SELECT book_id, count(*), max(updated_at) FROM notebook_page
             WHERE principal_id=? AND book_id IS NOT NULL AND deleted_at IS NULL GROUP BY book_id",
        )?
        .query_map([reader], |r| Ok((r.get(0)?, r.get(1)?, 0, r.get(2)?)))?
        .collect::<rusqlite::Result<Vec<(String, i64, i64, i64)>>>()?;
    let noted = P::noted_books(db, reader)?;
    let noted = noted
        .into_iter()
        .map(|noted| (noted.book, 0, noted.notes, noted.updated_at));
    let mut found: HashMap<String, NotebookBook> = HashMap::new();
    for (book, pages, notes, updated_at) in paged.into_iter().chain(noted) {
        let work = P::work(db, &book)?;
        let entry = found.entry(work.clone()).or_insert_with(|| NotebookBook {
            book: work,
            title: String::new(),
            pages: 0,
            notes: 0,
            updated_at: 0,
        });
        entry.pages += pages;
        entry.notes += notes;
        entry.updated_at = entry.updated_at.max(updated_at);
    }
    let mut books: Vec<NotebookBook> = found.into_values().collect();
    books.sort_by(|a, b| b.updated_at.cmp(&a.updated_at).then_with(|| a.book.cmp(&b.book)));
    books.truncate(BOOKS);
    for book in &mut books {
        book.title = P::title(db, &book.book)?;
    }
    Ok(books)
}

fn worth_knowing(db: &Connection, reader: &str, now: i64, language: Language) -> Result<Option<NotebookInsight>> {
    let mut statement = db.prepare_cached(
        "SELECT c.notice, c.id, p.id, c.origin='tidy' AND NOT EXISTS (SELECT 1 FROM notebook_change e
            WHERE e.principal_id=c.principal_id AND e.origin='tidy' AND e.id<>c.id AND e.created_at<=c.created_at
                AND e.did->>'$.helped' IS NULL)
         FROM notebook_change c JOIN notebook_change_page t ON t.change_id=c.id
         JOIN notebook_page p ON p.id=t.page_id
         WHERE c.principal_id=?1 AND c.notice IS NOT NULL AND c.undone_at IS NULL AND c.created_at>?2
            AND p.deleted_at IS NULL ORDER BY c.created_at DESC, c.id, t.position LIMIT 1",
    )?;
    let mut found = statement.query_map(params![reader, now - WORTH], |r| {
        Ok(NotebookInsight {
            text: telling::told(r.get(0)?, language),
            change: r.get(1)?,
            page: r.get(2)?,
            first: r.get(3)?,
        })
    })?;
    Ok(found.next().transpose()?)
}

fn questions(db: &Connection, reader: &str, books: &[String]) -> Result<Vec<NoteQuestion>> {
    Ok(db
        .prepare_cached(&format!(
            "SELECT p.id, p.title, b.id, b.text, coalesce({OF_BLOCK}, {OF_PAGE}),
                CASE WHEN {OF_BLOCK} IS NOT NULL THEN {TITLE_OF_BLOCK} WHEN {OF_PAGE} IS NOT NULL THEN {TITLE_OF_PAGE}
                    ELSE coalesce({TITLE_OF_BLOCK}, {TITLE_OF_PAGE}) END
             FROM notebook_page p JOIN notebook_block b ON b.page_id=p.id AND b.kind='prompt'
             WHERE p.principal_id=?1 AND p.deleted_at IS NULL AND p.kind<>'book'
                AND p.book_id IN (SELECT value FROM json_each(?2)) AND trim(coalesce(b.fields->>'$.answer', ''))='' AND NOT EXISTS
                    (SELECT 1 FROM notebook_block a WHERE a.page_id=b.page_id AND a.fields->>'$.answers'=b.id)
             ORDER BY p.updated_at DESC, p.id DESC, b.sort, b.id LIMIT ?3"
        ))?
        .query_map(
            params![reader, written(books)?, i64::try_from(LISTED).unwrap_or(i64::MAX)],
            |r| {
                Ok(NoteQuestion {
                    page: r.get(0)?,
                    title: r.get(1)?,
                    block: r.get(2)?,
                    text: clip(&r.get::<_, String>(3)?, SAID),
                    chapter: r.get(4)?,
                    chapter_title: r.get(5)?,
                })
            },
        )?
        .collect::<rusqlite::Result<_>>()?)
}

fn noted(note: Note) -> NoteScrap {
    let placed = note.placement.is_none();
    NoteScrap {
        id: note.id,
        kind: if utf16::is_blank(&note.body) {
            "highlight"
        } else {
            "note"
        }
        .to_owned(),
        quote: note.quote,
        text: note.body,
        chapter: note.chapter.map(i64::from),
        chapter_title: None,
        href: placed.then_some(note.href),
        start: placed.then(|| i64::from(note.start)),
        end: placed.then(|| i64::from(note.end)),
        thread: None,
        created_at: note.created_at.saturating_mul(1_000),
    }
}

fn asked(asked: Asked) -> NoteScrap {
    NoteScrap {
        id: asked.message,
        kind: "question".to_owned(),
        quote: String::new(),
        text: asked.text,
        chapter: asked.chapter,
        chapter_title: None,
        href: asked.href,
        start: asked.start,
        end: None,
        thread: Some(asked.thread),
        created_at: asked.created_at,
    }
}

fn filed(db: &Connection, reader: &str, scraps: &[NoteScrap]) -> Result<HashSet<String>> {
    let ids: Vec<&str> = scraps.iter().map(|scrap| scrap.id.as_str()).collect();
    Ok(db
        .prepare_cached(
            "SELECT DISTINCT s.source_id FROM notebook_source s JOIN notebook_page p ON p.id=s.page_id
             WHERE s.source_id IN (SELECT value FROM json_each(?1)) AND p.principal_id=?2 AND p.deleted_at IS NULL
                AND p.kind<>'book'",
        )?
        .query_map([written(&ids)?.as_str(), reader], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}

fn gathered(notes: Vec<Note>, questions: Vec<Asked>) -> Vec<NoteScrap> {
    let questions = questions.into_iter().map(asked);
    notes.into_iter().map(noted).chain(questions).collect()
}

fn named<P: Ports<Sqlite>>(db: &Connection, reader: &str, book: &str, scraps: &mut [NoteScrap]) -> Result<()> {
    let Some(here) = P::here(db, reader, book)? else {
        return Ok(());
    };
    for scrap in scraps {
        if let (Some(href), Some(start)) = (&scrap.href, scrap.start) {
            let (number, title) = printed::chapter(db, &here.edition, href, start)?;
            scrap.chapter_title = title.filter(|_| scrap.chapter.is_none_or(|told| Some(told) == number));
        }
    }
    Ok(())
}

fn unfiled(db: &Connection, reader: &str, mut scraps: Vec<NoteScrap>) -> Result<Vec<NoteScrap>> {
    let filed = filed(db, reader, &scraps)?;
    scraps.retain(|scrap| !filed.contains(&scrap.id));
    scraps.sort_by(|a, b| b.created_at.cmp(&a.created_at).then_with(|| b.id.cmp(&a.id)));
    Ok(scraps)
}

pub(crate) fn journal<P: Ports<Sqlite>>(
    db: &Connection,
    reader: &str,
    book: &str,
    before: Option<&str>,
) -> Result<BookJournal> {
    let work = P::work(db, book)?;
    let books = read::same_books::<P>(db, reader, &work)?;
    let mut scraps = unfiled(
        db,
        reader,
        gathered(P::notes(db, reader, &work)?, P::asked(db, reader, &work, None)?),
    )?;
    let scrap_count = i64::try_from(scraps.len()).unwrap_or(i64::MAX);
    let from = after(before)?;
    if before.is_some() {
        scraps.retain(|scrap| (scrap.created_at, scrap.id.as_str()) < (from.0, from.1.as_str()));
    }
    let more = scraps.len() > LISTED;
    scraps.truncate(LISTED);
    let next = scraps
        .last()
        .filter(|_| more)
        .map(|last| cursor(last.created_at, &last.id));
    named::<P>(db, reader, &work, &mut scraps)?;
    let only = Only {
        books: Some(&books),
        ..Only::default()
    };
    Ok(BookJournal {
        can_make_one_page: None,
        unnumbered: Vec::new(),
        title: P::title(db, &work)?,
        pages: read::listed(db, reader, &only, LISTED)?.pages,
        page_count: read::count(db, reader, &books)?,
        questions: questions(db, reader, &books)?,
        book: work,
        scraps,
        scrap_count,
        next,
    })
}

pub(crate) fn scraps<P: Ports<Sqlite>>(db: &Connection, reader: &str, book: &str) -> Result<Vec<NoteScrap>> {
    unfiled(db, reader, reached::<P>(db, reader, book)?)
}

pub(crate) fn reached<P: Ports<Sqlite>>(db: &Connection, reader: &str, book: &str) -> Result<Vec<NoteScrap>> {
    let work = P::work(db, book)?;
    if P::private(db, reader, &work)? {
        return Err(Error::Failure("intelligence_book_private"));
    }
    let Some(here) = P::here(db, reader, &work)? else {
        return Ok(Vec::new());
    };
    let mut notes = P::notes(db, reader, &work)?;
    notes.retain(|note| note.placement.is_none());
    let ends: Vec<(String, i32)> = notes.iter().map(|note| (note.href.clone(), note.end)).collect();
    let passed = P::passed(db, &here, &ends)?;
    let mut passed = passed.into_iter();
    notes.retain(|_| passed.next().unwrap_or(false));
    Ok(gathered(notes, P::asked(db, reader, &work, Some(&here))?))
}
