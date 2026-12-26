use rusqlite::{Connection, OptionalExtension as _, Row, params};
use std::collections::HashMap;
use wordperch_core::reading::kavita::{KavitaProgress, ProgressLocator, kavita_time};
use wordperch_core::reading::library_place::{LibraryPlace, PageStart, Span, place_by_file, place_by_page};
use wordperch_core::utf16;
use wordperch_library_api::catalog::query::View;
use wordperch_library_api::catalog::states::{LibraryProgress, LivePlace, Located};
use wordperch_store::CachedReads as _;

use crate::catalog::query::opened_by;

use super::{position_in, section_words};

const FIRST_LIBRARY: &str = "Kavita";
const PDF_TEXT: &str = "wp-pdf-text-";

#[derive(Debug, Clone)]
pub(super) struct Kept {
    connection: String,
    library: String,
    progress: KavitaProgress,
    anchor: Option<String>,
}

impl Kept {
    fn read(r: &Row<'_>) -> rusqlite::Result<(String, Self)> {
        Ok((
            r.get(0)?,
            Self {
                connection: r.get(1)?,
                library: r.get(2)?,
                progress: KavitaProgress {
                    pages_read: r.get(3)?,
                    pages: r.get::<_, Option<i32>>(4)?.unwrap_or(0),
                    last_read_at: r.get(5)?,
                },
                anchor: r.get(6)?,
            },
        ))
    }

    fn at(&self) -> i64 {
        kavita_time(self.progress.last_read_at.as_deref())
    }

    pub(super) fn has_pages(&self) -> bool {
        self.progress.pages > 0
    }

    fn finished(&self) -> bool {
        self.progress.pages > 0 && self.progress.pages_read >= self.progress.pages
    }
}

fn library_name(db: &Connection, connection: &str) -> rusqlite::Result<String> {
    let name: Option<String> = db
        .query_row_cached(
            "SELECT name FROM library_member WHERE connection_id=?",
            [connection],
            |r| r.get(0),
        )
        .optional()?;
    Ok(name.unwrap_or_else(|| FIRST_LIBRARY.to_owned()))
}

pub(super) fn all_kept(
    db: &Connection,
    principal: &str,
    within: Option<&View>,
) -> rusqlite::Result<Vec<(String, Kept)>> {
    let rows: Vec<(String, Kept)> = db
        .prepare_cached(&format!(
            "SELECT COALESCE(a.work_id,b.book_id), p.connection_id, COALESCE(m.name,?2), p.pages_read, b.pages, p.last_read_at, p.anchor
             FROM catalog_progress p
             JOIN catalog_book b ON b.connection_id=p.connection_id AND b.upstream_series=p.upstream_series AND b.upstream_chapter=p.upstream_chapter
             LEFT JOIN work_alias a ON a.alias=b.book_id
             LEFT JOIN library_member m ON m.connection_id=p.connection_id
             WHERE p.principal_id=?1 AND p.pages_read > 0 AND {}",
            opened_by(within)
        ))?
        .query_map(params![principal, FIRST_LIBRARY], Kept::read)?
        .collect::<rusqlite::Result<_>>()?;
    let mut newest: Vec<(String, Kept)> = Vec::new();
    let mut index: HashMap<String, usize> = HashMap::new();
    for (book, kept) in rows {
        match index.get(&book).and_then(|at| newest.get_mut(*at)) {
            Some(known) if kept.at() >= known.1.at() => known.1 = kept,
            Some(_) => {}
            None => {
                index.insert(book.clone(), newest.len());
                newest.push((book, kept));
            }
        }
    }
    Ok(newest)
}

pub(super) fn kept_of(
    db: &Connection,
    principal: &str,
    book: &str,
    within: Option<&View>,
) -> rusqlite::Result<Option<Kept>> {
    let copies: Vec<Kept> = db
        .prepare_cached(&format!(
            "SELECT b.book_id, p.connection_id, COALESCE(m.name,?3), p.pages_read, b.pages, p.last_read_at, p.anchor
             FROM catalog_book b
             CROSS JOIN catalog_progress p ON p.principal_id=?1 AND p.connection_id=b.connection_id AND p.upstream_series=b.upstream_series AND p.upstream_chapter=b.upstream_chapter
             LEFT JOIN library_member m ON m.connection_id=p.connection_id
             WHERE b.book_id IN (SELECT ?2 UNION SELECT alias FROM work_alias WHERE work_id=?2) AND p.pages_read > 0 AND {}",
            opened_by(within)
        ))?
        .query_map(params![principal, book, FIRST_LIBRARY], |r| Kept::read(r).map(|(_, kept)| kept))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(copies.into_iter().max_by_key(Kept::at))
}

