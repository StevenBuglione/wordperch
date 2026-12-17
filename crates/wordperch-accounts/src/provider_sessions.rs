//! The sessions each identity-provider sign-in issued, and how the provider ends them (Kotlin
//! `auth/ProviderSessions.kt`): a back-channel logout ends the sign-ins it names, a refused refresh-token grant ends
//! one, and a sign-in the provider hasn't confirmed within the confirmed window ends on its own.
//!
//! These are the database steps; the round that asks the provider in between runs in exactly one process (Rust while
//! it answers the sign-in routes, with `WORDPERCH_KOTLIN_OFF=provider-sessions` passed to Kotlin).

use rusqlite::{Connection, Transaction, params};
use wordperch_crypto::tokens::verifier;

use crate::Result;
use crate::oidc::{Identity, Logout};

/// Records a sign-in that just issued `reader_token` and/or `owner_token`, and caps them to the confirmed window.
/// `sealed` is the refresh token sealed with `aad::oidc_refresh_token(id)`, when there is one and a key to seal it.
#[expect(clippy::too_many_arguments, reason = "the sign-in's columns")]
pub fn record(
    db: &Transaction<'_>,
    id: &str,
    identity: &Identity,
    role: &str,
    principal: Option<&str>,
    reader_token: Option<&str>,
    owner_token: Option<&str>,
    sealed: Option<&[u8]>,
    now: i64,
    confirmed_seconds: i64,
) -> Result<()> {
    let reader = reader_token.map(verifier);
    let owner = owner_token.map(verifier);
    db.execute(
        "INSERT INTO oidc_sign_in(id,issuer,subject,sid,principal_id,role,reader_session,reader_expires_at,owner_session,owner_expires_at,
             refresh_ciphertext,signed_in_at,checked_at)
         VALUES(?,?,?,?,?,?,?,(SELECT expiry FROM reader_session WHERE verifier=?),?,(SELECT expiry FROM admin_session WHERE verifier=?),?,?,?)",
        params![
            id,
            identity.issuer,
            identity.subject,
            identity.sid,
            principal,
            role,
            reader.as_ref().map(<[u8; 32]>::as_slice),
            reader.as_ref().map(<[u8; 32]>::as_slice),
            owner.as_ref().map(<[u8; 32]>::as_slice),
            owner.as_ref().map(<[u8; 32]>::as_slice),
            sealed,
            now,
            now
        ],
    )?;
    apply_window(db, confirmed_seconds)
}

/// Ends every sign-in a verified logout token names; a replayed token acts no more. Returns how many ended.
pub fn logout(db: &Transaction<'_>, logout: &Logout, now: i64) -> Result<usize> {
    db.execute("DELETE FROM oidc_logout_token WHERE expires_at<=?", [now])?;
    let fresh = db.execute(
        "INSERT INTO oidc_logout_token VALUES(?,?,?) ON CONFLICT DO NOTHING",
        params![logout.issuer, logout.jti, logout.expires_at],
    )? == 1;
    if !fresh {
        return Ok(0);
    }
    let ids = ids(
        db,
        "SELECT id FROM oidc_sign_in WHERE issuer=?1 AND (?2 IS NULL OR subject=?2) AND (?3 IS NULL OR sid=?3)",
        params![logout.issuer, logout.subject, logout.sid],
    )?;
    end(db, &ids)?;
    Ok(ids.len())
}

/// A sign-in due a check with the provider.
#[derive(Debug, Clone)]
pub struct Due {
    pub id: String,
    pub subject: String,
    pub role: String,
    pub sealed: Vec<u8>,
}

