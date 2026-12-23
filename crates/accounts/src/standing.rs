use rusqlite::{Connection, OptionalExtension as _, Row, params};
use wordperch_crypto::tokens::verifier;
use wordperch_permissions_api::{Administration, Person, Role, Switches};
use wordperch_store::{CachedReads as _, Sqlite};

pub use wordperch_accounts_api::standing::Caller;

use crate::{Result, token_shaped};

const FACTS: &str = "r.id,EXISTS(SELECT 1 FROM admin_account a WHERE a.principal_id=r.id),
    COALESCE(p.download,1),COALESCE(p.upload,1),COALESCE(p.metadata,1),COALESCE(p.intelligence,1),p.libraries";
const LIBRARY_LIST: usize = 6;

fn known(row: &Row<'_>) -> rusqlite::Result<(Person, Option<String>)> {
    let role = if row.get(1)? { Role::Admin } else { Role::Reader };
    let switches = Switches {
        download: row.get(2)?,
        upload: row.get(3)?,
        details: row.get(4)?,
        ai: row.get(5)?,
    };
    let person = Person {
        id: row.get(0)?,
        role,
        switches,
        libraries: None,
    };
    Ok((person, row.get(LIBRARY_LIST)?))
}

fn found(row: Option<(Person, Option<String>)>) -> Result<Option<Person>> {
    let Some((person, libraries)) = row else {
        return Ok(None);
    };
    let libraries = libraries.as_deref().map(crate::permissions::library_ids).transpose()?;
    Ok(Some(Person { libraries, ..person }))
}

pub fn person(db: &Connection, caller: Caller<'_>, now: i64) -> Result<Option<Person>> {
    let joined = "LEFT JOIN reader_permission p ON p.principal_id=r.id";
    let row = match caller {
        Caller::App(token) | Caller::Tv(token) if !token_shaped(token) => None,
        Caller::App(token) => db
            .query_row_cached(
                &format!(
                    "SELECT {FACTS} FROM reader_session s JOIN library_reader r ON r.id=s.reader_id {joined}
                     WHERE s.verifier=? AND s.expiry>? AND {}",
                    crate::local::LIVE
                ),
                params![verifier(token).as_slice(), now],
                known,
            )
            .optional()?,
        Caller::Tv(token) => db
            .query_row_cached(
                &format!(
                    "SELECT {FACTS} FROM display_device d JOIN library_reader r ON r.id=d.principal_id {joined}
                     WHERE d.verifier=? AND d.expires_at>?"
                ),
                params![verifier(token).as_slice(), now],
                known,
            )
            .optional()?,
        Caller::Known(id) => db
            .query_row_cached(
                &format!("SELECT {FACTS} FROM library_reader r {joined} WHERE r.id=?"),
                [id],
                known,
            )
            .optional()?,
    };
    found(row)
}

pub fn administration(
    db: &Connection,
    opened: Option<&str>,
    session: Option<&str>,
    now: i64,
) -> Result<Administration> {
    let Some(opened) = opened.filter(|token| token_shaped(token)) else {
        return Ok(Administration::Closed);
    };
    let device: Option<Option<[u8; 32]>> = db
        .query_row_cached(
            "SELECT d.device FROM admin_session a LEFT JOIN admin_session_device d ON d.verifier=a.verifier
             WHERE a.verifier=? AND a.expiry>? AND EXISTS(SELECT 1 FROM installation WHERE singleton=1 AND owner IS NOT NULL)",
            params![verifier(opened).as_slice(), now],
            |row| row.get(0),
        )
        .optional()?;
    Ok(match device {
        None => Administration::Closed,
        Some(None) => Administration::ServerCode,
        Some(Some(device)) => {
            let here = session.filter(|token| token_shaped(token)).map(verifier) == Some(device);
            if here && live(db, &device, now)? {
                Administration::Confirmed
            } else {
                Administration::Closed
            }
        }
    })
}

fn live(db: &Connection, session: &[u8; 32], now: i64) -> Result<bool> {
    Ok(crate::reader::session_principal(db, session, now)?.is_some())
}

impl wordperch_accounts_api::standing::Standing<Sqlite> for crate::Accounts {
    #[inline]
    fn person(db: &Connection, caller: Caller<'_>, now: i64) -> Result<Option<Person>> {
        person(db, caller, now)
    }

    #[inline]
    fn administration(
        db: &Connection,
        opened: Option<&str>,
        session: Option<&str>,
        now: i64,
    ) -> Result<Administration> {
        administration(db, opened, session, now)
    }
}
