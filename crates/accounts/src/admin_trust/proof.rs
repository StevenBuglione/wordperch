use rusqlite::{OptionalExtension as _, Transaction, params};
use wordperch_accounts_api::passkeys::Confirmed;
use wordperch_crypto::{password, tokens::verifier_matches};
use wordperch_store::{CachedReads as _, Store};

use super::{LOCKED_SECONDS, MAX_FAILURES, NOT_TRUSTED, Person, Proof, trusted_admin};
use crate::{Error, Result, token_shaped};

pub(crate) const WRONG: Error = Error::Failure("admin_proof_rejected");

#[derive(PartialEq)]
struct Known {
    password: Option<String>,
    secret: Option<Vec<u8>>,
}

fn known(tx: &Transaction<'_>, person: &Person) -> Result<Known> {
    let password = tx
        .query_row_cached(
            "SELECT password_hash FROM reader_account WHERE principal_id=?",
            [&person.principal],
            |row| row.get(0),
        )
        .optional()?;
    let secret = tx.query_row_cached(
        "SELECT secret_verifier FROM admin_trusted_device WHERE verifier=?",
        [person.session.as_slice()],
        |row| row.get(0),
    )?;
    Ok(Known { password, secret })
}

fn count_attempt(tx: &Transaction<'_>, person: &Person, now: i64) -> Result<()> {
    let device = person.session.as_slice();
    let (failures, locked_until): (i64, i64) = tx
        .query_row_cached(
            "SELECT failures,locked_until FROM admin_trusted_device WHERE verifier=?",
            [device],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?
        .ok_or(NOT_TRUSTED)?;
    if locked_until > now {
        return Err(Error::Failure("admin_locked"));
    }
    let failures = if failures >= MAX_FAILURES { 1 } else { failures + 1 };
    let locked_until = if failures >= MAX_FAILURES {
        now + LOCKED_SECONDS
    } else {
        0
    };
    tx.execute(
        "UPDATE admin_trusted_device SET failures=?,locked_until=? WHERE verifier=?",
        params![failures, locked_until, device],
    )?;
    Ok(())
}

pub(super) fn fresh(confirmed: &Confirmed, person: &Person) -> bool {
    confirmed.principal == person.principal && confirmed.session == person.session
}

fn holds(proof: Proof<'_>, known: &Known, person: &Person) -> bool {
    match proof {
        Proof::Password(given) => {
            given.len() <= 1024 && known.password.is_some() && password::matches(given, known.password.as_deref())
        }
        Proof::DeviceSecret(given) => {
            token_shaped(given)
                && known
                    .secret
                    .as_deref()
                    .is_some_and(|kept| verifier_matches(given, kept))
        }
        Proof::Passkey(confirmed) => fresh(confirmed, person),
    }
}

pub(crate) fn checked<T>(
    store: &Store,
    token: Option<&str>,
    proof: Proof<'_>,
    now: i64,
    then: impl FnOnce(&Transaction<'_>, &Person) -> Result<T>,
) -> Result<T> {
    let (person, before) = store.write(|tx| {
        let person = trusted_admin(tx, token, now)?;
        count_attempt(tx, &person, now)?;
        let before = known(tx, &person)?;
        Ok::<_, Error>((person, before))
    })?;
    if !holds(proof, &before, &person) {
        return Err(WRONG);
    }
    store.write(|tx| {
        let still = trusted_admin(tx, token, now)?;
        if still.principal != person.principal || known(tx, &still)? != before {
            return Err(WRONG);
        }
        tx.execute(
            "UPDATE admin_trusted_device SET failures=0,locked_until=0 WHERE verifier=?",
            [still.session.as_slice()],
        )?;
        then(tx, &still)
    })
}
