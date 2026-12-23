use rusqlite::{Connection, OptionalExtension as _, Transaction, params};
use wordperch_accounts_api::admin_trust::{APPOINTMENT_SECONDS, NewAdmin, NewAdminGrounds, NewAdminRequest};
use wordperch_store::{CachedReads as _, Store};

use super::{Person, link, make_admin, person, trust};
use crate::{Error, Result, local, owner, token_shaped};

pub(super) const OURS: &str = "appointed-*";
const NOT_APPOINTED: Error = Error::Failure("admin_not_appointed");

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedInPhone {
    pub id: String,
    pub name: Option<String>,
    pub last_active_at: Option<i64>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Appointment {
    Opened { reader: String, phone: SignedInPhone },
    ChooseReader(Vec<String>),
    ChoosePhone { reader: String, phones: Vec<SignedInPhone> },
    NoOwner,
    NoReader,
    UnknownReader(String),
    UnknownPhone { reader: String, phones: Vec<SignedInPhone> },
    NoPhone(String),
    AlreadyAdmin(String),
    AnotherAdmin(String),
    HasPassword(String),
}

struct Candidate {
    id: String,
    name: String,
}

pub fn appoint(tx: &Transaction<'_>, reader: Option<&str>, phone: Option<&str>, now: i64) -> Result<Appointment> {
    if owner::name(tx)?.is_none() {
        return Ok(Appointment::NoOwner);
    }
    let mut readers = readers(tx)?;
    if readers.is_empty() {
        return Ok(Appointment::NoReader);
    }
    if let Some(wanted) = reader {
        readers.retain(|r| r.id == wanted || r.name.to_lowercase() == wanted.to_lowercase());
        if readers.is_empty() {
            return Ok(Appointment::UnknownReader(wanted.to_owned()));
        }
    }
    let [chosen] = readers.as_slice() else {
        let several = readers.into_iter().map(|r| {
            if reader.is_some() {
                format!("{} ({})", r.id, r.name)
            } else {
                r.name
            }
        });
        return Ok(Appointment::ChooseReader(several.collect()));
    };
    if let Some((id, name)) = linked(tx)? {
        return Ok(if id == chosen.id {
            Appointment::AlreadyAdmin(name)
        } else {
            Appointment::AnotherAdmin(name)
        });
    }
    if local::enrolled(tx, &chosen.id)? {
        return Ok(Appointment::HasPassword(chosen.name.clone()));
    }
    let signed_in = phones(tx, &chosen.id, now)?;
    let found: Vec<_> = match phone {
        None => signed_in.clone(),
        Some(wanted) => signed_in.iter().filter(|p| named(p, wanted)).cloned().collect(),
    };
    let reader = chosen.name.clone();
    match found.as_slice() {
        [] if signed_in.is_empty() => Ok(Appointment::NoPhone(reader)),
        [] => Ok(Appointment::UnknownPhone {
            reader,
            phones: signed_in,
        }),
        [phone] => {
            open(tx, &phone.id, now)?;
            Ok(Appointment::Opened {
                reader,
                phone: phone.clone(),
            })
        }
        _ => Ok(Appointment::ChoosePhone { reader, phones: found }),
    }
}

fn named(phone: &SignedInPhone, wanted: &str) -> bool {
    phone.id == wanted
        || phone
            .name
            .as_ref()
            .is_some_and(|name| name.to_lowercase() == wanted.to_lowercase())
}

fn readers(db: &Connection) -> Result<Vec<Candidate>> {
    Ok(db
        .prepare_cached("SELECT id,name FROM library_reader WHERE active=1 ORDER BY name,id")?
        .query_map([], |row| {
            Ok(Candidate {
                id: row.get(0)?,
                name: row.get(1)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?)
}

fn linked(db: &Connection) -> Result<Option<(String, String)>> {
    Ok(db
        .query_row_cached(
            "SELECT r.id,r.name FROM admin_account a JOIN library_reader r ON r.id=a.principal_id
             ORDER BY a.linked_at,a.principal_id LIMIT 1",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?)
}

fn phones(db: &Connection, reader: &str, now: i64) -> Result<Vec<SignedInPhone>> {
    Ok(db
        .prepare_cached(
            "SELECT d.id,COALESCE(d.chosen_name,d.reported_name),d.last_active_at
             FROM session_device d JOIN reader_session s ON s.verifier=d.verifier
             WHERE s.reader_id=? AND s.expiry>? AND d.kind='phone' ORDER BY d.last_active_at DESC,d.id",
        )?
        .query_map(params![reader, now], |row| {
            Ok(SignedInPhone {
                id: row.get(0)?,
                name: row.get(1)?,
                last_active_at: row.get(2)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?)
}

fn open(tx: &Transaction<'_>, device: &str, now: i64) -> Result<()> {
    withdraw(tx)?;
    tx.execute(
        "DELETE FROM admin_approval WHERE verifier=(SELECT verifier FROM session_device WHERE id=?)",
        [device],
    )?;
    tx.execute(
        "INSERT INTO admin_approval(id,verifier,state,requested_at,expires_at)
         SELECT ?1,verifier,'approved',?2,?3 FROM session_device WHERE id=?4",
        params![
            OURS.replace('*', &crate::uuid()?),
            now,
            now + APPOINTMENT_SECONDS,
            device
        ],
    )?;
    owner::audit(tx, "admin-appointed", now)
}

pub(crate) fn withdraw(tx: &Transaction<'_>) -> Result<()> {
    tx.execute("DELETE FROM admin_approval WHERE id GLOB ?", [OURS])?;
    Ok(())
}

pub(super) fn until(db: &Connection, person: &Person, now: i64) -> Result<Option<i64>> {
    Ok(db
        .query_row_cached(
            "SELECT expires_at FROM admin_approval WHERE verifier=? AND id GLOB ? AND expires_at>?
             AND NOT EXISTS(SELECT 1 FROM admin_account)",
            params![person.session.as_slice(), OURS, now],
            |row| row.get(0),
        )
        .optional()?)
}

fn may_start(db: &Connection, person: &Person, grounds: NewAdminGrounds<'_>, now: i64) -> Result<()> {
    match grounds {
        NewAdminGrounds::Appointed if until(db, person, now)?.is_none() => return Err(NOT_APPOINTED),
        NewAdminGrounds::Appointed => {}
        NewAdminGrounds::Code { owner, .. } => {
            if owner::for_session(db, owner, now)?.is_none() {
                return Err(Error::Failure("owner_required"));
            }
        }
    }
    if local::enrolled(db, &person.principal)? {
        return Err(Error::Failure("account_exists"));
    }
    Ok(())
}

pub fn begin(store: &Store, request: NewAdminRequest<'_>, now: i64) -> Result<NewAdmin> {
    let token = Some(request.token).filter(|t| token_shaped(t));
    store.read(|db| may_start(db, &person(db, token, now)?, request.grounds, now))?;
    let account = local::Prepared::new(request.username, request.password)?;
    store.write(|tx| {
        let person = person(tx, token, now)?;
        may_start(tx, &person, request.grounds, now)?;
        account.open(tx, &person.principal, Some(&person.session), now)?;
        let device_secret = match request.grounds {
            NewAdminGrounds::Appointed => {
                make_admin(tx, &person, now)?;
                trust(tx, &person, request.with_secret, now)?
            }
            NewAdminGrounds::Code { owner, confirmed } => link(tx, owner, token, confirmed, request.with_secret, now)?,
        };
        Ok(NewAdmin {
            recovery_code: account.recovery_code,
            device_secret,
        })
    })
}
