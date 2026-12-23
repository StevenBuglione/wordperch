use std::path::Path;

use rusqlite::types::Value;
use rusqlite::{Connection, ErrorCode, OptionalExtension as _, Transaction, params_from_iter};

use super::status::Effects;
use super::{Foreseen, foreseen, narrowed, withdrawn};
use crate::snapshot::{ADDED_TODAY, KEPT_TODAY};

pub(super) fn today(current: &Path, staged: &Path) -> rusqlite::Result<Effects> {
    let from = Connection::open(current)?;
    let mut to = Connection::open(staged)?;
    to.pragma_update(None, "foreign_keys", true)?;
    let withdrawn = withdrawn::known(&from);
    let permissions = narrowed::known(&from).ok();
    let Foreseen { passwords, passkeys } = foreseen::compared(&from, &to, &withdrawn);
    let access_kept = withdrawn.complete && permissions.is_some();
    let tx = to.transaction()?;
    for table in KEPT_TODAY.iter().rev() {
        if !columns(&tx, table)?.is_empty() && !columns(&from, table)?.is_empty() {
            tx.execute(&format!("DELETE FROM {table}"), [])?;
        }
    }
    for table in KEPT_TODAY.iter().chain(&ADDED_TODAY) {
        copy(&from, &tx, table)?;
    }
    end_openings_without_their_device(&from, &tx)?;
    keep_owner(&from, &tx)?;
    withdrawn.keep(&tx)?;
    if let Some(permissions) = permissions {
        narrowed::keep(&tx, permissions)?;
    }
    tx.commit()?;
    Ok(Effects {
        access_kept,
        passwords,
        passkeys,
    })
}

fn columns(db: &Connection, table: &str) -> rusqlite::Result<Vec<String>> {
    db.prepare("SELECT name FROM pragma_table_info(?)")?
        .query_map([table], |row| row.get(0))?
        .collect()
}

fn copy(from: &Connection, to: &Transaction<'_>, table: &str) -> rusqlite::Result<()> {
    let held = columns(to, table)?;
    let shared: Vec<String> = columns(from, table)?
        .into_iter()
        .filter(|name| held.contains(name))
        .collect();
    if shared.is_empty() {
        return Ok(());
    }
    let names = shared.join(",");
    let marks = vec!["?"; shared.len()].join(",");
    let reader = shared.iter().position(|name| name == "principal_id");
    let mut insert = to.prepare(&format!("INSERT OR REPLACE INTO {table}({names}) VALUES({marks})"))?;
    let mut select = from.prepare(&format!("SELECT {names} FROM {table}"))?;
    let mut rows = select.query([])?;
    while let Some(row) = rows.next()? {
        let values = (0..shared.len())
            .map(|at| row.get::<_, Value>(at))
            .collect::<rusqlite::Result<Vec<_>>>()?;
        if !reader_exists(to, reader.and_then(|at| values.get(at)))? {
            continue;
        }
        match insert.execute(params_from_iter(values)) {
            Err(error) if error.sqlite_error_code() != Some(ErrorCode::ConstraintViolation) => return Err(error),
            _ => {}
        }
    }
    Ok(())
}

fn reader_exists(db: &Connection, reader: Option<&Value>) -> rusqlite::Result<bool> {
    match reader {
        None | Some(Value::Null) => Ok(true),
        Some(id) => Ok(db
            .query_row("SELECT 1 FROM library_reader WHERE id=?", [id], |_| Ok(()))
            .optional()?
            .is_some()),
    }
}

fn end_openings_without_their_device(from: &Connection, to: &Transaction<'_>) -> rusqlite::Result<()> {
    if columns(from, "admin_session_device")?.is_empty() {
        return Ok(());
    }
    let mut opened = from.prepare("SELECT verifier FROM admin_session_device")?;
    let mut rows = opened.query([])?;
    while let Some(row) = rows.next()? {
        to.execute(
            "DELETE FROM admin_session WHERE verifier=? AND verifier NOT IN (SELECT verifier FROM admin_session_device)",
            [row.get::<_, Value>(0)?],
        )?;
    }
    Ok(())
}

fn keep_owner(from: &Connection, to: &Transaction<'_>) -> rusqlite::Result<()> {
    let owner: Option<String> = from
        .query_row("SELECT owner FROM installation WHERE singleton=1", [], |row| row.get(0))
        .optional()?
        .flatten();
    to.execute(
        "UPDATE installation SET owner=? WHERE singleton=1 AND owner IS NULL",
        [owner],
    )?;
    Ok(())
}