fn kept_for(db: &Connection, principal: &str, book: &str, within: Option<&View>) -> rusqlite::Result<Vec<Kept>> {
    db.prepare_cached(&format!(
        "SELECT b.book_id, p.connection_id, COALESCE(m.name,?3), p.pages_read, b.pages, p.last_read_at, p.anchor
         FROM catalog_book b
         CROSS JOIN catalog_progress p ON p.principal_id=?1 AND p.connection_id=b.connection_id AND p.upstream_series=b.upstream_series AND p.upstream_chapter=b.upstream_chapter
         LEFT JOIN library_member m ON m.connection_id=p.connection_id
         WHERE b.book_id IN (SELECT ?2 UNION SELECT alias FROM work_alias WHERE work_id=?2 UNION SELECT work_id FROM work_alias WHERE alias=?2)
           AND p.pages_read > 0 AND {}",
        opened_by(within)
    ))?
    .query_map(params![principal, book, FIRST_LIBRARY], |r| Kept::read(r).map(|(_, kept)| kept))?
    .collect()
}

fn heard(db: &Connection, known: &mut Vec<Kept>, live: LivePlace<'_>) -> rusqlite::Result<()> {
    let Some(page) = live.place.section.filter(|page| *page > 0) else {
        return Ok(());
    };
    let before = known.iter().position(|kept| kept.connection == live.connection);
    let before = before.map(|at| known.remove(at));
    let library = match &before {
        Some(kept) => kept.library.clone(),
        None => library_name(db, live.connection)?,
    };
    known.push(Kept {
        connection: live.connection.to_owned(),
        library,
        progress: KavitaProgress {
            pages_read: page,
            pages: before.as_ref().map_or(0, |kept| kept.progress.pages),
            last_read_at: live
                .place
                .updated_at
                .clone()
                .or_else(|| before.and_then(|kept| kept.progress.last_read_at)),
        },
        anchor: live.place.anchor.clone(),
    });
    Ok(())
}

pub(crate) fn library_progress(
    db: &Connection,
    principal: &str,
    book: &str,
    edition: Option<&str>,
    live: Option<LivePlace<'_>>,
    within: Option<&View>,
) -> rusqlite::Result<Option<LibraryProgress>> {
    let mut known = kept_for(db, principal, book, within)?;
    if let Some(live) = live {
        heard(db, &mut known, live)?;
    }
    match known.into_iter().max_by_key(Kept::at) {
        Some(kept) => located(db, edition, kept).map(Some),
        None => Ok(None),
    }
}

pub(crate) fn opened_here(db: &Connection, principal: &str, book: &str) -> rusqlite::Result<bool> {
    db.query_row_cached(
        "SELECT EXISTS(SELECT 1 FROM reader_open_edition WHERE principal_id=?1 AND opened_at>0 AND book_id IN (
             SELECT ?2 UNION SELECT alias FROM work_alias WHERE work_id=?2 UNION SELECT work_id FROM work_alias WHERE alias=?2))",
        [principal, book],
        |r| r.get(0),
    )
}

pub(crate) fn library_standing(
    db: &Connection,
    principal: &str,
    book: &str,
    edition: Option<&str>,
    within: Option<&View>,
) -> rusqlite::Result<Option<LibraryProgress>> {
    let edition = match edition {
        Some(edition) if opened_here(db, principal, book)? => Some(edition),
        _ => None,
    };
    library_progress(db, principal, book, edition, None, within)
}

pub(super) fn located(db: &Connection, edition: Option<&str>, kept: Kept) -> rusqlite::Result<LibraryProgress> {
    let at = kept.at();
    let found = match edition {
        Some(edition) => in_text(db, edition, &kept)?,
        None => None,
    };
    let finished = kept.finished();
    let by_pages = i64::from(kept.progress.pages_read) * 100 / i64::from(kept.progress.pages.max(1));
    let percent = match &found {
        _ if finished => 100,
        Some(found) => found.position.percent,
        None => i32::try_from(by_pages.clamp(1, 99)).unwrap_or(1),
    };
    Ok(LibraryProgress {
        library: kept.library,
        percent,
        finished,
        at,
        found,
    })
}

