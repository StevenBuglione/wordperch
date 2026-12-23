use rusqlite::{OptionalExtension as _, Transaction, params};
use wordperch_permissions_api::Role;
use wordperch_store::CachedReads as _;

use super::{admin, is_admin, withdraw};
use crate::{Error, Result, owner};

const SIGNS_IN: &str = "(r.active=1 OR EXISTS(SELECT 1 FROM reader_account p WHERE p.principal_id=r.id))";

pub fn change_role(tx: &Transaction<'_>, principal: &str, role: Role, now: i64) -> Result<()> {
    let signs_in: bool = tx
        .query_row_cached(
            &format!("SELECT {SIGNS_IN} FROM library_reader r WHERE r.id=?"),
            [principal],
            |row| row.get(0),
        )
        .optional()?
        .ok_or(Error::Failure("provider_reader_not_found"))?;
    match (role, is_admin(tx, principal)?) {
        (Role::Admin, true) | (Role::Reader, false) => Ok(()),
        (Role::Admin, false) if !signs_in => Err(Error::Failure("role_needs_sign_in")),
        (Role::Admin, false) => {
            tx.execute(
                "INSERT INTO admin_account(principal_id,linked_at) VALUES(?,?)",
                params![principal, now],
            )?;
            withdraw(tx)?;
            owner::audit(tx, "admin-role-given", now)
        }
        (Role::Reader, true) => {
            let others: bool = tx.query_row_cached(
                &format!(
                    "SELECT EXISTS(SELECT 1 FROM admin_account a JOIN library_reader r ON r.id=a.principal_id
                     WHERE a.principal_id<>? AND {SIGNS_IN})"
                ),
                [principal],
                |row| row.get(0),
            )?;
            if !others {
                return Err(Error::Failure("last_admin"));
            }
            tx.execute("DELETE FROM admin_account WHERE principal_id=?", [principal])?;
            owner::audit(tx, "admin-role-taken", now)
        }
    }
}

pub fn step_down(tx: &Transaction<'_>, token: Option<&str>, now: i64) -> Result<()> {
    let person = admin(tx, token, now)?;
    change_role(tx, &person.principal, Role::Reader, now)
}
