use std::collections::HashMap;
use std::fmt;
use std::sync::Mutex;
use std::time::Duration;
use wordperch_store::CachedReads as _;
use wordperch_store::replace::PASSKEY_REMOVED;

use rusqlite::{Connection, OptionalExtension as _, Transaction, params};
use serde_json::Value;
use webauthn_rs::prelude::{
    DiscoverableAuthentication, Passkey, PasskeyRegistration, Url, Uuid, Webauthn, WebauthnBuilder,
};
use wordperch_accounts_api::passkeys::{Ceremony, Confirmed, Passkeys, Proof};
use wordperch_crypto::{password, tokens::verifier};
use wordperch_store::{Sqlite, Store};

use crate::{Error, Result, local, secret_token, token_shaped};

const DENIED: Error = Error::Failure("invalid_account_credentials");
const TTL: i64 = 180;

enum Operation {
    Enroll {
        reader: String,
        session: [u8; 32],
        state: PasskeyRegistration,
    },
    Login(DiscoverableAuthentication),
    Confirm {
        session: [u8; 32],
        state: DiscoverableAuthentication,
    },
}

struct Pending {
    origin: String,
    expires: i64,
    operation: Operation,
}

#[derive(Default)]
pub struct Authenticator(Mutex<HashMap<[u8; 32], Pending>>);

impl fmt::Debug for Authenticator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Authenticator").finish_non_exhaustive()
    }
}

fn relying_party(origin: &str) -> Result<Webauthn> {
    let url = Url::parse(origin).map_err(|_| DENIED)?;
    let host = url.domain().ok_or(DENIED)?;
    if url.origin().ascii_serialization() != origin
        || (url.scheme() != "https" && !(host == "localhost" && url.scheme() == "http"))
    {
        return Err(DENIED);
    }
    WebauthnBuilder::new(host, &url)
        .map_err(|_| DENIED)?
        .rp_name("WordPerch")
        .timeout(Duration::from_secs(TTL.unsigned_abs()))
        .build()
        .map_err(|_| DENIED)
}

fn subject(db: &Connection, token: &str, now: i64) -> Result<String> {
    if !token_shaped(token) {
        return Err(DENIED);
    }
    Ok(local::profile(db, Some(token), now)?.id)
}

fn confirm(store: &Store, token: &str, secret: &str, now: i64) -> Result<(String, String)> {
    let (reader, username, encoded) = store.read(|db| -> Result<_> {
        let reader = subject(db, token, now)?;
        let (name, encoded) = db
            .query_row_cached(
                "SELECT username,password_hash FROM reader_account WHERE principal_id=?",
                [&reader],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
            )
            .optional()?
            .ok_or(DENIED)?;
        Ok((reader, name, encoded))
    })?;
    if secret.len() > 1024 || !password::matches(secret, Some(&encoded)) {
        return Err(Error::Failure("permission_denied"));
    }
    Ok((reader, username))
}

pub(crate) fn remove_all(tx: &Transaction<'_>, reader: &str, now: i64) -> Result<()> {
    tx.execute(
        "INSERT INTO installation_audit(action,occurred_at)
         SELECT ?||lower(hex(credential_id)),? FROM reader_passkey WHERE principal_id=?",
        params![PASSKEY_REMOVED, now, reader],
    )?;
    tx.execute("DELETE FROM reader_passkey WHERE principal_id=?", [reader])?;
    Ok(())
}

fn serialized(key: &Passkey) -> Result<String> {
    serde_json::to_string(key).map_err(|_| Error::Internal("could not save passkey"))
}

struct Assertion {
    reader: String,
    credential: Vec<u8>,
    before: String,
    after: String,
}

impl Assertion {
    fn verified(store: &Store, origin: &str, state: DiscoverableAuthentication, credential: Value) -> Result<Self> {
        let response = serde_json::from_value(credential).map_err(|_| DENIED)?;
        let party = relying_party(origin)?;
        let (user, id) = party
            .identify_discoverable_authentication(&response)
            .map_err(|_| DENIED)?;
        let reader = user.to_string();
        let before = store.read(|db| -> Result<_> {
            db.query_row_cached(
                "SELECT record FROM reader_passkey WHERE credential_id=? AND principal_id=? AND origin=?",
                params![id, reader, origin],
                |r| r.get::<_, String>(0),
            )
            .optional()?
            .ok_or(DENIED)
        })?;
        let mut key: Passkey = serde_json::from_str(&before).map_err(|_| DENIED)?;
        let proof = party
            .finish_discoverable_authentication_v2(&response, state, &key)
            .map_err(|_| DENIED)?;
        if !proof.user_verified() || key.update_credential(&proof).is_none() {
            return Err(DENIED);
        }
        Ok(Self {
            reader,
            credential: id.to_vec(),
            before,
            after: serialized(&key)?,
        })
    }

    fn record(&self, tx: &Transaction<'_>, origin: &str) -> Result<()> {
        let changed = tx.execute(
            "UPDATE reader_passkey SET record=? WHERE credential_id=? AND principal_id=? AND origin=? AND record=?",
            params![self.after, self.credential, self.reader, origin, self.before],
        )?;
        if changed == 1 { Ok(()) } else { Err(DENIED) }
    }
}

impl Authenticator {
    fn issue(&self, origin: &str, now: i64, operation: Operation, options: Value) -> Result<Ceremony> {
        let ticket = secret_token()?;
        let mut pending = self.0.lock().map_err(|_| DENIED)?;
        pending.retain(|_, p| p.expires > now);
        if pending.len() >= 256 {
            return Err(Error::Failure("request_rate_limited"));
        }
        pending.insert(
            verifier(&ticket),
            Pending {
                origin: origin.into(),
                expires: now + TTL,
                operation,
            },
        );
        Ok(Ceremony { ticket, options })
    }

