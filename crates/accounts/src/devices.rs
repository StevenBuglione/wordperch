mod agent;
mod service;

use rusqlite::{Connection, OptionalExtension as _, Row, Transaction, params};
use wordperch_core::utf16;
use wordperch_crypto::tokens::verifier;
use wordperch_store::CachedReads as _;

pub use agent::describe;
pub use wordperch_accounts_api::devices::{
    ACTIVE_SECONDS, Agent, Arrival, Described, Kind, NAME_UNITS, Session, SignedIn,
};

use crate::{Error, Result, reader, token_shaped};

const NOT_FOUND: Error = Error::Failure("device_not_found");

fn named(name: &str) -> Option<String> {
    let name = utf16::trim(name);
    let fits =
        !name.is_empty() && utf16::utf16_len(name) <= NAME_UNITS && !name.chars().any(|c| c.is_control() || unseen(c));
    fits.then(|| name.to_owned())
}

const fn unseen(c: char) -> bool {
    matches!(c, '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}')
}

pub fn arrived(
    tx: &Transaction<'_>,
    token: &str,
    replaced: &[[u8; 32]],
    described: &Described,
    now: i64,
) -> Result<Option<Arrival>> {
    if !token_shaped(token) {
        return Ok(None);
    }
    let session = verifier(token);
    let Some(principal) = reader::session_principal(tx, &session, now)? else {
        return Ok(None);
    };
    tx.execute(
        "UPDATE session_device SET kind=?,reported_name=?,signed_in_at=?,last_active_at=? WHERE verifier=?",
        params![described.kind.as_str(), described.name, now, now, session.as_slice()],
    )?;
    for old in replaced.iter().filter(|old| **old != session) {
        tx.execute(
            "UPDATE session_device SET chosen_name=COALESCE(chosen_name,(SELECT d.chosen_name FROM session_device d
             JOIN reader_session s ON s.verifier=d.verifier WHERE d.verifier=?1 AND s.reader_id=?2)) WHERE verifier=?3",
            params![old.as_slice(), principal, session.as_slice()],
        )?;
        tx.execute(
            "DELETE FROM reader_session WHERE verifier=? AND reader_id=?",
            params![old.as_slice(), principal],
        )?;
    }
    let others = tx.query_row_cached(
        "SELECT EXISTS(SELECT 1 FROM reader_session WHERE reader_id=? AND verifier<>? AND expiry>?)",
        params![principal, session.as_slice(), now],
        |row| row.get(0),
    )?;
    let device = id_of(tx, &session)?.ok_or(NOT_FOUND)?;
    Ok(Some(Arrival {
        principal,
        device,
        described: described.clone(),
        others,
    }))
}

pub fn due(db: &Connection, token: &str, television: bool, now: i64) -> Result<bool> {
    let sql = if television {
        "SELECT last_active_at FROM display_device WHERE verifier=? AND expires_at>?"
    } else {
        "SELECT d.last_active_at FROM session_device d JOIN reader_session s ON s.verifier=d.verifier
         WHERE d.verifier=? AND s.expiry>?"
    };
    let last: Option<Option<i64>> = db
        .query_row_cached(sql, params![verifier(token).as_slice(), now], |row| row.get(0))
        .optional()?;
    Ok(last.is_some_and(|last| last.is_none_or(|at| now - at >= ACTIVE_SECONDS)))
}

pub fn active(tx: &Transaction<'_>, token: &str, television: bool, described: &Described, now: i64) -> Result<()> {
    let session = verifier(token);
    if television {
        tx.execute(
            "UPDATE display_device SET last_active_at=? WHERE verifier=?",
            params![now, session.as_slice()],
        )?;
    } else if described.kind == Kind::Unknown {
        tx.execute(
            "UPDATE session_device SET last_active_at=? WHERE verifier=?",
            params![now, session.as_slice()],
        )?;
    } else {
        tx.execute(
            "UPDATE session_device SET last_active_at=?,kind=?,reported_name=COALESCE(?,reported_name) WHERE verifier=?",
            params![now, described.kind.as_str(), described.name, session.as_slice()],
        )?;
    }
    Ok(())
}

fn signed_in(row: &Row<'_>, current: Option<&[u8; 32]>) -> rusqlite::Result<SignedIn> {
    let session: Vec<u8> = row.get(5)?;
    Ok(SignedIn {
        id: row.get(0)?,
        name: row.get(1)?,
        kind: Kind::of(&row.get::<_, String>(2)?),
        signed_in_at: row.get(3)?,
        last_active_at: row.get(4)?,
        current: current.is_some_and(|c| c.as_slice() == session),
    })
}

