use rusqlite::types::Value;
use rusqlite::{Connection, OptionalExtension as _, Transaction, params};

const ONLY_WHILE_STILL_THERE: [(&str, &str); 5] = [
    ("reader_account", "principal_id"),
    ("account_invitation", "verifier"),
    ("reader_invitation", "token_verifier"),
    ("reader_passkey", "credential_id"),
    ("reader_sign_in_email", "email"),
];

pub(super) fn keep(from: &Connection, to: &Transaction<'_>) -> rusqlite::Result<()> {
    close_removed_readers(from, to)?;
    for (table, key) in ONLY_WHILE_STILL_THERE {
        drop_what_is_gone(from, to, table, key)?;
    }
    drop_unlinked_sign_ins(from, to)?;
    keep_passwords(from, to)
}

fn has(db: &Connection, table: &str) -> rusqlite::Result<bool> {
    super::passwords::has_table(db, table)
}

fn close_removed_readers(from: &Connection, to: &Transaction<'_>) -> rusqlite::Result<()> {
    let mut open = from.prepare("SELECT 1 FROM library_reader WHERE id=? AND active=1")?;
    let held: Vec<String> = to
        .prepare("SELECT id FROM library_reader WHERE active=1")?
        .query_map([], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for id in held {
        if !open.exists([&id])? {
            to.execute("UPDATE library_reader SET active=0 WHERE id=?", [&id])?;
            to.execute("DELETE FROM reader_session WHERE reader_id=?", [&id])?;
        }
    }
    Ok(())
}

fn drop_what_is_gone(from: &Connection, to: &Transaction<'_>, table: &str, key: &str) -> rusqlite::Result<()> {
    if !has(from, table)? || !has(to, table)? {
        return Ok(());
    }
    let mut there = from.prepare(&format!("SELECT 1 FROM {table} WHERE {key}=?"))?;
    let held: Vec<Value> = to
        .prepare(&format!("SELECT {key} FROM {table}"))?
        .query_map([], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for value in held {
        if !there.exists([&value])? {
            to.execute(&format!("DELETE FROM {table} WHERE {key}=?"), [&value])?;
        }
    }
    Ok(())
}

fn drop_unlinked_sign_ins(from: &Connection, to: &Transaction<'_>) -> rusqlite::Result<()> {
    if !has(from, "reader_oidc_identity")? || !has(to, "reader_oidc_identity")? {
        return Ok(());
    }
    let mut now =
        from.prepare("SELECT role FROM reader_oidc_identity WHERE issuer=? AND subject=? AND principal_id=?")?;
    let held: Vec<(String, String, String)> = to
        .prepare("SELECT issuer,subject,principal_id FROM reader_oidc_identity")?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (issuer, subject, reader) in held {
        let role: Option<String> = now
            .query_row(params![issuer, subject, reader], |row| row.get(0))
            .optional()?;
        match role {
            Some(role) => to.execute(
                "UPDATE reader_oidc_identity SET role=? WHERE issuer=? AND subject=?",
                params![role, issuer, subject],
            )?,
            None => to.execute(
                "DELETE FROM reader_oidc_identity WHERE issuer=? AND subject=?",
                params![issuer, subject],
            )?,
        };
    }
    Ok(())
}

fn keep_passwords(from: &Connection, to: &Transaction<'_>) -> rusqlite::Result<()> {
    if !has(from, "reader_account")? || !has(to, "reader_account")? {
        return Ok(());
    }
    let mut now = from
        .prepare("SELECT password_hash,recovery_verifier,changed_at,legacy_sign_in,principal_id FROM reader_account")?;
    let columns = now.column_count();
    let mut rows = now.query([])?;
    let mut set = to.prepare(
        "UPDATE reader_account SET password_hash=?,recovery_verifier=?,changed_at=?,legacy_sign_in=? WHERE principal_id=?",
    )?;
    while let Some(row) = rows.next()? {
        let values = (0..columns)
            .map(|at| row.get::<_, Value>(at))
            .collect::<rusqlite::Result<Vec<_>>>()?;
        set.execute(rusqlite::params_from_iter(values))?;
    }
    Ok(())
}
