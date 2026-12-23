use rusqlite::{Connection, OptionalExtension as _, Row, Transaction, params};
use wordperch_store::{CachedReads as _, Store};

use super::{
    APPROVAL_SECONDS, Approval, ApprovalState, Decision, REFUSED_SECONDS, Waiting, admin, is_trusted, others_trusted,
    proof, trust, trusted_admin,
};
use crate::devices::{self, Kind};
use crate::{Error, Result, owner};

const GONE: Error = Error::Failure("admin_approval_expired");
const MAX_WAITING: i64 = 5;

fn approval(row: &Row<'_>) -> rusqlite::Result<Approval> {
    Ok(Approval {
        id: row.get(0)?,
        state: match row.get::<_, String>(1)?.as_str() {
            "approved" => ApprovalState::Approved,
            "refused" => ApprovalState::Refused,
            _ => ApprovalState::Waiting,
        },
        requested_at: row.get(2)?,
        expires_at: row.get(3)?,
    })
}

pub(super) fn of_session(db: &Connection, session: &[u8; 32], now: i64) -> Result<Option<Approval>> {
    Ok(db
        .query_row_cached(
            "SELECT id,state,requested_at,expires_at FROM admin_approval
             WHERE verifier=? AND expires_at>? AND id NOT GLOB ?",
            params![session.as_slice(), now, super::appointment::OURS],
            approval,
        )
        .optional()?)
}

pub fn ask(tx: &Transaction<'_>, token: Option<&str>, now: i64) -> Result<Approval> {
    let person = admin(tx, token, now)?;
    if is_trusted(tx, &person.session)? {
        return Err(Error::Failure("admin_device_already_trusted"));
    }
    if let Some(earlier) = of_session(tx, &person.session, now)? {
        return if earlier.state == ApprovalState::Refused {
            Err(Error::Failure("admin_approval_refused"))
        } else {
            Ok(earlier)
        };
    }
    if !others_trusted(tx, &person.session, now)? {
        return Err(Error::Failure("admin_no_trusted_device"));
    }
    tx.execute("DELETE FROM admin_approval WHERE expires_at<=?", [now])?;
    let open: i64 = tx.query_row_cached("SELECT count(*) FROM admin_approval WHERE state='waiting'", [], |row| {
        row.get(0)
    })?;
    if open >= MAX_WAITING {
        return Err(Error::Failure("admin_approval_limit"));
    }
    let asked = Approval {
        id: crate::uuid()?,
        state: ApprovalState::Waiting,
        requested_at: now,
        expires_at: now + APPROVAL_SECONDS,
    };
    tx.execute(
        "INSERT INTO admin_approval(id,verifier,state,requested_at,expires_at) VALUES(?,?,'waiting',?,?)",
        params![
            asked.id,
            person.session.as_slice(),
            asked.requested_at,
            asked.expires_at
        ],
    )?;
    Ok(asked)
}

pub fn waiting(db: &Connection, token: Option<&str>, now: i64) -> Result<Vec<Waiting>> {
    let person = trusted_admin(db, token, now)?;
    let mut query = db.prepare_cached(
        "SELECT a.id,COALESCE(d.chosen_name,d.reported_name),d.kind,a.requested_at,a.expires_at
         FROM admin_approval a JOIN session_device d ON d.verifier=a.verifier
         JOIN reader_session s ON s.verifier=a.verifier
         WHERE a.state='waiting' AND a.expires_at>?1 AND s.expiry>?1 AND s.reader_id=?2
         ORDER BY a.requested_at,a.id",
    )?;
    let rows = query.query_map(params![now, person.principal], |row| {
        Ok(Waiting {
            id: row.get(0)?,
            device: row.get(1)?,
            kind: Kind::of(&row.get::<_, String>(2)?),
            account: person.name.clone(),
            requested_at: row.get(3)?,
            expires_at: row.get(4)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub fn approvers(db: &Connection, now: i64) -> Result<Vec<(String, [u8; 32])>> {
    let mut query = db.prepare_cached(
        "SELECT s.reader_id,s.verifier FROM admin_trusted_device t JOIN reader_session s ON s.verifier=t.verifier
         JOIN admin_account a ON a.principal_id=s.reader_id WHERE s.expiry>?",
    )?;
    let rows = query.query_map([now], |row| Ok((row.get(0)?, row.get(1)?)))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

fn settle(tx: &Transaction<'_>, id: &str, principal: &str, state: &str, until: i64, now: i64) -> Result<[u8; 32]> {
    tx.query_row_cached(
        "UPDATE admin_approval SET state=?1,expires_at=?2 WHERE id=?3 AND state='waiting' AND expires_at>?4
         AND EXISTS(SELECT 1 FROM reader_session s WHERE s.verifier=admin_approval.verifier AND s.reader_id=?5
                    AND s.expiry>?4)
         RETURNING verifier",
        params![state, until, id, now, principal],
        |row| row.get(0),
    )
    .optional()?
    .ok_or(GONE)
}

pub fn decide(
    store: &Store,
    token: Option<&str>,
    id: &str,
    decision: Decision<'_>,
    now: i64,
) -> Result<Option<[u8; 32]>> {
    let sign_out = match decision {
        Decision::Approve(shown) => {
            return proof::checked(store, token, shown, now, |tx, person| {
                settle(tx, id, &person.principal, "approved", now + APPROVAL_SECONDS, now)?;
                owner::audit(tx, "admin-device-approved", now)?;
                Ok(None)
            });
        }
        Decision::Refuse => false,
        Decision::SignOut => true,
    };
    store.write(|tx| {
        let person = trusted_admin(tx, token, now)?;
        let session = settle(tx, id, &person.principal, "refused", now + REFUSED_SECONDS, now)?;
        owner::audit(tx, "admin-device-refused", now)?;
        if sign_out {
            devices::sign_out_remotely(tx, &session, now)?;
        }
        Ok(sign_out.then_some(session))
    })
}

pub fn finish(
    tx: &Transaction<'_>,
    token: Option<&str>,
    id: &str,
    with_secret: bool,
    now: i64,
) -> Result<Option<String>> {
    let person = admin(tx, token, now)?;
    let found = of_session(tx, &person.session, now)?
        .filter(|approval| approval.id == id)
        .ok_or(GONE)?;
    match found.state {
        ApprovalState::Waiting => Err(Error::Failure("admin_approval_waiting")),
        ApprovalState::Refused => Err(Error::Failure("admin_approval_refused")),
        ApprovalState::Approved => {
            tx.execute("DELETE FROM admin_approval WHERE id=?", [id])?;
            trust(tx, &person, with_secret, now)
        }
    }
}
