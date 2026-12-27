use rusqlite::{Connection, OptionalExtension as _, Transaction, params};
use wordperch_accounts_api::display::{Lending, Lent};
use wordperch_store::CachedReads as _;

use super::failure;
use crate::Result;

pub(super) const fn number(lent: Lent) -> i64 {
    match lent {
        Lent::Nothing => 0,
        Lent::Everything => 1,
        Lent::Plans => 2,
    }
}

const fn named(number: i64) -> Lent {
    match number {
        1 => Lent::Everything,
        2 => Lent::Plans,
        _ => Lent::Nothing,
    }
}

pub fn pays_by_use(db: &Connection, principal: &str) -> Result<bool> {
    Ok(db.query_row_cached(
        "SELECT EXISTS(SELECT 1 FROM reader_credential WHERE principal_id=? AND kind='intelligence' AND method='api_key')",
        [principal],
        |row| row.get(0),
    )?)
}

pub(super) fn kept(db: &Connection, principal: &str, before: Option<Lent>, wish: Lending) -> Result<Lent> {
    if !wish.on {
        return Ok(Lent::Nothing);
    }
    let by_use = match wish.by_use {
        Some(by_use) => by_use,
        None if before == Some(Lent::Everything) => true,
        None => !pays_by_use(db, principal)?,
    };
    Ok(if by_use { Lent::Everything } else { Lent::Plans })
}

pub fn lend_ai(tx: &Transaction<'_>, principal: &str, id: &str, wish: Lending, now: i64) -> Result<Lent> {
    let lent = kept(tx, principal, lends_ai(tx, id)?, wish)?;
    let changed = tx.execute(
        "UPDATE display_device SET own_ai=? WHERE id=? AND principal_id=? AND expires_at>?",
        params![number(lent), id, principal, now],
    )?;
    if changed == 1 {
        Ok(lent)
    } else {
        Err(failure("display_not_found"))
    }
}

pub(crate) fn only_plans(tx: &Transaction<'_>, principal: &str) -> Result<()> {
    tx.execute(
        "UPDATE display_device SET own_ai=2 WHERE principal_id=? AND own_ai=1",
        [principal],
    )?;
    Ok(())
}

pub fn lends_ai(db: &Connection, id: &str) -> Result<Option<Lent>> {
    let number = db
        .query_row_cached("SELECT own_ai FROM display_device WHERE id=?", [id], |row| row.get(0))
        .optional()?;
    Ok(number.map(named))
}

pub fn lending_ai(db: &Connection, principal: &str) -> Result<Vec<(String, Lent)>> {
    Ok(db
        .prepare_cached("SELECT id,own_ai FROM display_device WHERE principal_id=? AND own_ai<>0")?
        .query_map([principal], |row| Ok((row.get(0)?, named(row.get(1)?))))?
        .collect::<rusqlite::Result<_>>()?)
}
