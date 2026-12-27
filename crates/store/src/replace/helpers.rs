use rusqlite::{Connection, Transaction};

use super::passwords::has_table;

pub(super) fn stay_off(from: &Connection, to: &Transaction<'_>) -> rusqlite::Result<()> {
    if both_have("helper_reader", from, to)? {
        readers(from, to)?;
    }
    if both_have("helper_server", from, to)? {
        everybody(from, to)?;
    }
    Ok(())
}

fn both_have(table: &str, from: &Connection, to: &Connection) -> rusqlite::Result<bool> {
    Ok(has_table(from, table)? && has_table(to, table)?)
}

fn readers(from: &Connection, to: &Transaction<'_>) -> rusqlite::Result<()> {
    let mut off = from.prepare("SELECT principal_id FROM helper_reader WHERE off=1")?;
    let mut turn_off = to.prepare(
        "INSERT INTO helper_reader(principal_id, off)
         SELECT ?1, 1 WHERE EXISTS(SELECT 1 FROM library_reader WHERE id=?1)
         ON CONFLICT(principal_id) DO UPDATE SET off=1",
    )?;
    let mut rows = off.query([])?;
    while let Some(row) = rows.next()? {
        turn_off.execute([row.get::<_, String>(0)?])?;
    }
    Ok(())
}

fn everybody(from: &Connection, to: &Transaction<'_>) -> rusqlite::Result<()> {
    if from
        .prepare("SELECT 1 FROM helper_server WHERE off=1")?
        .exists([])?
    {
        to.execute(
            "INSERT INTO helper_server(id, off) VALUES(1, 1) ON CONFLICT(id) DO UPDATE SET off=1",
            [],
        )?;
    }
    Ok(())
}
