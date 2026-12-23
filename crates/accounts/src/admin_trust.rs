mod appointment;
mod approval;
mod proof;
mod service;

use rusqlite::{Connection, OptionalExtension as _, Transaction, params};
use wordperch_crypto::tokens::verifier;
use wordperch_store::{CachedReads as _, Store};

pub(crate) use appointment::withdraw;
pub use appointment::{Appointment, SignedInPhone, appoint, begin};
pub use approval::{approvers, ask, decide, finish, waiting};
pub(crate) use proof::{WRONG, checked};
pub use wordperch_accounts_api::admin_trust::{
    APPOINTMENT_SECONDS, APPROVAL_SECONDS, Access, Approval, ApprovalState, Decision, LOCKED_SECONDS, MAX_FAILURES,
    NewAdmin, NewAdminGrounds, NewAdminRequest, OPEN_SECONDS, Opened, Proof, REFUSED_SECONDS, Trusted, Waiting,
};

use wordperch_accounts_api::passkeys::Confirmed;

use crate::devices::Kind;
use crate::{Error, Result, local, owner, secret_token, token_shaped};

pub(crate) const NOT_ALLOWED: Error = Error::Failure("permission_denied");
const NOT_TRUSTED: Error = Error::Failure("admin_device_not_trusted");

pub(crate) struct Person {
    pub principal: String,
    pub name: String,
    pub session: [u8; 32],
}

pub(crate) fn person(db: &Connection, token: Option<&str>, now: i64) -> Result<Person> {
    let token = token
        .filter(|t| token_shaped(t))
        .ok_or(Error::Failure("sign_in_required"))?;
    let grant = local::profile(db, Some(token), now)?;
    let kind: Option<String> = db
        .query_row_cached(
            "SELECT kind FROM session_device WHERE verifier=?",
            [grant.digest.as_slice()],
            |row| row.get(0),
        )
        .optional()?;
    if grant.key || grant.display || kind.is_none_or(|k| Kind::of(&k) == Kind::Tv) {
        return Err(NOT_ALLOWED);
    }
    Ok(Person {
        principal: grant.id,
        name: grant.name,
        session: grant.digest,
    })
}

fn is_admin(db: &Connection, principal: &str) -> Result<bool> {
    Ok(db.query_row_cached(
        "SELECT EXISTS(SELECT 1 FROM admin_account WHERE principal_id=?)",
        [principal],
        |row| row.get(0),
    )?)
}

pub(crate) fn not_the_admin(db: &Connection, principal: &str) -> Result<()> {
    if is_admin(db, principal)? {
        Err(Error::Failure("admin_account_protected"))
    } else {
        Ok(())
    }
}

fn is_trusted(db: &Connection, session: &[u8; 32]) -> Result<bool> {
    Ok(db.query_row_cached(
        "SELECT EXISTS(SELECT 1 FROM admin_trusted_device WHERE verifier=?)",
        [session.as_slice()],
        |row| row.get(0),
    )?)
}

pub(crate) fn admin(db: &Connection, token: Option<&str>, now: i64) -> Result<Person> {
    let person = person(db, token, now)?;
    if is_admin(db, &person.principal)? {
        Ok(person)
    } else {
        Err(NOT_ALLOWED)
    }
}

pub(crate) fn trusted_admin(db: &Connection, token: Option<&str>, now: i64) -> Result<Person> {
    let person = admin(db, token, now)?;
    if is_trusted(db, &person.session)? {
        Ok(person)
    } else {
        Err(NOT_TRUSTED)
    }
}

fn others_trusted(db: &Connection, session: &[u8; 32], now: i64) -> Result<bool> {
    Ok(db.query_row_cached(
        "SELECT EXISTS(SELECT 1 FROM admin_trusted_device t JOIN reader_session s ON s.verifier=t.verifier
         WHERE t.verifier<>? AND s.expiry>?)",
        params![session.as_slice(), now],
        |row| row.get(0),
    )?)
}

