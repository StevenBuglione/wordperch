use rusqlite::{Connection, OptionalExtension as _, Transaction, params};
use wordperch_accounts_api::local::{NewPassword, OwnProof, Renewed};
use wordperch_crypto::{password, tokens::verifier};
use wordperch_store::{CachedReads as _, Store};

use super::{INVALID, encode, terminate};
use crate::admin_trust::{self, Person, Proof, WRONG};
use crate::{Error, Result, devices, owner, passkeys, secret_token};

#[derive(Clone, Copy)]
pub(super) enum SignedIn<'a> {
    Everywhere,
    Only(&'a [u8; 32]),
    Nowhere,
}

pub(super) struct Replacement<'a> {
    pub password: &'a str,
    pub recovery_code: &'a str,
}

impl Replacement<'_> {
    pub(super) fn save(
        &self,
        tx: &Transaction<'_>,
        principal: &str,
        stays: SignedIn<'_>,
        now: i64,
    ) -> Result<Vec<[u8; 32]>> {
        tx.execute(
            "UPDATE reader_account SET password_hash=?,recovery_verifier=?,changed_at=? WHERE principal_id=?",
            params![self.password, verifier(self.recovery_code).as_slice(), now, principal],
        )?;
        tx.execute("DELETE FROM account_invitation WHERE existing_reader=?", [principal])?;
        match stays {
            SignedIn::Everywhere => Ok(Vec::new()),
            SignedIn::Only(session) => {
                passkeys::remove_all(tx, principal, now)?;
                devices::end_others(tx, principal, session, now)
            }
            SignedIn::Nowhere => {
                passkeys::remove_all(tx, principal, now)?;
                terminate(tx, principal)?;
                Ok(Vec::new())
            }
        }
    }
}

pub fn resettable(db: &Connection, username: Option<&str>) -> Result<Option<String>> {
    if let Some(username) = username {
        return Ok(db
            .query_row_cached(
                "SELECT username FROM reader_account WHERE username=?",
                [username.trim()],
                |r| r.get(0),
            )
            .optional()?);
    }
    Ok(db
        .query_row_cached(
            "SELECT username FROM reader_account
             WHERE (principal_id IN (SELECT principal_id FROM admin_account) AND (SELECT COUNT(*) FROM admin_account)=1)
                OR (NOT EXISTS(SELECT 1 FROM admin_account) AND (SELECT COUNT(*) FROM reader_account)=1)",
            [],
            |r| r.get(0),
        )
        .optional()?)
}

pub fn replace_password(store: &Store, username: &str, password: &str, now: i64) -> Result<String> {
    let encoded = encode(username, password)?;
    let replacement = secret_token()?;
    store.write(|tx| {
        let id: String = tx
            .query_row_cached(
                "SELECT principal_id FROM reader_account WHERE username=?",
                [username],
                |r| r.get(0),
            )
            .optional()?
            .ok_or(Error::Failure(INVALID))?;
        Replacement {
            password: &encoded,
            recovery_code: &replacement,
        }
        .save(tx, &id, SignedIn::Everywhere, now)?;
        owner::audit(tx, "account-password-replaced", now)?;
        Ok(replacement)
    })
}

struct Kept {
    username: String,
    encoded: String,
}

fn kept(db: &Connection, principal: &str) -> Result<Kept> {
    db.query_row_cached(
        "SELECT username,password_hash FROM reader_account WHERE principal_id=?",
        [principal],
        |row| {
            Ok(Kept {
                username: row.get(0)?,
                encoded: row.get(1)?,
            })
        },
    )
    .optional()?
    .ok_or(Error::Failure("admin_needs_password"))
}

pub fn choose_password(store: &Store, request: NewPassword<'_>, now: i64) -> Result<Renewed> {
    let token = Some(request.token);
    let (person, before) = store.read(|db| {
        let person = admin_trust::person(db, token, now)?;
        let before = kept(db, &person.principal)?;
        Ok::<_, Error>((person, before))
    })?;
    let encoded = encode(&before.username, request.password)?;
    let recovery_code = secret_token()?;
    let save = |tx: &Transaction<'_>, person: &Person| {
        let ended = Replacement {
            password: &encoded,
            recovery_code: &recovery_code,
        }
        .save(tx, &person.principal, SignedIn::Only(&person.session), now)?;
        owner::audit(tx, "account-password-changed", now)?;
        Ok(ended)
    };
    let saved = match request.proof {
        OwnProof::TrustedDevice(secret) => {
            admin_trust::checked(store, token, Proof::DeviceSecret(secret), now, |tx, person| {
                save(tx, person)
            })
        }
        OwnProof::Password(current) if current.len() <= 1024 && password::matches(current, Some(&before.encoded)) => {
            store.write(|tx| {
                let still = admin_trust::person(tx, token, now)?;
                if still.principal != person.principal || kept(tx, &still.principal)?.encoded != before.encoded {
                    return Err(WRONG);
                }
                save(tx, &still)
            })
        }
        OwnProof::Password(_) => Err(WRONG),
    };
    if matches!(saved, Err(Error::Failure("admin_proof_rejected"))) {
        store.write(|tx| owner::audit(tx, "account-password-refused", now))?;
    }
    Ok(Renewed {
        principal: person.principal,
        ended: saved?,
        recovery_code,
    })
}
