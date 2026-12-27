use rusqlite::{Connection, params};
use wordperch_store::Result;

pub use wordperch_providers_api::accounts::Unresolved;

pub fn of(db: &Connection, reader: &str) -> Result<Vec<Unresolved>> {
    let mut statement = db.prepare(
        "SELECT provider,label,page,held,since FROM reader_ai_unresolved WHERE principal_id=? ORDER BY since,provider",
    )?;
    let rows = statement.query_map(params![reader], |row| {
        Ok(Unresolved {
            provider: row.get(0)?,
            label: row.get(1)?,
            page: row.get(2)?,
            held: row.get(3)?,
            since: row.get(4)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub fn add(db: &Connection, reader: &str, left: &Unresolved) -> Result<bool> {
    let added = db.execute(
        "INSERT INTO reader_ai_unresolved(principal_id,provider,label,page,held,since) VALUES(?,?,?,?,?,?)
         ON CONFLICT(principal_id,provider) DO NOTHING",
        params![reader, left.provider, left.label, left.page, left.held, left.since],
    )?;
    Ok(added > 0)
}

pub fn settle(db: &Connection, reader: &str, provider: &str) -> Result<()> {
    db.execute(
        "DELETE FROM reader_ai_unresolved WHERE principal_id=? AND provider=?",
        params![reader, provider],
    )?;
    Ok(())
}

pub fn no_longer_held(db: &Connection, reader: &str, provider: &str) -> Result<()> {
    db.execute(
        "DELETE FROM reader_ai_unresolved WHERE principal_id=? AND provider=? AND held=1",
        params![reader, provider],
    )?;
    Ok(())
}
