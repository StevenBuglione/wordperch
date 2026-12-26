mod service;

use std::collections::HashMap;
use wordperch_store::CachedReads as _;

use rusqlite::{Connection, OptionalExtension as _, params};
use wordperch_core::utf16;

use crate::{Error, Result};
pub use wordperch_accounts_api::reading_apps::{Created, Download, List, Password};
use wordperch_accounts_api::reading_apps::{Fetch, Login};

const ALPHABET: &[u8] = b"abcdefghjkmnpqrstuvwxyz23456789";
const MAX_ACTIVE: i64 = 20;
const RECENT: i64 = 10;

fn draw(count: usize) -> Result<String> {
    let mut out = String::with_capacity(count);
    while out.len() < count {
        let mut byte = [0_u8; 1];
        getrandom::fill(&mut byte).map_err(|e| Error::Random(e.to_string()))?;
        let [drawn] = byte;
        if drawn < 248
            && let Some(&letter) = ALPHABET.get(usize::from(drawn % 31))
        {
            out.push(char::from(letter));
        }
    }
    Ok(out)
}

pub fn create(db: &Connection, principal: &str, label: &str, now: i64) -> Result<Created> {
    let name = utf16::trim(label);
    if name.is_empty() || utf16::utf16_len(name) > 60 || name.chars().any(utf16::is_iso_control) {
        return Err(Error::Failure("invalid_reading_app"));
    }
    let active: i64 = db.query_row_cached(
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

pub fn list(db: &Connection, principal: &str) -> Result<List> {
    let mut recent: HashMap<String, Vec<Download>> = HashMap::new();
    let mut statement = db.prepare_cached(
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
        .prepare_cached(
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

pub fn revoke(db: &Connection, principal: &str, id: &str, now: i64) -> Result<()> {
    let changed = db.execute(
        "UPDATE reading_app_password SET revoked_at=? WHERE id=? AND principal_id=? AND revoked_at IS NULL",
        params![now, id, principal],
    )?;
    if changed == 0 {
        let known = db
            .query_row_cached(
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

pub fn password(db: &Connection, login: &str, now: i64) -> Result<Option<Login>> {
    let found = db
        .query_row_cached(
            "SELECT id, principal_id, verifier, last_used_at FROM reading_app_password
             WHERE login=? AND revoked_at IS NULL",
            [login],
            |r| {
                Ok(Login {
                    id: r.get(0)?,
                    principal: r.get(1)?,
                    verifier: r.get(2)?,
                    last_used_at: r.get(3)?,
                })
            },
        )
        .optional()?;
    Ok(match found {
        Some(login) if !crate::upstream::sources_of(db, &login.principal, now)?.is_empty() => Some(login),
        Some(_) | None => None,
    })
}

pub fn used(db: &Connection, password: &str, now: i64) -> Result<()> {
    db.execute(
        "UPDATE reading_app_password SET last_used_at=? WHERE id=?",
        params![now, password],
    )?;
    Ok(())
}

pub fn downloaded(db: &Connection, fetch: &Fetch<'_>, now: i64) -> Result<()> {
    db.execute(
        "INSERT INTO reading_app_download(principal_id,password_id,book_id,title,downloaded_at) VALUES(?,?,?,?,?)",
        params![fetch.principal, fetch.password, fetch.book, fetch.title, now],
    )?;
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
