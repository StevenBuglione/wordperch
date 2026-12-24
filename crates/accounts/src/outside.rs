mod service;

use rusqlite::{Connection, OptionalExtension as _, Transaction, params};
use wordperch_store::CachedReads as _;

use crate::local::{self, ways};
use crate::oidc::Identity;
use crate::{Error, Result, identity};
use wordperch_accounts_api::local::Way;
pub use wordperch_accounts_api::outside::{Linking, Opening};

fn linked_reader(db: &Connection, identity: &Identity) -> Result<Option<String>> {
    Ok(db
        .query_row_cached(
            "SELECT principal_id FROM reader_oidc_identity WHERE issuer=? AND subject=?",
            params![identity.issuer, identity.subject],
            |row| row.get(0),
        )
        .optional()?)
}

pub fn link(db: &Transaction<'_>, principal: &str, identity: &Identity, role: &str, now: i64) -> Result<Linking> {
    if !local::enrolled(db, principal)? {
        return Ok(Linking::AccountNeeded);
    }
    if linked_reader(db, identity)?.is_some_and(|holder| holder != principal) {
        return Ok(Linking::InUse);
    }
    db.execute(
        "DELETE FROM reader_oidc_identity WHERE principal_id=? AND issuer=?",
        params![principal, identity.issuer],
    )?;
    db.execute(
        "INSERT INTO reader_oidc_identity(issuer,subject,principal_id,role,linked_at) VALUES(?,?,?,?,?)",
        params![identity.issuer, identity.subject, principal, role, now],
    )?;
    Ok(Linking::Linked)
}

pub fn open(db: &Transaction<'_>, identity: &Identity, role: &str, now: i64) -> Result<Opening> {
    let Some(principal) = linked_reader(db, identity)? else {
        return Ok(Opening::NotLinked);
    };
    if !local::enrolled(db, &principal)? {
        return Ok(Opening::AccountNeeded);
    }
    let mut groups = identity.groups.clone();
    groups.sort_by(|a, b| identity::utf16_order(a, b));
    let groups_json = serde_json::to_string(&groups).map_err(|_| Error::Internal("could not write the groups"))?;
    db.execute(
        "UPDATE reader_oidc_identity SET role=?,signed_in_at=?,groups=? WHERE issuer=? AND subject=?",
        params![role, now, groups_json, identity.issuer, identity.subject],
    )?;
    identity::apply_groups(db, &principal, &identity.groups, now)?;
    let token = local::open_session(db, &principal, now)?;
    Ok(Opening::Opened { principal, token })
}

pub fn link_of(db: &Connection, principal: &str, issuer: &str) -> Result<Option<(i64, Option<i64>)>> {
    Ok(db
        .query_row_cached(
            "SELECT linked_at,signed_in_at FROM reader_oidc_identity WHERE principal_id=? AND issuer=?",
            params![principal, issuer],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?)
}

pub fn unlink(db: &Transaction<'_>, principal: &str) -> Result<()> {
    ways::may_remove(db, principal, Way::Outside)?;
    db.execute("DELETE FROM reader_oidc_identity WHERE principal_id=?", [principal])?;
    Ok(())
}
