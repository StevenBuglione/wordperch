use std::collections::HashSet;

use rusqlite::{Connection, OptionalExtension as _, Row, named_params, params};
use serde::{Deserialize, Serialize};
use wordperch_contract::types::{NotePageChange, NotePageChangeOrigin, NotePageHistory, NotePageKept, NotePageTouched};
use wordperch_notebook_api::Edits;
use wordperch_store::{CachedReads as _, Result};

use crate::model::{json, live_page, written};
use crate::plan::{Before, Finished};

const CHANGE: &str = "c.id, c.origin, c.summary, c.did, c.created_at, c.undone_at";
const HISTORY: usize = 50;
const TOUCHED: i64 = 20;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Did {
    added: i64,
    changed: i64,
    moved: i64,
    removed: i64,
    pages_added: i64,
    pages_removed: i64,
    restyled: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    considered: Vec<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    asked: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    about: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    book: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    helped: bool,
}

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Weighed<'a> {
    pub(crate) considered: &'a [String],
    pub(crate) asked: bool,
    pub(crate) about: Option<&'a str>,
    pub(crate) book: Option<&'a str>,
    pub(crate) helped: bool,
}

fn count(items: usize) -> i64 {
    i64::try_from(items).unwrap_or(i64::MAX)
}

impl Did {
    pub(crate) fn of(finished: &[Finished], weighed: Weighed<'_>) -> Self {
        let mut did = Self {
            considered: weighed.considered.to_vec(),
            asked: weighed.asked,
            helped: weighed.helped,
            about: weighed.about.map(str::to_owned),
            book: weighed.book.map(str::to_owned),
            ..Self::default()
        };
        for Finished { before, .. } in finished {
            did.added += count(before.added.len());
            did.changed += count(before.changed.len());
            did.moved += count(before.moved.len());
            did.removed += count(before.removed.len());
            did.pages_added += i64::from(before.made);
            did.pages_removed += i64::from(before.deleted.is_some());
            did.restyled |= before.title.is_some() || before.layout.is_some() || before.recast();
        }
        did
    }
}

pub(crate) const fn origin(origin: NotePageChangeOrigin) -> &'static str {
    match origin {
        NotePageChangeOrigin::Reader => "reader",
        NotePageChangeOrigin::Talk => "talk",
        NotePageChangeOrigin::Chat => "chat",
        NotePageChangeOrigin::Tidy => "tidy",
    }
}

pub(crate) fn origin_of(name: &str) -> NotePageChangeOrigin {
    match name {
        "talk" => NotePageChangeOrigin::Talk,
        "chat" => NotePageChangeOrigin::Chat,
        "tidy" => NotePageChangeOrigin::Tidy,
        _ => NotePageChangeOrigin::Reader,
    }
}

fn read(r: &Row<'_>) -> rusqlite::Result<NotePageChange> {
    let did: Did = json(r, 3)?;
    Ok(NotePageChange {
        id: r.get(0)?,
        origin: origin_of(&r.get::<_, String>(1)?),
        summary: r.get(2)?,
        added: did.added,
        changed: did.changed,
        moved: did.moved,
        removed: did.removed,
        pages_added: did.pages_added,
        pages_removed: did.pages_removed,
        restyled: did.restyled,
        pages: Vec::new(),
        created_at: r.get(4)?,
        undone_at: r.get(5)?,
    })
}