pub fn access(db: &Connection, token: Option<&str>, now: i64) -> Result<Access> {
    let person = person(db, token, now)?;
    let password = local::enrolled(db, &person.principal)?;
    let passkey = db.query_row_cached(
        "SELECT EXISTS(SELECT 1 FROM reader_passkey WHERE principal_id=?)",
        [&person.principal],
        |row| row.get(0),
    )?;
    if !is_admin(db, &person.principal)? {
        return Ok(Access {
            password,
            passkey,
            appointed_until: appointment::until(db, &person, now)?.filter(|_| !password),
            ..Access::default()
        });
    }
    let secret: Option<bool> = db
        .query_row_cached(
            "SELECT secret_verifier IS NOT NULL FROM admin_trusted_device WHERE verifier=?",
            [person.session.as_slice()],
            |row| row.get(0),
        )
        .optional()?;
    Ok(Access {
        linked: true,
        trusted: secret.is_some(),
        password,
        passkey,
        device_secret: secret == Some(true),
        can_ask: secret.is_none() && others_trusted(db, &person.session, now)?,
        approval: approval::of_session(db, &person.session, now)?,
        appointed_until: None,
    })
}

pub fn account(db: &Connection) -> Result<Option<String>> {
    Ok(db
        .query_row_cached(
            "SELECT r.name FROM admin_account a JOIN library_reader r ON r.id=a.principal_id WHERE a.singleton=1",
            [],
            |row| row.get(0),
        )
        .optional()?)
}

