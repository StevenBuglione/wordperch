use std::collections::HashSet;

use rusqlite::{Connection, OptionalExtension as _, Transaction, params};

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

pub(super) fn do_no_more(from: &Connection, to: &Transaction<'_>, known: &HashSet<String>) -> rusqlite::Result<bool> {
    let mut complete = true;
    let held: Vec<(String, String)> = to
        .prepare("SELECT id, principal_id FROM helper")?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<Result<_, _>>()?;
    for (helper, _) in held.iter().filter(|(_, reader)| known.contains(reader)) {
        let today = from
            .query_row(
                "SELECT state, on_tv, messages FROM helper WHERE id=?",
                [helper],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, bool>(1)?,
                        Some(row.get::<_, i64>(2)?),
                    ))
                },
            )
            .optional();
        complete &= today.is_ok();
        let (state, on_tv, messages) = today.ok().flatten().unwrap_or(("paused".to_owned(), false, None));
        to.execute(
            "UPDATE helper SET state=iif(state='on', ?2, state), on_tv=min(on_tv, ?3),
                messages=min(messages, coalesce(?4, messages)) WHERE id=?1",
            params![helper, state, on_tv, messages],
        )?;
    }
    if has_table(to, "helper_due")? {
        to.execute(
            "DELETE FROM helper_due WHERE helper_id IN (SELECT id FROM helper WHERE state<>'on')",
            [],
        )?;
    }
    if has_table(to, "helper_waits")? {
        to.execute(
            "DELETE FROM helper_waits WHERE helper_id IN (SELECT id FROM helper WHERE state<>'on')",
            [],
        )?;
    }
    if has_table(to, "helper_event")? {
        to.execute(
            "DELETE FROM helper_event WHERE helper_id IN (SELECT id FROM helper WHERE state<>'on')",
            [],
        )?;
    }
    Ok(complete)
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
    if from.prepare("SELECT 1 FROM helper_server WHERE off=1")?.exists([])? {
        to.execute(
            "INSERT INTO helper_server(id, off) VALUES(1, 1) ON CONFLICT(id) DO UPDATE SET off=1",
            [],
        )?;
    }
    Ok(())
}
