mod service;

use rusqlite::{Connection, OptionalExtension as _, Transaction, params};
use wordperch_accounts_api::invitations::Invitation;
use wordperch_accounts_api::local::{Enrolled, Enrollment};
use wordperch_crypto::{password, tokens::verifier};
use wordperch_store::CachedReads as _;
use wordperch_store::Store;

use crate::reader::{self, Grant};
use crate::{Error, Result, devices, owner, secret_token, token_shaped};

const INVALID: &str = "invalid_account_credentials";
const INVALID_INVITE: &str = "invitation_invalid_or_expired";

fn handle(username: &str) -> Result<&str> {
    let name = username.trim();
    if (3..=64).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b)) {
        Ok(name)
    } else {
        Err(Error::Failure("invalid_account_name"))
    }
}

fn encode(username: &str, password: &str) -> Result<String> {
    if password.len() > 1024
        || password.trim().chars().count() < 15
        || password.eq_ignore_ascii_case(username)
        || password.chars().all(|c| password.starts_with(c))
    {
        return Err(Error::Failure("invalid_account_password"));
    }
    password::encode(password).ok_or(Error::Internal("could not protect the account password"))
}

pub fn invite(
    tx: &Transaction<'_>,
    admin: Option<&str>,
    username: &str,
    existing: Option<&str>,
    now: i64,
) -> Result<Invitation> {
    if owner::for_session(tx, admin, now)?.is_none() {
        return Err(Error::Failure("owner_required"));
    }
    let name = handle(username)?;
    if tx.query_row_cached(
        "SELECT EXISTS(SELECT 1 FROM reader_account WHERE username=? OR principal_id=?)",
        params![name, existing],
        |r| r.get::<_, bool>(0),
    )? {
        return Err(Error::Failure("account_exists"));
    }
    if let Some(reader) = existing
        && reader::active_name(tx, reader)?.is_none()
    {
        return Err(Error::Failure("reader_not_found"));
    }
    tx.execute(
        "DELETE FROM account_invitation WHERE expires_at<=? OR username=? OR existing_reader=?",
        params![now, name, existing],
    )?;
    if tx.query_row_cached("SELECT count(*) FROM account_invitation", [], |r| r.get::<_, i64>(0))? >= 20 {
        return Err(Error::Failure("invitation_limit"));
    }
    let code = secret_token()?;
    let expires_at = now + 3600;
    tx.execute(
        "INSERT INTO account_invitation(verifier,username,existing_reader,expires_at) VALUES(?,?,?,?)",
        params![verifier(&code).as_slice(), name, existing, expires_at],
    )?;
    Ok(Invitation { code, expires_at })
}

fn accept(tx: &Transaction<'_>, request: &Enrollment<'_>, username: &str, now: i64) -> Result<String> {
    let target: Option<String> = tx
        .query_row_cached(
            "DELETE FROM account_invitation WHERE verifier=? AND username=? AND expires_at>? RETURNING existing_reader",
            params![verifier(request.invitation).as_slice(), username, now],
            |row| row.get(0),
        )
        .optional()?
        .ok_or(Error::Failure(INVALID_INVITE))?;
    if let Some(id) = target {
        let token = request
            .reader_session
            .filter(|t| token_shaped(t))
            .ok_or(Error::Failure(INVALID_INVITE))?;
        let connection = reader::active_connection(tx)?.ok_or(Error::Failure(INVALID_INVITE))?;
        let grant = reader::grant(tx, Some(token), &connection, now)?;
        if grant.id != id {
            return Err(Error::Failure(INVALID_INVITE));
        }
        return Ok(id);
    }
    if let Some(token) = request.reader_session
        && profile(tx, Some(token), now).is_ok()
    {
        return Err(Error::Failure(INVALID_INVITE));
    }
    let id = crate::uuid()?;
    tx.execute(
        "INSERT INTO library_reader(id,name,key_ciphertext,active,key_in_vault) VALUES(?,?,randomblob(32),1,1)",
        params![id, username],
    )?;
    Ok(id)
}

