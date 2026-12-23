use rusqlite::{OptionalExtension as _, Transaction, params};
use wordperch_accounts_api::local::{Enrolled, Enrollment, Invitation, NewAccount};
use wordperch_crypto::{password, tokens::verifier};
use wordperch_store::{CachedReads as _, Store};

use super::ways::{self, Renewed};
use super::{SIGN_IN, adopt, by_digest, end_earlier, enrolled, open_session, profile};
use crate::{Error, Result, owner, secret_token, token_shaped};

const INVALID_INVITE: Error = Error::Failure("invitation_invalid_or_expired");
const INVALID_NAME: Error = Error::Failure("invalid_account_name");
const ADMIN: Error = Error::Failure("admin_account_protected");
const EXISTS: Error = Error::Failure("account_exists");

pub(super) fn handle(username: &str) -> Result<&str> {
    let name = username.trim();
    if (3..=64).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b)) {
        Ok(name)
    } else {
        Err(INVALID_NAME)
    }
}

pub(super) fn encode(username: &str, password: &str) -> Result<String> {
    if password.len() > 1024
        || password.trim().chars().count() < 15
        || password.eq_ignore_ascii_case(username)
        || password.chars().all(|c| password.starts_with(c))
    {
        return Err(Error::Failure("invalid_account_password"));
    }
    password::encode(password).ok_or(Error::Internal("could not protect the account password"))
}

fn invited_name(tx: &Transaction<'_>, username: Option<&str>, existing: Option<&str>) -> Result<String> {
    if let Some(reader) = existing {
        if crate::owner_readers::name(tx, reader)?.is_none() {
            return Err(Error::Failure("reader_not_found"));
        }
        if let Some(kept) = super::username(tx, reader)? {
            if crate::admin_trust::is_admin(tx, reader)? {
                return Err(ADMIN);
            }
            return Ok(kept);
        }
    }
    let name = handle(username.ok_or(INVALID_NAME)?)?;
    let taken = tx.query_row_cached(
        "SELECT EXISTS(SELECT 1 FROM reader_account WHERE username=?)",
        [name],
        |r| r.get::<_, bool>(0),
    )?;
    if taken { Err(EXISTS) } else { Ok(name.to_owned()) }
}

pub fn invite(
    tx: &Transaction<'_>,
    admin: Option<&str>,
    username: Option<&str>,
    existing: Option<&str>,
    now: i64,
) -> Result<Invitation> {
    if owner::for_session(tx, admin, now)?.is_none() {
        return Err(Error::Failure("owner_required"));
    }
    let username = invited_name(tx, username, existing)?;
    tx.execute(
        "DELETE FROM account_invitation WHERE expires_at<=? OR username=? OR existing_reader=?",
        params![now, username, existing],
    )?;
    if tx.query_row_cached("SELECT count(*) FROM account_invitation", [], |r| r.get::<_, i64>(0))? >= 20 {
        return Err(Error::Failure("invitation_limit"));
    }
    let code = secret_token()?;
    let expires_at = now + 3600;
    tx.execute(
        "INSERT INTO account_invitation(verifier,username,existing_reader,expires_at) VALUES(?,?,?,?)",
        params![verifier(&code).as_slice(), username, existing, expires_at],
    )?;
    Ok(Invitation {
        code,
        expires_at,
        username,
    })
}

struct Welcomed {
    principal: String,
    here: Option<String>,
}

fn redeem(
    tx: &Transaction<'_>,
    code: &str,
    username: &str,
    reader_session: Option<&str>,
    now: i64,
) -> Result<Welcomed> {
    let target: Option<String> = tx
        .query_row_cached(
            "DELETE FROM account_invitation WHERE verifier=? AND username=? AND expires_at>? RETURNING existing_reader",
            params![verifier(code).as_slice(), username, now],
            |row| row.get(0),
        )
        .optional()?
        .ok_or(INVALID_INVITE)?;
    let signed_in = match reader_session.filter(|t| token_shaped(t)) {
        Some(token) => by_digest(tx, verifier(token), now)?.map(|grant| (grant.id, token.to_owned())),
        None => None,
    };
    match (target, signed_in) {
        (Some(principal), None) => Ok(Welcomed { principal, here: None }),
        (Some(principal), Some((reader, token))) if reader == principal => Ok(Welcomed {
            principal,
            here: Some(token),
        }),
        (_, Some(_)) => Err(INVALID_INVITE),
        (None, None) => {
            let principal = crate::uuid()?;
            tx.execute(
                "INSERT INTO library_reader(id,name,key_ciphertext,active,key_in_vault) VALUES(?,?,randomblob(32),1,1)",
                params![principal, username],
            )?;
            Ok(Welcomed { principal, here: None })
        }
    }
}

