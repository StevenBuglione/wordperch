//! Passwords a reader makes for other reading apps over OPDS (Kotlin `library/ReadingApps.kt`, #129): a generated
//! login and a random password, shown once and kept only as its SHA-256 digest. Settings lists, makes and revokes
//! them; OPDS checks them.

use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension as _, params};
use serde::Serialize;
use wordperch_domain::kotlin;

use crate::{Error, Result};

/// No 0/o, 1/l or i, so a password read off one screen and typed into another app comes out right.
const ALPHABET: &[u8] = b"abcdefghjkmnpqrstuvwxyz23456789";
/// A reader's passwords in use at once.
const MAX_ACTIVE: i64 = 20;
/// The downloads listed beside each password.
const RECENT: i64 = 10;

/// `ReadingAppDownload`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Download {
    pub book_id: String,
    pub title: String,
    pub downloaded_at: i64,
}

/// `ReadingAppPassword`: every book downloaded with it, and the latest few.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Password {
    pub id: String,
    pub label: String,
    pub login: String,
    pub created_at: i64,
    pub last_used_at: Option<i64>,
    pub revoked_at: Option<i64>,
    pub downloads: i64,
    pub recent: Vec<Download>,
}

/// `ReadingAppList`.
#[derive(Debug, Clone, Serialize)]
pub struct List {
    pub passwords: Vec<Password>,
}

/// `ReadingAppCreated`: `secret` is shown this once and never stored.
#[derive(Debug, Clone, Serialize)]
pub struct Created {
    pub password: Password,
    pub secret: String,
}

/// `count` characters of the alphabet, each uniformly at random (`SecureRandom.nextInt`).
fn draw(count: usize) -> Result<String> {
    let mut out = String::with_capacity(count);
    while out.len() < count {
        let mut byte = [0_u8; 1];
        getrandom::fill(&mut byte).map_err(|e| Error::Random(e.to_string()))?;
        // 248 is the largest multiple of 31 below 256: rejecting the rest keeps every character equally likely.
        if byte[0] < 248 {
            out.push(char::from(ALPHABET[usize::from(byte[0] % 31)]));
        }
    }
    Ok(out)
}

/// `ReadingApps.create`: a new password labelled `label` (trimmed, 1 to 60 characters, no control characters), while
/// the reader has fewer than 20 in use.
pub fn create(db: &Connection, principal: &str, label: &str, now: i64) -> Result<Created> {
    let name = kotlin::trim(label);
    if name.is_empty() || kotlin::utf16_len(name) > 60 || name.chars().any(kotlin::is_iso_control) {
        return Err(Error::Failure("invalid_reading_app"));
    }
    let active: i64 = db.query_row(
        "SELECT COUNT(*) FROM reading_app_password WHERE principal_id=? AND revoked_at IS NULL",
        [principal],
        |r| r.get(0),
    )?;
    if active >= MAX_ACTIVE {
        return Err(Error::Failure("reading_app_limit"));
    }
    let id = crate::uuid()?;
    let login = format!("wp-{}", draw(10)?);
    let secret = (0..5).map(|_| draw(5)).collect::<Result<Vec<_>>>()?.join("-");
    db.execute(
        "INSERT INTO reading_app_password(id,principal_id,label,login,verifier,created_at) VALUES(?,?,?,?,?,?)",
        params![
            id,
            principal,
            name,
            login,
            wordperch_crypto::tokens::verifier(&secret).as_slice(),
            now
        ],
    )?;
    let password = list(db, principal)?
        .passwords
        .into_iter()
        .find(|p| p.id == id)
        .ok_or(Error::Internal(
            "Collection contains no element matching the predicate.",
        ))?;
    Ok(Created { password, secret })
}

/// `ReadingApps.list`: the reader's passwords, those in use first and the newest first, each with its last ten
/// downloads.
pub fn list(db: &Connection, principal: &str) -> Result<List> {
    let mut recent: HashMap<String, Vec<Download>> = HashMap::new();
    let mut statement = db.prepare(
        "SELECT password_id, book_id, title, downloaded_at FROM (
            SELECT d.*, ROW_NUMBER() OVER (PARTITION BY password_id ORDER BY downloaded_at DESC, id DESC) AS n
            FROM reading_app_download d WHERE principal_id=?
        ) WHERE n<=? ORDER BY downloaded_at DESC, id DESC",
    )?;
    let mut rows = statement.query(params![principal, RECENT])?;
    while let Some(row) = rows.next()? {
        recent.entry(row.get(0)?).or_default().push(Download {
            book_id: row.get(1)?,
            title: row.get(2)?,
            downloaded_at: row.get(3)?,
        });
    }
    let passwords = db
        .prepare(
            "SELECT p.id, p.label, p.login, p.created_at, p.last_used_at, p.revoked_at,
                (SELECT COUNT(*) FROM reading_app_download d WHERE d.password_id=p.id)
            FROM reading_app_password p WHERE p.principal_id=?
            ORDER BY p.revoked_at IS NOT NULL, p.created_at DESC, p.id",
        )?
        .query_map([principal], |r| {
            let id: String = r.get(0)?;
            Ok(Password {
                recent: recent.get(&id).cloned().unwrap_or_default(),
                id,
                label: r.get(1)?,
                login: r.get(2)?,
                created_at: r.get(3)?,
                last_used_at: r.get(4)?,
                revoked_at: r.get(5)?,
                downloads: r.get(6)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(List { passwords })
}

/// `ReadingApps.revoke`: one of the reader's own passwords stops working; revoking it again changes nothing.
pub fn revoke(db: &Connection, principal: &str, id: &str, now: i64) -> Result<()> {
    let changed = db.execute(
        "UPDATE reading_app_password SET revoked_at=? WHERE id=? AND principal_id=? AND revoked_at IS NULL",
        params![now, id, principal],
    )?;
    if changed == 0 {
        let known = db
            .query_row(
                "SELECT 1 FROM reading_app_password WHERE id=? AND principal_id=?",
                [id, principal],
                |_| Ok(()),
            )
            .optional()?;
        if known.is_none() {
            return Err(Error::Failure("reading_app_not_found"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draws_come_from_the_alphabet() {
        let drawn = draw(200).unwrap();
        assert_eq!(drawn.len(), 200);
        assert!(drawn.bytes().all(|b| ALPHABET.contains(&b)));
    }
}