pub fn linked_accounts(db: &Connection) -> Result<Vec<String>> {
    Ok(db
        .prepare_cached("SELECT principal_id FROM admin_account ORDER BY linked_at,principal_id")?
        .query_map([], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}

fn trust(tx: &Transaction<'_>, person: &Person, with_secret: bool, now: i64) -> Result<Option<String>> {
    if !with_secret && !local::enrolled(tx, &person.principal)? {
        return Err(Error::Failure("admin_needs_password"));
    }
    let secret = with_secret.then(secret_token).transpose()?;
    tx.execute(
        "INSERT INTO admin_trusted_device(verifier,secret_verifier,trusted_at) VALUES(?,?,?)
         ON CONFLICT(verifier) DO UPDATE SET secret_verifier=excluded.secret_verifier,failures=0,locked_until=0",
        params![
            person.session.as_slice(),
            secret.as_deref().map(|s| verifier(s).to_vec()),
            now
        ],
    )?;
    owner::audit(tx, "admin-device-trusted", now)?;
    Ok(secret)
}

pub fn confirm_password(store: &Store, token: Option<&str>, password: &str, now: i64) -> Result<Confirmed> {
    let (person, kept) = store.read(|db| {
        let person = person(db, token, now)?;
        let kept: Option<String> = db
            .query_row_cached(
                "SELECT password_hash FROM reader_account WHERE principal_id=?",
                [&person.principal],
                |row| row.get(0),
            )
            .optional()?;
        Ok::<_, Error>((person, kept.ok_or(Error::Failure("admin_needs_password"))?))
    })?;
    if password.len() > 1024 || !wordperch_crypto::password::matches(password, Some(&kept)) {
        return Err(WRONG);
    }
    Ok(Confirmed {
        principal: person.principal,
        session: person.session,
    })
}

pub fn redeemer(db: &Connection, token: Option<&str>, now: i64) -> Result<Option<Confirmed>> {
    let person = match person(db, token, now) {
        Err(Error::Failure(_)) => return Ok(None),
        found => found?,
    };
    let elsewhere: bool = db.query_row_cached(
        "SELECT EXISTS(SELECT 1 FROM admin_account WHERE principal_id<>?)",
        [&person.principal],
        |row| row.get(0),
    )?;
    Ok((!elsewhere).then_some(Confirmed {
        principal: person.principal,
        session: person.session,
    }))
}

pub fn link(
    tx: &Transaction<'_>,
    owner: Option<&str>,
    token: Option<&str>,
    confirmed: &Confirmed,
    with_secret: bool,
    now: i64,
) -> Result<Option<String>> {
    if owner::for_session(tx, owner, now)?.is_none() {
        return Err(Error::Failure("owner_required"));
    }
    let person = person(tx, token, now)?;
    if !proof::fresh(confirmed, &person) {
        return Err(WRONG);
    }
    if !is_admin(tx, &person.principal)? {
        make_admin(tx, &person, now)?;
    }
    trust(tx, &person, with_secret, now)
}

fn make_admin(tx: &Transaction<'_>, person: &Person, now: i64) -> Result<()> {
    let added = tx.execute(
        "INSERT INTO admin_account(singleton,principal_id,linked_at) VALUES(1,?,?) ON CONFLICT DO NOTHING",
        params![person.principal, now],
    )?;
    if added != 1 {
        return Err(Error::Failure("admin_linked_elsewhere"));
    }
    withdraw(tx)?;
    owner::audit(tx, "admin-account-linked", now)
}

pub fn unlink(tx: &Transaction<'_>, now: i64) -> Result<()> {
    if tx.execute("DELETE FROM admin_account", [])? == 1 {
        owner::audit(tx, "admin-account-unlinked", now)?;
    }
    Ok(())
}

pub fn open(store: &Store, token: Option<&str>, proof: Proof<'_>, new_secret: bool, now: i64) -> Result<Opened> {
    checked(store, token, proof, now, |tx, person| {
        let device = person.session.as_slice();
        tx.execute("DELETE FROM admin_session WHERE expiry<=?", [now])?;
        tx.execute(
            "DELETE FROM admin_session WHERE verifier IN (SELECT verifier FROM admin_session_device WHERE device=?)",
            [device],
        )?;
        let session = secret_token()?;
        let opened = verifier(&session);
        tx.execute(
            "INSERT INTO admin_session(verifier,expiry) VALUES(?,?)",
            params![opened.as_slice(), now + OPEN_SECONDS],
        )?;
        tx.execute(
            "INSERT INTO admin_session_device(verifier,device) VALUES(?,?)",
            params![opened.as_slice(), device],
        )?;
        let device_secret = if new_secret && !matches!(proof, Proof::DeviceSecret(_)) {
            let secret = secret_token()?;
            tx.execute(
                "UPDATE admin_trusted_device SET secret_verifier=? WHERE verifier=?",
                params![verifier(&secret).as_slice(), device],
            )?;
            Some(secret)
        } else {
            None
        };
        owner::audit(tx, "admin-opened", now)?;
        Ok(Opened { session, device_secret })
    })
}

pub fn trusted(db: &Connection, token: Option<&str>, now: i64) -> Result<Vec<Trusted>> {
    let current = token.filter(|t| token_shaped(t)).map(verifier);
    let mut query = db.prepare_cached(
        "SELECT d.id,COALESCE(d.chosen_name,d.reported_name),d.kind,t.trusted_at,d.last_active_at,t.verifier
         FROM admin_trusted_device t JOIN session_device d ON d.verifier=t.verifier
         JOIN reader_session s ON s.verifier=t.verifier WHERE s.expiry>? ORDER BY t.trusted_at,d.id",
    )?;
    let rows = query.query_map([now], |row| {
        let session: [u8; 32] = row.get(5)?;
        Ok(Trusted {
            id: row.get(0)?,
            name: row.get(1)?,
            kind: Kind::of(&row.get::<_, String>(2)?),
            trusted_at: row.get(3)?,
            last_active_at: row.get(4)?,
            current: current == Some(session),
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub fn distrust(tx: &Transaction<'_>, id: &str, now: i64) -> Result<()> {
    let removed = tx.execute(
        "DELETE FROM admin_trusted_device WHERE verifier=(SELECT verifier FROM session_device WHERE id=?)",
        [id],
    )?;
    if removed != 1 {
        return Err(Error::Failure("device_not_found"));
    }
    owner::audit(tx, "admin-device-removed", now)
}
