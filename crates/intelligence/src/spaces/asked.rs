use rusqlite::{Connection, Row, named_params};
use wordperch_intelligence_api::spaces::{Asked, Fence};
use wordperch_store::Result;

use super::{TELLS_PRIVATE, VISIBLE};

const NEWEST: i64 = 500;
const LONGEST: i64 = 2_000;

fn question(r: &Row<'_>) -> rusqlite::Result<Asked> {
    Ok(Asked {
        message: r.get(0)?,
        thread: r.get(1)?,
        text: r.get(2)?,
        chapter: r.get(3)?,
        created_at: r.get(4)?,
    })
}

pub fn asked(db: &Connection, reader: &str, book: &str, fence: Option<&Fence>) -> Result<Vec<Asked>> {
    let mut statement = db.prepare_cached(&format!(
        "SELECT m.id, m.thread_id, substr(m.text,1,:longest),
            (SELECT c.number FROM ai_place p JOIN reading_chapter c ON c.edition_id=p.edition_id
                AND c.href=(SELECT s.href FROM (SELECT r.href, row_number() OVER (ORDER BY r.rowid) AS at
                    FROM reading_resource r WHERE r.edition_id=p.edition_id) s WHERE s.at=p.section+1)
                AND c.utf16_offset<=p.utf16_offset
                WHERE p.subject='message' AND p.subject_id=m.id ORDER BY c.utf16_offset DESC LIMIT 1), m.created_at
            FROM ai_thread t JOIN ai_message m ON m.thread_id=t.id
            WHERE t.principal_id=:reader AND t.book_id=:book AND m.role='reader' AND m.kept_out=0
            AND trim(m.text)<>'' AND (:edition IS NULL OR ({VISIBLE} AND NOT ({TELLS_PRIVATE})))
            ORDER BY m.created_at DESC, m.id DESC LIMIT :newest"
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