/// The first step of a round: ends sign-ins the provider hasn't confirmed in time, forgets those with nothing left to
/// end, caps what remains, and lists up to `limit` sign-ins due a check, oldest check first.
pub fn due(db: &Transaction<'_>, now: i64, check_seconds: i64, confirmed_seconds: i64, limit: i64) -> Result<Vec<Due>> {
    // Ended before forgetting: a lapsed sign-in's sessions expire at the same moment and must go with it.
    let lapsed = ids(
        db,
        "SELECT id FROM oidc_sign_in WHERE checked_at+?<=?",
        params![confirmed_seconds, now],
    )?;
    end(db, &lapsed)?;
    forget_signed_out(db, now)?;
    apply_window(db, confirmed_seconds)?;
    let mut statement = db.prepare(
        "SELECT id,subject,role,refresh_ciphertext FROM oidc_sign_in
         WHERE refresh_ciphertext IS NOT NULL AND checked_at<=? ORDER BY checked_at LIMIT ?",
    )?;
    let rows = statement.query_map(params![now - check_seconds, limit], |row| {
        Ok(Due {
            id: row.get(0)?,
            subject: row.get(1)?,
            role: row.get(2)?,
            sealed: crate::reader::column_bytes(row.get_ref(3)?),
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// A sign-in whose refresh token can't be opened any more: it ends when the confirmed window runs out.
pub fn unrefreshable(db: &Transaction<'_>, id: &str) -> Result<()> {
    db.execute("UPDATE oidc_sign_in SET refresh_ciphertext=NULL WHERE id=?", [id])?;
    Ok(())
}

/// The provider refused the sign-in, or its account no longer has a role: it ends.
pub fn rejected(db: &Transaction<'_>, id: &str) -> Result<()> {
    end(db, &[id.to_owned()])
}

/// The provider confirmed the sign-in, with the account's `role` now. An account that is no longer an administrator
/// loses only the owner session. `sealed` is a new refresh token, when the provider rotated it.
pub fn confirmed(
    db: &Transaction<'_>,
    id: &str,
    role: &str,
    sealed: Option<&[u8]>,
    now: i64,
    confirmed_seconds: i64,
) -> Result<()> {
    if role != "administrator" {
        db.execute(
            "DELETE FROM admin_session WHERE verifier=(SELECT owner_session FROM oidc_sign_in WHERE id=?)",
            [id],
        )?;
        db.execute(
            "UPDATE oidc_sign_in SET owner_session=NULL,owner_expires_at=NULL WHERE id=?",
            [id],
        )?;
    }
    db.execute(
        "UPDATE oidc_sign_in SET checked_at=?,role=?,refresh_ciphertext=COALESCE(?,refresh_ciphertext) WHERE id=?",
        params![now, role, sealed, id],
    )?;
    db.execute(
        "UPDATE reader_oidc_identity SET role=? WHERE (issuer,subject)=(SELECT issuer,subject FROM oidc_sign_in WHERE id=?)",
        params![role, id],
    )?;
    apply_window(db, confirmed_seconds)
}

/// Each credential lasts until its own expiry or the end of the confirmed window, whichever comes first.
fn apply_window(db: &Connection, window: i64) -> Result<()> {
    db.execute(
        "UPDATE reader_session SET expiry=(SELECT MIN(s.reader_expires_at,s.checked_at+?) FROM oidc_sign_in s WHERE s.reader_session=reader_session.verifier)
         WHERE verifier IN (SELECT reader_session FROM oidc_sign_in WHERE reader_session IS NOT NULL AND reader_expires_at IS NOT NULL)",
        [window],
    )?;
    db.execute(
        "UPDATE admin_session SET expiry=(SELECT MIN(s.owner_expires_at,s.checked_at+?) FROM oidc_sign_in s WHERE s.owner_session=admin_session.verifier)
         WHERE verifier IN (SELECT owner_session FROM oidc_sign_in WHERE owner_session IS NOT NULL AND owner_expires_at IS NOT NULL)",
        [window],
    )?;
    db.execute(
        "UPDATE oidc_sign_in_display SET expires_at=(SELECT d.expires_at FROM display_device d WHERE d.id=device_id)
         WHERE expires_at IS NULL AND device_id IN (SELECT id FROM display_device)",
        [],
    )?;
    db.execute(
        "UPDATE display_device SET expires_at=(
             SELECT MIN(x.expires_at,s.checked_at+?) FROM oidc_sign_in_display x JOIN oidc_sign_in s ON s.id=x.sign_in
             WHERE x.device_id=display_device.id)
         WHERE id IN (SELECT device_id FROM oidc_sign_in_display WHERE expires_at IS NOT NULL)",
        [window],
    )?;
    Ok(())
}

/// Sign-ins whose sessions and TVs are all gone need no checking.
fn forget_signed_out(db: &Connection, now: i64) -> Result<()> {
    db.execute(
        "DELETE FROM oidc_sign_in WHERE
             NOT EXISTS (SELECT 1 FROM reader_session r WHERE r.verifier=oidc_sign_in.reader_session AND r.expiry>?1)
             AND NOT EXISTS (SELECT 1 FROM admin_session a WHERE a.verifier=oidc_sign_in.owner_session AND a.expiry>?1)
             AND NOT EXISTS (SELECT 1 FROM oidc_sign_in_display x WHERE x.sign_in=oidc_sign_in.id AND (
                 EXISTS (SELECT 1 FROM display_device d WHERE d.id=x.device_id AND d.expires_at>?1)
                 OR EXISTS (SELECT 1 FROM display_pairing p WHERE p.id=x.device_id AND p.expires_at>?1)))",
        [now],
    )?;
    Ok(())
}

fn ids(db: &Connection, sql: &str, values: impl rusqlite::Params) -> Result<Vec<String>> {
    let mut statement = db.prepare(sql)?;
    let rows = statement.query_map(values, |row| row.get(0))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Ends sign-ins and everything they issued: the reader and owner sessions and TVs paired from them.
pub fn end(db: &Connection, ids: &[String]) -> Result<()> {
    for id in ids {
        for sql in [
            "DELETE FROM reader_session WHERE verifier=(SELECT reader_session FROM oidc_sign_in WHERE id=?)",
            "DELETE FROM admin_session WHERE verifier=(SELECT owner_session FROM oidc_sign_in WHERE id=?)",
            "DELETE FROM display_device WHERE id IN (SELECT device_id FROM oidc_sign_in_display WHERE sign_in=?)",
            "DELETE FROM display_pairing WHERE id IN (SELECT device_id FROM oidc_sign_in_display WHERE sign_in=?)",
            "DELETE FROM oidc_sign_in WHERE id=?",
        ] {
            db.execute(sql, [id])?;
        }
    }
    Ok(())
}