    fn take(&self, origin: &str, ticket: &str, now: i64) -> Result<Operation> {
        if !token_shaped(ticket) {
            return Err(DENIED);
        }
        let pending = self
            .0
            .lock()
            .map_err(|_| DENIED)?
            .remove(&verifier(ticket))
            .ok_or(DENIED)?;
        if pending.expires <= now || pending.origin != origin {
            return Err(DENIED);
        }
        Ok(pending.operation)
    }
}

impl Passkeys<Sqlite> for Authenticator {
    fn register(&self, store: &Store, origin: &str, token: &str, secret: &str, now: i64) -> Result<Ceremony> {
        let party = relying_party(origin)?;
        let (reader, name) = confirm(store, token, secret, now)?;
        let excluded = store.read(|db| -> Result<_> {
            let mut stmt = db.prepare_cached(
                "SELECT credential_id FROM reader_passkey WHERE principal_id=? AND origin=? LIMIT 12",
            )?;
            let keys = stmt
                .query_map(params![reader, origin], |row| row.get::<_, Vec<u8>>(0))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(keys)
        })?;
        let user = Uuid::parse_str(&reader).map_err(|_| DENIED)?;
        let (request, state) = party
            .start_passkey_registration(user, &name, &name, Some(excluded))
            .map_err(|_| DENIED)?;
        let mut options = serde_json::to_value(request.public_key).map_err(|_| DENIED)?;
        let selection = options
            .get_mut("authenticatorSelection")
            .and_then(Value::as_object_mut)
            .ok_or(DENIED)?;
        selection.insert("residentKey".into(), Value::String("required".into()));
        selection.insert("requireResidentKey".into(), Value::Bool(true));
        self.issue(
            origin,
            now,
            Operation::Enroll {
                reader,
                session: verifier(token),
                state,
            },
            options,
        )
    }

    fn save(
        &self,
        store: &Store,
        origin: &str,
        token: &str,
        Proof { ticket, credential }: Proof<'_>,
        now: i64,
    ) -> Result<()> {
        let Operation::Enroll { reader, session, state } = self.take(origin, ticket, now)? else {
            return Err(DENIED);
        };
        if verifier(token) != session {
            return Err(DENIED);
        }
        let response = serde_json::from_value(credential).map_err(|_| DENIED)?;
        let key = relying_party(origin)?
            .finish_passkey_registration(&response, &state)
            .map_err(|_| DENIED)?;
        let raw: &[u8] = key.cred_id().as_ref();
        let record = serialized(&key)?;
        store.write(|tx| {
            if subject(tx, token, now)? != reader
                || tx.execute(
                    "INSERT OR IGNORE INTO reader_passkey(credential_id,principal_id,origin,record,added_at)
                 SELECT ?,?,?,?,? WHERE (SELECT count(*) FROM reader_passkey WHERE principal_id=?)<12",
                    params![raw, reader, origin, record, now, reader],
                )? != 1
            {
                return Err(DENIED);
            }
            Ok(())
        })
    }

    fn challenge(&self, origin: &str, now: i64) -> Result<Ceremony> {
        let (request, state) = relying_party(origin)?
            .start_discoverable_authentication()
            .map_err(|_| DENIED)?;
        let options = serde_json::to_value(request.public_key).map_err(|_| DENIED)?;
        self.issue(origin, now, Operation::Login(state), options)
    }

    fn authenticate(
        &self,
        store: &Store,
        origin: &str,
        Proof { ticket, credential }: Proof<'_>,
        now: i64,
    ) -> Result<String> {
        let Operation::Login(state) = self.take(origin, ticket, now)? else {
            return Err(DENIED);
        };
        let used = Assertion::verified(store, origin, state, credential)?;
        store.write(|tx| {
            used.record(tx, origin)?;
            local::session(tx, &used.reader, now)
        })
    }

    fn confirm_challenge(&self, store: &Store, origin: &str, token: &str, now: i64) -> Result<Ceremony> {
        store.read(|db| subject(db, token, now))?;
        let (request, state) = relying_party(origin)?
            .start_discoverable_authentication()
            .map_err(|_| DENIED)?;
        let options = serde_json::to_value(request.public_key).map_err(|_| DENIED)?;
        let session = verifier(token);
        self.issue(origin, now, Operation::Confirm { session, state }, options)
    }

    fn confirm(
        &self,
        store: &Store,
        origin: &str,
        token: &str,
        Proof { ticket, credential }: Proof<'_>,
        now: i64,
    ) -> Result<Confirmed> {
        let Operation::Confirm { session, state } = self.take(origin, ticket, now)? else {
            return Err(DENIED);
        };
        if verifier(token) != session {
            return Err(DENIED);
        }
        let used = Assertion::verified(store, origin, state, credential)?;
        store.write(|tx| {
            if subject(tx, token, now)? != used.reader {
                return Err(DENIED);
            }
            used.record(tx, origin)
        })?;
        Ok(Confirmed {
            principal: used.reader,
            session,
        })
    }

    fn clear(&self, store: &Store, token: &str, secret: &str, now: i64) -> Result<()> {
        let (id, _) = confirm(store, token, secret, now)?;
        store.write(|tx| {
            if subject(tx, token, now)? != id {
                return Err(DENIED);
            }
            remove_all(tx, &id, now)
        })
    }
}
