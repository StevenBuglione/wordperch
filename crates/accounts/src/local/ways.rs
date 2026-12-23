use rusqlite::{Connection, OptionalExtension as _, Transaction, params};
use wordperch_accounts_api::local::Way;
use wordperch_crypto::tokens::verifier;
use wordperch_store::CachedReads as _;

use crate::{Error, Result, passkeys};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Ways {
    password: bool,
    passkey: bool,
    outside: bool,
}

impl Ways {
    pub(crate) fn of(db: &Connection, principal: &str) -> Result<Option<Self>> {
        Ok(db
            .query_row_cached(
                "SELECT length(p.password_hash)>0,
                    EXISTS(SELECT 1 FROM reader_passkey k WHERE k.principal_id=p.principal_id),
                    EXISTS(SELECT 1 FROM reader_oidc_identity o WHERE o.principal_id=p.principal_id)
                 FROM reader_account p WHERE p.principal_id=?",
                [principal],
                |row| {
                    Ok(Self {
                        password: row.get(0)?,
                        passkey: row.get(1)?,
                        outside: row.get(2)?,
                    })
                },
            )
            .optional()?)
    }

    pub(crate) const fn opens_without(self, way: Way) -> bool {
        match way {
            Way::Passkey => self.password || self.outside,
            Way::Outside => self.password || self.passkey,
        }
    }
}

pub(crate) fn may_remove(db: &Connection, principal: &str, way: Way) -> Result<()> {
    match Ways::of(db, principal)? {
        Some(ways) if !ways.opens_without(way) => Err(Error::Failure("last_sign_in_method")),
        _ => Ok(()),
    }
}

pub(crate) fn password(db: &Connection, principal: &str) -> Result<Option<String>> {
    Ok(db
        .query_row_cached(
            "SELECT password_hash FROM reader_account WHERE principal_id=?",
            [principal],
            |row| row.get(0),
        )
        .optional()?)
}

pub(crate) struct Renewed<'a> {
    pub password: &'a str,
    pub recovery_code: &'a str,
}

pub(crate) fn renew(tx: &Transaction<'_>, principal: &str, renewed: &Renewed<'_>, now: i64) -> Result<()> {
    tx.execute(
        "UPDATE reader_account SET password_hash=?,recovery_verifier=?,changed_at=? WHERE principal_id=?",
        params![
            renewed.password,
            verifier(renewed.recovery_code).as_slice(),
            now,
            principal
        ],
    )?;
    passkeys::remove_all(tx, principal, now)?;
    super::terminate(tx, principal)
}

#[cfg(test)]
mod tests {
    use super::{Way, Ways};

    #[test]
    fn a_way_in_can_be_removed_while_another_still_opens_the_account() {
        let ways = |password, passkey, outside| Ways {
            password,
            passkey,
            outside,
        };
        assert!(ways(true, true, true).opens_without(Way::Outside));
        assert!(ways(true, false, true).opens_without(Way::Outside));
        assert!(ways(false, true, true).opens_without(Way::Outside));
        assert!(!ways(false, false, true).opens_without(Way::Outside));
        assert!(ways(false, true, true).opens_without(Way::Passkey));
        assert!(!ways(false, true, false).opens_without(Way::Passkey));
    }
}
