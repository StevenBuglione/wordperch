use rusqlite::{Connection, OptionalExtension as _, Transaction, params};
use wordperch_accounts_api::display::{Lent, SESSION_SECONDS, Turn};
use wordperch_crypto::tokens::verifier;
use wordperch_store::CachedReads as _;

use super::{failure, lent};
use crate::{Result, secret_token};

const DAY: i64 = 86_400;

fn nobodys() -> Result<[u8; 32]> {
    Ok(verifier(&secret_token()?))
}

pub fn take(tx: &Transaction<'_>, token: &str, now: i64) -> Result<Turn> {
    let digest = verifier(token);
    let turn = tx
        .query_row_cached(
            "SELECT d.id,d.principal_id,d.name,r.name,d.resting IS NULL,d.ask_first FROM display_device d
             JOIN library_reader r ON r.id=d.principal_id WHERE (d.verifier=?1 OR d.resting=?1) AND d.expires_at>?2",
            params![digest.as_slice(), now],
            |row| {
                Ok(Turn {
                    id: row.get(0)?,
                    principal: row.get(1)?,
                    name: row.get(2)?,
                    reader: row.get(3)?,
                    open: row.get(4)?,
                    ask_first: row.get(5)?,
                })
            },
        )
        .optional()?
        .ok_or(failure("sign_in_required"))?;
    tx.execute(
        "UPDATE display_device SET expires_at=?1 WHERE id=?2 AND expires_at<?1-?3
         AND NOT EXISTS (SELECT 1 FROM oidc_sign_in_display WHERE device_id=display_device.id)",
        params![now + SESSION_SECONDS, turn.id, DAY],
    )?;
    Ok(turn)
}

pub fn leave(tx: &Transaction<'_>, token: &str) -> Result<Option<(String, String)>> {
    let digest = verifier(token);
    let found: Option<(String, String)> = tx
        .query_row_cached(
            "SELECT principal_id,id FROM display_device WHERE verifier=?1 OR resting=?1",
            [digest.as_slice()],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    if let Some((_, id)) = &found {
        rest(tx, id)?;
    }
    Ok(found)
}

fn rest(tx: &Transaction<'_>, id: &str) -> Result<()> {
    tx.execute(
        "UPDATE display_device SET resting=verifier,verifier=? WHERE id=? AND ask_first=1 AND resting IS NULL",
        params![nobodys()?.as_slice(), id],
    )?;
    tx.execute("DELETE FROM display_pairing WHERE id=?", [id])?;
    Ok(())
}

pub fn answer(tx: &Transaction<'_>, principal: &str, id: &str, now: i64) -> Result<()> {
    let opened = tx.execute(
        "UPDATE display_device SET verifier=resting,resting=NULL
         WHERE id=? AND principal_id=? AND expires_at>? AND resting IS NOT NULL",
        params![id, principal, now],
    )?;
    if opened == 1 {
        Ok(())
    } else {
        Err(failure("display_not_found"))
    }
}

pub fn ask_first(tx: &Transaction<'_>, principal: &str, id: &str, first: bool, showing: bool, now: i64) -> Result<()> {
    let changed = tx.execute(
        "UPDATE display_device SET ask_first=? WHERE id=? AND principal_id=? AND expires_at>?",
        params![first, id, principal, now],
    )?;
    if changed != 1 {
        return Err(failure("display_not_found"));
    }
    if !first {
        tx.execute(
            "UPDATE display_device SET verifier=resting,resting=NULL WHERE id=? AND resting IS NOT NULL",
            [id],
        )?;
    } else if !showing {
        rest(tx, id)?;
    }
    Ok(())
}

pub fn asking_first(db: &Connection, principal: &str) -> Result<Vec<String>> {
    Ok(db
        .prepare_cached("SELECT id FROM display_device WHERE principal_id=? AND ask_first=1")?
        .query_map([principal], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}

pub(super) fn expect(tx: &Transaction<'_>, principal: &str, pairing: &str, ask_first: bool, ai: Lent) -> Result<()> {
    tx.execute(
        "INSERT INTO display_device(id,principal_id,name,verifier,expires_at,ask_first,own_ai)
         SELECT id,?1,name,?2,expires_at,?3,?4 FROM display_pairing WHERE id=?5",
        params![principal, nobodys()?.as_slice(), ask_first, lent::number(ai), pairing],
    )?;
    Ok(())
}