pub fn enroll(store: &Store, request: Enrollment<'_>, now: i64) -> Result<Enrolled> {
    let username = handle(request.username)?;
    if !token_shaped(request.invitation) {
        return Err(Error::Failure(INVALID_INVITE));
    }
    let account = Prepared::new(username, request.password)?;
    store.write(|tx| {
        let id = accept(tx, &request, username, now)?;
        account.open(tx, &id, now)?;
        let token = session(tx, &id, now)?;
        Ok(Enrolled {
            token,
            recovery_code: account.recovery_code,
        })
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

    pub(crate) fn open(&self, tx: &Transaction<'_>, principal: &str, now: i64) -> Result<()> {
        if tx.query_row_cached(
            "SELECT EXISTS(SELECT 1 FROM reader_account WHERE username=? OR principal_id=?)",
            params![self.username, principal],
            |row| row.get::<_, bool>(0),
        )? {
            return Err(Error::Failure("account_exists"));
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
        Ok(())
    }
}

pub(crate) fn adopt(tx: &Transaction<'_>, session: &[u8; 32], now: i64) -> Result<()> {
    tx.execute(
        "INSERT INTO account_session(verifier) VALUES(?) ON CONFLICT DO NOTHING",
        [session.as_slice()],
    )?;
    tx.execute(
        "UPDATE reader_session SET expiry=max(expiry,?) WHERE verifier=?",
        params![now + reader::SESSION_SECONDS, session.as_slice()],
    )?;
    Ok(())
}

pub(crate) fn session(tx: &Transaction<'_>, principal: &str, now: i64) -> Result<String> {
    tx.execute("DELETE FROM reader_session WHERE expiry<=?", [now])?;
    let token = secret_token()?;
    let digest = verifier(&token);
    tx.execute(
        "INSERT INTO reader_session(verifier,reader_id,expiry) VALUES(?,?,?)",
        params![digest.as_slice(), principal, now + reader::SESSION_SECONDS],
    )?;
    tx.execute("INSERT INTO account_session(verifier) VALUES(?)", [digest.as_slice()])?;
    Ok(token)
}

pub fn login(store: &Store, username: &str, password: &str, now: i64) -> Result<String> {
    if password.len() > 1024 || username.len() > 256 {
        return Err(Error::Failure(INVALID));
    }
    let username = username.trim();
    let encoded = store.read(|db| -> Result<Option<String>> {
        Ok(db
            .query_row_cached(
                "SELECT password_hash FROM reader_account WHERE username=?",
                [username],
                |r| r.get(0),
            )
            .optional()?)
    })?;
    if !password::matches(password, encoded.as_deref()) {
        return Err(Error::Failure(INVALID));
    }
    store.write(|tx| {
        let id: String = tx
            .query_row_cached(
                "SELECT principal_id FROM reader_account WHERE username=? AND password_hash=?",
                params![username, encoded],
                |r| r.get(0),
            )
            .optional()?
            .ok_or(Error::Failure(INVALID))?;
        session(tx, &id, now)
    })
}

pub fn recover(store: &Store, username: &str, code: &str, password: &str, now: i64) -> Result<String> {
    if !token_shaped(code) {
        return Err(Error::Failure(INVALID));
    }
    let username = handle(username)?;
    let encoded = encode(username, password)?;
    let replacement = secret_token()?;
    store.write(|tx| {
        let id: String = tx
            .query_row_cached(
                "UPDATE reader_account SET password_hash=?,recovery_verifier=?,changed_at=?
             WHERE username=? AND recovery_verifier=? RETURNING principal_id",
                params![
                    encoded,
                    verifier(&replacement).as_slice(),
                    now,
                    username,
                    verifier(code).as_slice()
                ],
                |r| r.get(0),
            )
            .optional()?
            .ok_or(Error::Failure(INVALID))?;
        crate::passkeys::remove_all(tx, &id, now)?;
        terminate(tx, &id)?;
        Ok(replacement)
    })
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
             WHERE principal_id IN (SELECT principal_id FROM admin_account)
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
        let changed = tx.execute(
            "UPDATE reader_account SET password_hash=?,recovery_verifier=?,changed_at=? WHERE username=?",
            params![encoded, verifier(&replacement).as_slice(), now, username],
        )?;
        if changed != 1 {
            return Err(Error::Failure(INVALID));
        }
        owner::audit(tx, "account-password-replaced", now)?;
        Ok(replacement)
    })
}

fn terminate(tx: &Transaction<'_>, id: &str) -> Result<()> {
    tx.execute("DELETE FROM reader_session WHERE reader_id=?", [id])?;
    tx.execute("DELETE FROM display_pairing WHERE principal_id=?", [id])?;
    tx.execute("DELETE FROM display_device WHERE principal_id=?", [id])?;
    Ok(())
}

pub fn revoke(tx: &Transaction<'_>, token: &str, now: i64) -> Result<String> {
    if !token_shaped(token) {
        return Err(Error::Failure("sign_in_required"));
    }
    let grant = profile(tx, Some(token), now)?;
    devices::end_others(tx, &grant.id, &grant.digest, now)?;
    terminate(tx, &grant.id)?;
    Ok(grant.id)
}

pub(crate) fn by_digest(db: &Connection, digest: [u8; 32], now: i64) -> Result<Option<Grant>> {
    let row = db.query_row_cached(
            "SELECT r.id,r.name,s.expiry < ? AND NOT EXISTS (SELECT 1 FROM oidc_sign_in WHERE reader_session=s.verifier),r.key_ciphertext
             FROM reader_session s JOIN account_session a ON a.verifier=s.verifier
             JOIN reader_account p ON p.principal_id=s.reader_id JOIN library_reader r ON r.id=s.reader_id
             WHERE s.verifier=? AND s.expiry>?",
            params![now + reader::SESSION_SECONDS - 86_400,digest.as_slice(),now],
            |r| Ok(Grant{id:r.get(0)?,name:r.get(1)?,digest,renew:r.get(2)?,fence:reader::column_bytes(r.get_ref(3)?),display:false,key:false,key_libraries:None}),
        ).optional()?;
    Ok(row)
}

pub fn profile(db: &Connection, token: Option<&str>, now: i64) -> Result<Grant> {
    if let Some(raw) = token.filter(|t| token_shaped(t)) {
        let digest = verifier(raw);
        let row = by_digest(db, digest, now)?;
        if let Some(grant) = row {
            return Ok(grant);
        }
    }
    let connection = reader::active_connection(db)?.ok_or(Error::Failure("sign_in_required"))?;
    reader::grant(db, token, &connection, now)
}

pub(crate) fn username(db: &Connection, reader: &str) -> Result<Option<String>> {
    Ok(db
        .query_row_cached(
            "SELECT username FROM reader_account WHERE principal_id=?",
            [reader],
            |row| row.get(0),
        )
        .optional()?)
}

pub(crate) fn enrolled(db: &Connection, reader: &str) -> Result<bool> {
    Ok(db.query_row_cached(
        "SELECT EXISTS(SELECT 1 FROM reader_account WHERE principal_id=?)",
        [reader],
        |r| r.get(0),
    )?)
}