fn in_text(db: &Connection, edition: &str, kept: &Kept) -> rusqlite::Result<Option<Located>> {
    let sections = section_words(db, edition)?;
    let spans: Vec<Span> = sections
        .iter()
        .map(|section| Span {
            href: section.href.clone(),
            length: section.length,
        })
        .collect();
    let version: Option<String> = db
        .query_row_cached("SELECT text_version FROM reading_edition WHERE id=?", [edition], |r| {
            r.get(0)
        })
        .optional()?;
    let paged = version.is_some_and(|version| version.starts_with(PDF_TEXT));
    let mut progress = kept.progress.clone();
    if progress.pages <= 0 {
        progress.pages = pages_of(db, edition, paged, spans.len())?;
    }
    let found = if paged {
        place_by_page(&spans, &progress, |page| page_start(db, edition, page))?
    } else {
        place_by_file(&spans, &progress, kept.anchor.as_deref(), |href| {
            db.query_row_cached(
                "SELECT text FROM reading_resource WHERE edition_id=? AND href=?",
                params![edition, href],
                |r| r.get(0),
            )
            .optional()
        })?
    };
    Ok(found.map(|LibraryPlace { place, reach }| Located {
        position: position_in(&sections, Some(&place.href), place.offset),
        place,
        reach,
    }))
}

fn pages_of(db: &Connection, edition: &str, paged: bool, sections: usize) -> rusqlite::Result<i32> {
    let sections = i32::try_from(sections).unwrap_or(i32::MAX);
    if !paged {
        return Ok(sections);
    }
    let counted: i32 = db.query_row_cached("SELECT count(*) FROM reading_page WHERE edition_id=?", [edition], |r| {
        r.get(0)
    })?;
    Ok(if counted > 0 { counted } else { sections })
}

fn page_start(db: &Connection, edition: &str, page: i32) -> rusqlite::Result<Option<PageStart>> {
    db.query_row_cached(
        "SELECT href,utf16_offset FROM reading_page WHERE edition_id=? AND page=?",
        params![edition, page],
        |r| {
            Ok(PageStart {
                href: r.get(0)?,
                offset: r.get(1)?,
            })
        },
    )
    .optional()
}

pub(crate) fn only_chapter(db: &Connection, connection: &str, book: &str) -> rusqlite::Result<Option<String>> {
    db.query_row_cached(
        "SELECT only_chapter FROM catalog_book WHERE connection_id=? AND book_id=? AND upstream_chapter='0' AND only_chapter IS NOT NULL",
        [connection, book],
        |r| r.get(0),
    )
    .optional()
}

pub(crate) fn keep_only_chapter(db: &Connection, connection: &str, book: &str, chapter: &str) -> rusqlite::Result<()> {
    db.execute(
        "UPDATE catalog_book SET only_chapter=? WHERE connection_id=? AND book_id=? AND upstream_chapter='0'",
        [chapter, connection, book],
    )?;
    Ok(())
}

pub(crate) fn keep_library_place(
    db: &Connection,
    principal: &str,
    book: &str,
    chapter: &str,
    live: LivePlace<'_>,
) -> rusqlite::Result<()> {
    let ProgressLocator {
        section: Some(page @ 1..),
        anchor,
        updated_at,
    } = live.place
    else {
        return Ok(());
    };
    let anchor = anchor.as_deref().filter(|anchor| !utf16::is_blank(anchor));
    db.execute(
        "INSERT INTO catalog_progress(principal_id, connection_id, upstream_series, upstream_chapter, pages_read, last_read_at, anchor)
         SELECT ?1, b.connection_id, b.upstream_series, b.upstream_chapter, ?5, ?6, ?7 FROM catalog_book b
         WHERE b.connection_id=?2 AND b.book_id=?3 AND b.upstream_chapter IN (?4,'0')
         ON CONFLICT(principal_id, connection_id, upstream_series, upstream_chapter) DO UPDATE SET
             pages_read=excluded.pages_read, last_read_at=COALESCE(excluded.last_read_at, last_read_at), anchor=excluded.anchor",
        params![principal, live.connection, book, chapter, page, updated_at, anchor],
    )?;
    Ok(())
}