pub fn enroll(store: &Store, request: Enrollment<'_>, now: i64) -> Result<Enrolled> {
    if !token_shaped(request.invitation) {
        return Err(INVALID_INVITE);
    }
    let account = Prepared::new(request.username, request.password)?;
    store.write(|tx| {
        let Welcomed { principal, here } =
            redeem(tx, request.invitation, account.username, request.reader_session, now)?;
        let token = if enrolled(tx, &principal)? {
            account.replace(tx, &principal, now)?;
            open_session(tx, &principal, now)?
        } else {
            let current = here.as_deref().map(verifier);
            account.open(tx, &principal, current.as_ref(), now)?;
            match here {
                Some(token) => token,
                None => open_session(tx, &principal, now)?,
            }
        };
        Ok(Enrolled {
            token,
            recovery_code: account.recovery_code,
        })
    })
}

pub fn finish(store: &Store, request: NewAccount<'_>, now: i64) -> Result<String> {
    let token = Some(request.token).filter(|t| token_shaped(t)).ok_or(SIGN_IN)?;
    let unfinished = |db: &rusqlite::Connection| -> Result<crate::reader::Grant> {
        let grant = profile(db, Some(token), now)?;
        if enrolled(db, &grant.id)? {
            Err(EXISTS)
        } else {
            Ok(grant)
        }
    };
    store.read(|db| unfinished(db).map(drop))?;
    let account = Prepared::new(request.username, request.password)?;
    store.write(|tx| {
        let grant = unfinished(tx)?;
        account.open(tx, &grant.id, Some(&grant.digest), now)?;
        Ok(account.recovery_code)
    })
}

pub(crate) struct Prepared<'a> {
    username: &'a str,
    encoded: String,
    pub recovery_code: String,
}

impl<'a> Prepared<'a> {
    pub(crate) fn new(username: &'a str, password: &str) -> Result<Self> {
        let username = handle(username)?;
        Ok(Self {
            username,
            encoded: encode(username, password)?,
            recovery_code: secret_token()?,
        })
    }

    pub(crate) fn open(&self, tx: &Transaction<'_>, principal: &str, here: Option<&[u8; 32]>, now: i64) -> Result<()> {
        if tx.query_row_cached(
            "SELECT EXISTS(SELECT 1 FROM reader_account WHERE username=? OR principal_id=?)",
            params![self.username, principal],
            |row| row.get::<_, bool>(0),
        )? {
            return Err(EXISTS);
        }
        tx.execute(
            "INSERT INTO reader_account(principal_id,username,password_hash,recovery_verifier,changed_at,legacy_sign_in)
             SELECT id,?,?,?,?,connection_id IS NOT NULL FROM library_reader WHERE id=?",
            params![
                self.username,
                self.encoded,
                verifier(&self.recovery_code).as_slice(),
                now,
                principal
            ],
        )?;
        tx.execute(
            "DELETE FROM account_invitation WHERE username=? OR existing_reader=?",
            params![self.username, principal],
        )?;
        if let Some(session) = here {
            adopt(tx, session, now)?;
        }
        end_earlier(tx, principal)
    }

    fn replace(&self, tx: &Transaction<'_>, principal: &str, now: i64) -> Result<()> {
        if crate::admin_trust::is_admin(tx, principal)? {
            return Err(ADMIN);
        }
        ways::renew(
            tx,
            principal,
            &Renewed {
                password: &self.encoded,
                recovery_code: &self.recovery_code,
            },
            now,
        )?;
        owner::audit(tx, "reader-account-reset", now)
    }
}
