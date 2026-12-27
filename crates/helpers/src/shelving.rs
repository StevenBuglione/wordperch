use rusqlite::{Connection, params};
use wordperch_creations_api::run::Change;
use wordperch_helpers_api::Shelved;
use wordperch_store::Result;

pub(crate) fn shelved(changes: &[Change]) -> Vec<Shelved> {
    let put = changes.iter().filter_map(|change| match change {
        Change::Shelve { shelf, book } => Some(Shelved {
            shelf: shelf.clone(),
            book: book.clone(),
        }),
        Change::Put { .. }
        | Change::Set { .. }
        | Change::Message { .. }
        | Change::Join { .. }
        | Change::Write { .. }
        | Change::Send { .. } => None,
    });
    put.collect()
}

pub(crate) fn remember(db: &Connection, run: &str, principal: &str, shelved: &[Shelved]) -> Result<()> {
    let mut insert =
        db.prepare_cached("INSERT INTO helper_run_shelf(run_id, principal_id, shelf_id, book_id) VALUES(?, ?, ?, ?)")?;
    for one in shelved {
        insert.execute(params![run, principal, one.shelf, one.book])?;
    }
    Ok(())
}

pub(crate) fn remembered(db: &Connection, run: &str) -> Result<Vec<Shelved>> {
    let mut found =
        db.prepare_cached("SELECT shelf_id, book_id FROM helper_run_shelf WHERE run_id=? ORDER BY rowid")?;
    let all = found.query_map([run], |row| {
        Ok(Shelved {
            shelf: row.get(0)?,
            book: row.get(1)?,
        })
    })?;
    Ok(all.collect::<rusqlite::Result<_>>()?)
}