pub fn list(db: &Connection, principal: &str, current: Option<&[u8; 32]>, now: i64) -> Result<Vec<SignedIn>> {
    let mut query = db.prepare_cached(
        "SELECT d.id,COALESCE(d.chosen_name,d.reported_name) AS name,d.kind,d.signed_in_at,d.last_active_at AS active,
                d.verifier
         FROM session_device d JOIN reader_session s ON s.verifier=d.verifier WHERE s.reader_id=?1 AND s.expiry>?2
         UNION ALL
         SELECT id,name,'tv',NULL,last_active_at,verifier FROM display_device WHERE principal_id=?1 AND expires_at>?2
         AND (last_active_at IS NOT NULL OR id NOT IN (SELECT id FROM display_pairing))
         ORDER BY active DESC,name,id",
    )?;
    let rows = query.query_map(params![principal, now], |row| signed_in(row, current))?;
    let mut found = rows.collect::<rusqlite::Result<Vec<_>>>()?;
    found.sort_by_key(|device| !device.current);
    Ok(found)
}

pub fn id_of(db: &Connection, session: &[u8; 32]) -> Result<Option<String>> {
    Ok(db
        .query_row_cached(
            "SELECT id FROM session_device WHERE verifier=?1 UNION ALL SELECT id FROM display_device WHERE verifier=?1",
            [session.as_slice()],
            |row| row.get(0),
        )
        .optional()?)
}

pub fn name_of(db: &Connection, session: &[u8; 32]) -> Result<Option<String>> {
    Ok(db
        .query_row_cached(
            "SELECT COALESCE(chosen_name,reported_name) FROM session_device WHERE verifier=?",
            [session.as_slice()],
            |row| row.get(0),
        )
        .optional()?
        .flatten())
}

pub fn session_of(db: &Connection, principal: &str, id: &str, now: i64) -> Result<Option<[u8; 32]>> {
    Ok(db
        .query_row_cached(
            "SELECT d.verifier FROM session_device d JOIN reader_session s ON s.verifier=d.verifier
             WHERE d.id=? AND s.reader_id=? AND s.expiry>?",
            params![id, principal, now],
            |row| row.get(0),
        )
        .optional()?)
}

pub fn rename(tx: &Transaction<'_>, principal: &str, id: &str, name: &str, now: i64) -> Result<()> {
    let name = named(name).ok_or(Error::Failure("invalid_device_name"))?;
    let changed = if let Some(session) = session_of(tx, principal, id, now)? {
        tx.execute(
            "UPDATE session_device SET chosen_name=? WHERE verifier=?",
            params![name, session.as_slice()],
        )?
    } else {
        tx.execute(
            "UPDATE display_device SET name=? WHERE id=? AND principal_id=? AND expires_at>?",
            params![name, id, principal, now],
        )?
    };
    if changed == 1 { Ok(()) } else { Err(NOT_FOUND) }
}

pub(crate) fn sign_out_remotely(tx: &Transaction<'_>, session: &[u8; 32], now: i64) -> Result<()> {
    tx.execute(
        "DELETE FROM signed_out_session WHERE ended_at<?",
        [now - reader::COOKIE_SECONDS],
    )?;
    tx.execute(
        "INSERT INTO signed_out_session(verifier,ended_at) VALUES(?,?) ON CONFLICT(verifier) DO NOTHING",
        params![session.as_slice(), now],
    )?;
    tx.execute("DELETE FROM reader_session WHERE verifier=?", [session.as_slice()])?;
    Ok(())
}

pub fn end(tx: &Transaction<'_>, principal: &str, id: &str, now: i64) -> Result<Option<[u8; 32]>> {
    if let Some(session) = session_of(tx, principal, id, now)? {
        sign_out_remotely(tx, &session, now)?;
        return Ok(Some(session));
    }
    match crate::display::revoke(tx, principal, id) {
        Ok(()) => Ok(None),
        Err(Error::Failure(_)) => Err(NOT_FOUND),
        Err(e) => Err(e),
    }
}

pub fn end_others(tx: &Transaction<'_>, principal: &str, keep: &[u8; 32], now: i64) -> Result<Vec<[u8; 32]>> {
    let others = tx
        .prepare_cached("SELECT verifier FROM reader_session WHERE reader_id=? AND verifier<>?")?
        .query_map(params![principal, keep.as_slice()], |row| row.get(0))?
        .collect::<rusqlite::Result<Vec<[u8; 32]>>>()?;
    for session in &others {
        sign_out_remotely(tx, session, now)?;
    }
    tx.execute("DELETE FROM display_pairing WHERE principal_id=?", [principal])?;
    tx.execute("DELETE FROM display_device WHERE principal_id=?", [principal])?;
    Ok(others)
}

pub fn session(db: &Connection, token: &str, now: i64) -> Result<Session> {
    if !token_shaped(token) {
        return Ok(Session::SignedOut);
    }
    let digest = verifier(token);
    if reader::session_principal(db, &digest, now)?.is_some() {
        return Ok(Session::SignedIn);
    }
    let ended = db.query_row_cached(
        "SELECT EXISTS(SELECT 1 FROM signed_out_session WHERE verifier=?)",
        [digest.as_slice()],
        |row| row.get(0),
    )?;
    Ok(if ended {
        Session::SignedOutRemotely
    } else {
        Session::SignedOut
    })
}
