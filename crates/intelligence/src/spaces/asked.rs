use rusqlite::{Connection, Row, named_params};
use wordperch_intelligence_api::spaces::{Asked, Fence};
use wordperch_store::Result;

use super::{TELLS_PRIVATE, VISIBLE};

const NEWEST: i64 = 500;
const LONGEST: i64 = 2_000;

fn question(r: &Row<'_>) -> rusqlite::Result<Asked> {
    let placed = r.get::<_, Option<String>>(3)?.is_some();
    Ok(Asked {
        message: r.get(0)?,
        thread: r.get(1)?,
        text: r.get(2)?,
        href: r.get(3)?,
        start: r.get::<_, Option<i64>>(4)?.filter(|_| placed),
        chapter: r.get(5)?,
        created_at: r.get(6)?,
    })
}

pub fn asked(db: &Connection, reader: &str, book: &str, fence: Option<&Fence>) -> Result<Vec<Asked>> {
    let mut statement = db.prepare_cached(&format!(
        "SELECT q.id, q.thread_id, q.text, q.href, q.utf16_offset,
            (SELECT c.number FROM reading_chapter c WHERE c.edition_id=q.edition_id AND c.href=q.href
                AND c.utf16_offset<=q.utf16_offset ORDER BY c.utf16_offset DESC LIMIT 1), q.created_at
            FROM (SELECT m.id, m.thread_id, substr(m.text,1,:longest) AS text, m.created_at, p.edition_id, p.utf16_offset,
                (SELECT s.href FROM (SELECT r.href, row_number() OVER (ORDER BY r.rowid) AS at
                    FROM reading_resource r WHERE r.edition_id=p.edition_id) s WHERE s.at=p.section+1) AS href
            FROM ai_thread t JOIN ai_message m ON m.thread_id=t.id
            LEFT JOIN ai_place p ON p.subject='message' AND p.subject_id=m.id
                AND p.edition_id=coalesce(:edition,(SELECT o.edition_id FROM ai_place o
                    WHERE o.subject='message' AND o.subject_id=m.id ORDER BY o.own DESC LIMIT 1))
            WHERE t.principal_id=:reader AND t.book_id=:book AND m.role='reader' AND m.kept_out=0
            AND trim(m.text)<>'' AND (:edition IS NULL OR ({VISIBLE} AND NOT ({TELLS_PRIVATE})))
            ORDER BY m.created_at DESC, m.id DESC LIMIT :newest) q ORDER BY q.created_at DESC, q.id DESC"
    ))?;
    let found = statement.query_map(
        named_params! {
            ":longest": LONGEST, ":reader": reader, ":book": book, ":newest": NEWEST,
            ":edition": fence.map(|at| at.edition.as_str()), ":section": fence.map(|at| at.section),
            ":offset": fence.map(|at| at.offset),
        },
        question,
    )?;
    Ok(found.collect::<rusqlite::Result<_>>()?)
}