pub(crate) fn touched(db: &Connection, change: &str, asked: Option<&str>) -> Result<Vec<NotePageTouched>> {
    Ok(db
        .prepare_cached(
            "SELECT p.id, p.title, t.revision FROM notebook_change_page t JOIN notebook_page p ON p.id=t.page_id
             WHERE t.change_id=?1 ORDER BY p.id IS NOT ?2, t.position LIMIT ?3",
        )?
        .query_map(params![change, asked, TOUCHED], |r| {
            Ok(NotePageTouched {
                page: r.get(0)?,
                title: r.get(1)?,
                revision: r.get(2)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?)
}

pub(crate) fn one(db: &Connection, reader: &str, id: &str) -> Result<Option<NotePageChange>> {
    let found = db
        .query_row_cached(
            &format!("SELECT {CHANGE} FROM notebook_change c WHERE c.id=? AND c.principal_id=?"),
            [id, reader],
            read,
        )
        .optional()?;
    let Some(mut change) = found else {
        return Ok(None);
    };
    change.pages = touched(db, id, None)?;
    Ok(Some(change))
}

pub(crate) fn considered(db: &Connection, reader: &str, since: i64) -> Result<HashSet<String>> {
    Ok(db
        .prepare_cached(
            "SELECT DISTINCT scrap.value FROM notebook_change c JOIN json_each(c.did, '$.considered') scrap
             WHERE c.principal_id=? AND c.origin='tidy' AND c.created_at>?",
        )?
        .query_map(params![reader, since], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}

pub(crate) fn asked_since(db: &Connection, reader: &str, since: i64) -> Result<bool> {
    Ok(db.query_row_cached(
        "SELECT EXISTS (SELECT 1 FROM notebook_change WHERE principal_id=? AND origin='tidy' AND created_at>?
            AND did->>'$.asked'=1)",
        params![reader, since],
        |r| r.get(0),
    )?)
}

pub(crate) fn taken_for(db: &Connection, reader: &str, books: &str) -> Result<Option<String>> {
    Ok(db
        .query_row_cached(
            "SELECT c.did->>'$.about' FROM notebook_change c
             WHERE c.principal_id=?1 AND c.origin='tidy' AND c.did->>'$.about' IS NOT NULL AND EXISTS
                (SELECT 1 FROM notebook_change_page t JOIN notebook_page p ON p.id=t.page_id
                 WHERE t.change_id=c.id AND p.book_id IN (SELECT value FROM json_each(?2)))
             ORDER BY c.created_at DESC, c.id LIMIT 1",
            [reader, books],
            |r| r.get(0),
        )
        .optional()?)
}

pub(crate) fn tidied(db: &Connection, reader: &str, book: &str) -> Result<Vec<String>> {
    Ok(db
        .prepare_cached(
            "SELECT id FROM notebook_change WHERE principal_id=? AND origin='tidy' AND did->>'$.book'=?
                AND did->>'$.helped' IS NULL
             ORDER BY created_at DESC, id",
        )?
        .query_map([reader, book], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}

pub(crate) fn helped(db: &Connection, reader: &str, book: &str) -> Result<Vec<String>> {
    Ok(db
        .prepare_cached(
            "SELECT id FROM notebook_change WHERE principal_id=? AND origin='tidy' AND did->>'$.book'=?
                AND did->>'$.helped'=1
             ORDER BY created_at DESC, id",
        )?
        .query_map([reader, book], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}

pub(crate) fn meeting(db: &Connection, reader: &str, book: &str) -> Result<Vec<String>> {
    Ok(db
        .prepare_cached(
            "SELECT p.id FROM notebook_page p WHERE p.principal_id=?1 AND p.kind='book' AND p.book_id<>?2 AND (
                EXISTS (SELECT 1 FROM notebook_block b WHERE b.page_id=p.id AND b.fields->>'$.part'='meets'
                    AND b.fields->>'$.book'=?2)
                OR EXISTS (SELECT 1 FROM notebook_change_page t WHERE t.page_id=p.id
                    AND instr(t.before, '\"'||?2||'\"')>0))",
        )?
        .query_map([reader, book], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}

pub(crate) fn asked_before(db: &Connection, reader: &str, operation: &str) -> Result<Option<(String, String)>> {
    Ok(db
        .query_row_cached(
            "SELECT id, request FROM notebook_change WHERE principal_id=? AND operation=?",
            [reader, operation],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?)
}

pub(crate) struct New<'a> {
    pub(crate) id: &'a str,
    pub(crate) reader: &'a str,
    pub(crate) request: &'a str,
    pub(crate) weighed: Weighed<'a>,
    pub(crate) now: i64,
}

pub(crate) fn save(db: &Connection, new: &New<'_>, edits: &Edits, finished: &[Finished]) -> Result<()> {
    db.prepare_cached(
        "INSERT INTO notebook_change(id, principal_id, operation, request, origin, summary, notice, did, created_at)
         VALUES(:id, :reader, :operation, :request, :origin, :summary, :notice, :did, :now)",
    )?
    .execute(named_params! {
        ":id": new.id,
        ":reader": new.reader,
        ":operation": edits.operation,
        ":request": new.request,
        ":origin": origin(edits.origin),
        ":summary": edits.summary,
        ":notice": edits.notice,
        ":did": written(&Did::of(finished, new.weighed))?,
        ":now": new.now,
    })?;
    for (position, done) in (0_i64..).zip(finished) {
        save_before(db, new.id, position, &done.page.id, done.page.revision, &done.before)?;
    }
    Ok(())
}

pub(crate) fn save_before(
    db: &Connection,
    change: &str,
    position: i64,
    page: &str,
    revision: i64,
    before: &Before,
) -> Result<()> {
    db.prepare_cached(
        "INSERT INTO notebook_change_page(change_id, page_id, position, revision, before) VALUES(?,?,?,?,?)",
    )?
    .execute(params![change, page, position, revision, written(before)?])?;
    Ok(())
}

pub(crate) struct Touch {
    pub(crate) page: String,
    pub(crate) revision: i64,
    pub(crate) before: Before,
}

pub(crate) fn touches(db: &Connection, change: &str) -> Result<Vec<Touch>> {
    Ok(db
        .prepare_cached(
            "SELECT page_id, revision, before FROM notebook_change_page WHERE change_id=? ORDER BY position",
        )?
        .query_map([change], |r| {
            Ok(Touch {
                page: r.get(0)?,
                revision: r.get(1)?,
                before: json(r, 2)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?)
}

pub(crate) fn removed_later(db: &Connection, page: &str, revision: i64, block: &str) -> Result<bool> {
    Ok(db.query_row_cached(
        "SELECT EXISTS (SELECT 1 FROM notebook_change_page t JOIN notebook_change c ON c.id=t.change_id
            JOIN json_each(t.before, '$.removed') gone
            WHERE t.page_id=?1 AND t.revision>?2 AND c.undone_at IS NULL AND gone.value->>'$.id'=?3)",
        params![page, revision, block],
        |r| r.get(0),
    )?)
}

pub(crate) fn taken_out(db: &Connection, page: &str) -> Result<Vec<String>> {
    Ok(db
        .prepare_cached(
            "SELECT DISTINCT gone.value->>'$.text' FROM notebook_change_page t
             JOIN notebook_change c ON c.id=t.change_id AND c.origin<>'tidy' AND c.undone_at IS NULL
             JOIN (SELECT '$.removed' AS part UNION ALL SELECT '$.changed') parts
             JOIN json_each(t.before, parts.part) gone
             WHERE t.page_id=? AND gone.value->>'$.author'='agent' AND trim(gone.value->>'$.text')<>''
             ORDER BY t.revision DESC LIMIT 100",
        )?
        .query_map([page], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}

pub(crate) fn kept(db: &Connection, change: &str) -> Result<Vec<NotePageKept>> {
    Ok(db.query_row_cached("SELECT kept FROM notebook_change WHERE id=?", [change], |r| json(r, 0))?)
}

pub(crate) fn undone(db: &Connection, change: &str, kept: &[NotePageKept], now: i64) -> Result<()> {
    db.prepare_cached("UPDATE notebook_change SET undone_at=coalesce(undone_at,?), kept=? WHERE id=?")?
        .execute(params![now, written(kept)?, change])?;
    Ok(())
}

pub(crate) fn history(db: &Connection, reader: &str, page: &str, before: Option<i64>) -> Result<NotePageHistory> {
    live_page(db, reader, page)?;
    let mut found = db
        .prepare_cached(&format!(
            "SELECT {CHANGE}, t.revision FROM notebook_change_page t JOIN notebook_change c ON c.id=t.change_id
             WHERE t.page_id=?1 AND t.revision<?2 ORDER BY t.revision DESC LIMIT ?3"
        ))?
        .query_map(params![page, before.unwrap_or(i64::MAX), count(HISTORY + 1)], |r| {
            Ok((read(r)?, r.get::<_, i64>(6)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let more = found.len() > HISTORY;
    found.truncate(HISTORY);
    let next = found.last().filter(|_| more).map(|(_, revision)| *revision);
    let mut changes = Vec::with_capacity(found.len());
    for (mut change, _) in found {
        change.pages = touched(db, &change.id, Some(page))?;
        changes.push(change);
    }
    Ok(NotePageHistory { changes, next })
}

pub(crate) fn last_written(db: &Connection, reader: &str, page: Option<&str>, since: i64) -> Result<Option<String>> {
    Ok(db
        .query_row_cached(
            "SELECT c.id FROM notebook_change c WHERE c.principal_id=?1 AND c.origin IN ('talk','chat')
                AND c.undone_at IS NULL AND c.created_at>=?3
                AND (?2 IS NULL OR EXISTS (SELECT 1 FROM notebook_change_page t WHERE t.change_id=c.id AND t.page_id=?2))
             ORDER BY c.created_at DESC, c.rowid DESC LIMIT 1",
            params![reader, page, since],
            |r| r.get(0),
        )
        .optional()?)
}
