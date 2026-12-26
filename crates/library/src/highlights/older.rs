use rusqlite::{Connection, OptionalExtension as _, Row, params};
use wordperch_library_api::highlights::{DAYS_UNTIL_OLDER, Newest, Older};
use wordperch_library_api::home::date::Date;
use wordperch_store::CachedReads as _;

const DAY: i64 = 86_400;
const COLUMNS: &str = "n.id, n.book_id, n.edition_id, n.href, n.start_offset, n.placement IS NULL, n.quote, (SELECT c.number FROM reading_chapter c WHERE c.edition_id=n.edition_id AND c.href=n.href
                AND c.utf16_offset<=n.start_offset ORDER BY c.utf16_offset DESC LIMIT 1), n.created_at";

fn read(row: &Row<'_>) -> rusqlite::Result<Older> {
    Ok(Older {
        id: row.get(0)?,
        book: row.get(1)?,
        edition: row.get(2)?,
        href: row.get(3)?,
        start: row.get(4)?,
        is_placed: row.get(5)?,
        quote: row.get(6)?,
        chapter: row.get(7)?,
        created_at: row.get(8)?,
    })
}

pub fn newest(db: &Connection, principal: &str, most: usize) -> rusqlite::Result<Vec<Newest>> {
    let most = i64::try_from(most).unwrap_or(i64::MAX);
    db.prepare_cached(
        "SELECT n.book_id, (SELECT c.number FROM reading_chapter c WHERE c.edition_id=n.edition_id AND c.href=n.href
                AND c.utf16_offset<=n.start_offset ORDER BY c.utf16_offset DESC LIMIT 1), n.quote, n.body, n.created_at
         FROM reader_note n WHERE n.principal_id=? AND n.author IS NULL AND TRIM(n.quote)<>''
         ORDER BY n.created_at DESC, n.id LIMIT ?",
    )?
    .query_map(params![principal, most], |row| {
        Ok(Newest {
            book: row.get(0)?,
            chapter: row.get(1)?,
            quote: row.get(2)?,
            note: row.get(3)?,
            created_at: row.get(4)?,
        })
    })?
    .collect()
}

pub fn older(db: &Connection, principal: &str, now: i64, day: Date) -> rusqlite::Result<Vec<Older>> {
    db.prepare_cached(&format!(
        "SELECT {COLUMNS} FROM reader_note n
         WHERE n.principal_id=?1 AND n.created_at<?2 AND n.author IS NULL AND TRIM(n.quote)<>''
           AND n.id NOT IN (SELECT note_id FROM highlight_day WHERE principal_id=?1 AND day>?3 AND note_id IS NOT NULL)
         ORDER BY n.created_at, n.id"
    ))?
    .query_map(
        params![
            principal,
            now - DAYS_UNTIL_OLDER * DAY,
            day.epoch_day() - DAYS_UNTIL_OLDER
        ],
        read,
    )?
    .collect()
}

pub fn brought_back(db: &Connection, principal: &str, day: Date) -> rusqlite::Result<Option<Option<Older>>> {
    let note: Option<Option<String>> = db
        .query_row_cached(
            "SELECT note_id FROM highlight_day WHERE principal_id=? AND day=?",
            params![principal, day.epoch_day()],
            |row| row.get(0),
        )
        .optional()?;
    let Some(note) = note else {
        return Ok(None);
    };
    db.query_row_cached(
        &format!("SELECT {COLUMNS} FROM reader_note n WHERE n.id=? AND n.principal_id=?"),
        params![note, principal],
        read,
    )
    .optional()
    .map(Some)
}

pub fn bring_back(db: &Connection, principal: &str, day: Date, note: Option<&str>) -> rusqlite::Result<()> {
    let day = day.epoch_day();
    db.execute(
        "INSERT INTO highlight_day(principal_id, day, note_id) VALUES(?, ?, ?) ON CONFLICT DO NOTHING",
        params![principal, day, note],
    )?;
    db.execute(
        "DELETE FROM highlight_day WHERE principal_id=? AND day<?",
        params![principal, day - 2 * DAYS_UNTIL_OLDER],
    )?;
    Ok(())
}
