mod service;

use rusqlite::{Connection, OptionalExtension as _, Transaction, params};
use wordperch_store::CachedReads as _;

use crate::Result;
pub use wordperch_accounts_api::owner_readers::{Counts, Credential, Device, Reader, Readers};

pub fn active_source(db: &Connection) -> Result<Option<(String, String)>> {
    Ok(db
        .query_row_cached(
            "SELECT c.id,c.base_url FROM library_connection c JOIN library_active_source a ON a.connection_id=c.id
             WHERE a.singleton=1",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?)
}

pub fn counts(db: &Connection, now: i64) -> Result<Counts> {
    let source = active_source(db)?;
    let readers = db.query_row_cached(
        "SELECT count(*) FROM library_reader WHERE (connection_id=? AND active=1)
         OR id IN (SELECT principal_id FROM reader_account)",
        [source.as_ref().map(|s| &s.0)],
        |row| row.get(0),
    )?;
    let devices = db.query_row_cached("SELECT count(*) FROM display_device WHERE expires_at>?", [now], |row| {
        row.get(0)
    })?;
    let total: Option<String> = db
        .query_row_cached(
            "SELECT value FROM server_setting WHERE name='catalog_total'",
            [],
            |row| row.get(0),
        )
        .optional()?;
    let books = total.and_then(|text| wordperch_core::java::number::to_int_or_null(&text));
    Ok(Counts {
        origin: source.map(|(_, origin)| origin),
        books,
        readers,
        devices,
    })
}

pub fn list(db: &Connection, now: i64) -> Result<Readers> {
    let source = active_source(db)?.map(|s| s.0);
    let mut devices: Vec<(String, Device)> = Vec::new();
    let mut query = db.prepare_cached(
        "SELECT id,principal_id,name,expires_at FROM display_device WHERE expires_at>? ORDER BY name",
    )?;
    let mut rows = query.query([now])?;
    while let Some(row) = rows.next()? {
        devices.push((
            row.get(1)?,
            Device {
                id: row.get(0)?,
                name: row.get(2)?,
                expires_at: row.get(3)?,
            },
        ));
    }
    let credentials = credentials(db, now)?;
    let mut query = db.prepare_cached(
        "SELECT r.id,r.name,(r.active OR r.id IN (SELECT principal_id FROM reader_account)),
           EXISTS(SELECT 1 FROM reader_session s WHERE s.reader_id=r.id AND s.expiry>?),
           EXISTS(SELECT 1 FROM reader_oidc_identity o WHERE o.principal_id=r.id),
           EXISTS(SELECT 1 FROM reader_account p WHERE p.principal_id=r.id)
         FROM library_reader r WHERE r.connection_id=? OR r.id IN (SELECT principal_id FROM reader_account) ORDER BY r.active DESC, lower(r.name)",
    )?;
    let mut rows = query.query(params![now, source])?;
    let mut readers = Vec::new();
    while let Some(row) = rows.next()? {
        let id: String = row.get(0)?;
        readers.push(Reader {
            name: row.get(1)?,
            active: row.get::<_, i64>(2)? == 1,
            signed_in: row.get::<_, i64>(3)? == 1,
            devices: devices
                .iter()
                .filter(|(owner, _)| *owner == id)
                .map(|(_, device)| device.clone())
                .collect(),
            oidc_linked: row.get::<_, i64>(4)? == 1,
            word_perch_account: row.get(5)?,
            credentials: credentials
                .iter()
                .filter(|(owner, _)| *owner == id)
                .map(|(_, credential)| credential.clone())
                .collect(),
            id,
        });
    }
    Ok(Readers { readers })
}

fn credentials(db: &Connection, now: i64) -> Result<Vec<(String, Credential)>> {
    let mut query = db.prepare_cached(
        "SELECT principal_id,kind,provider,state,expires_at,updated_at FROM reader_credential ORDER BY kind,provider",
    )?;
    let mut rows = query.query([])?;
    let mut out = Vec::new();
    while let Some(row) = rows.next()? {
        let expired = row.get::<_, Option<i64>>(4)?.is_some_and(|at| at <= now);
        out.push((
            row.get(0)?,
            Credential {
                kind: row.get(1)?,
                provider: row.get(2)?,
                state: if expired { "expired".into() } else { row.get(3)? },
                updated_at: row.get(5)?,
            },
        ));
    }
    Ok(out)
}

pub fn name(db: &Connection, id: &str) -> Result<Option<String>> {
    let source = active_source(db)?.map(|s| s.0);
    Ok(db
        .query_row_cached(
            "SELECT name FROM library_reader WHERE id=? AND (connection_id=? OR id IN (SELECT principal_id FROM reader_account))",
            params![id, source],
            |row| row.get(0),
        )
        .optional()?)
}

pub fn oidc_linked(db: &Connection, id: &str) -> Result<bool> {
    Ok(db
        .query_row_cached("SELECT 1 FROM reader_oidc_identity WHERE principal_id=?", [id], |_| {
            Ok(())
        })
        .optional()?
        .is_some())
}

pub fn last_groups(db: &Connection, id: &str) -> Result<Vec<String>> {
    let text: Option<String> = db
        .query_row_cached(
            "SELECT groups FROM reader_oidc_identity WHERE principal_id=? AND groups IS NOT NULL ORDER BY signed_in_at DESC LIMIT 1",
            [id],
            |row| row.get(0),
        )
        .optional()?;
    let named: Vec<String> = text.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let mut groups: Vec<String> = Vec::with_capacity(named.len());
    for group in named {
        if !groups.contains(&group) {
            groups.push(group);
        }
    }
    Ok(groups)
}

pub fn sign_in_email(db: &Connection, id: &str) -> Result<Option<String>> {
    Ok(db
        .query_row_cached(
            "SELECT email FROM reader_sign_in_email WHERE principal_id=?",
            [id],
            |row| row.get(0),
        )
        .optional()?)
}

pub fn set_sign_in_email(tx: &Transaction<'_>, id: &str, email: Option<&str>, now: i64) -> Result<bool> {
    let Some(email) = email else {
        tx.execute("DELETE FROM reader_sign_in_email WHERE principal_id=?", [id])?;
        return Ok(true);
    };
    if crate::identity::reader_for_email(tx, email)?.is_some_and(|other| other != id) {
        return Ok(false);
    }
    tx.execute(
        "INSERT INTO reader_sign_in_email VALUES(?,?,?) ON CONFLICT(principal_id) DO UPDATE SET email=excluded.email,set_at=excluded.set_at",
        params![id, email, now],
    )?;
    Ok(true)
}
