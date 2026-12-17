//! The server's VAPID key (Kotlin `Library.vapidKeys`): `server_setting` `push.vapid.public` holds the raw point in
//! unpadded base64url, `push.vapid.private` the raw scalar sealed with the installation key (associated data
//! `wordperch.push.vapid`) in padded base64.
//!
//! Kotlin makes the key with two separate inserts, so two processes making it at once could pair one's public half
//! with the other's private half (S18). Here both halves are read and, when missing, written in one transaction, and
//! a pair Kotlin already stored is used unchanged, so the subscriptions made with it keep working. A lone half, which
//! only an interrupted Kotlin could leave and which signs nothing a push service accepts, is replaced with a new pair.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use rusqlite::{Connection, OptionalExtension as _};
use wordperch_accounts::{Error, Result};
use wordperch_crypto::webpush::{self, VapidKey};
use wordperch_crypto::{Aead, aad};

const PUBLIC: &str = "push.vapid.public";
const PRIVATE: &str = "push.vapid.private";

fn read(db: &Connection, name: &str) -> rusqlite::Result<Option<String>> {
    db.query_row("SELECT value FROM server_setting WHERE name=?", [name], |r| r.get(0))
        .optional()
}

/// The stored pair, opened, or `None` while it isn't complete.
pub fn stored(db: &Connection, aead: &Aead) -> Result<Option<VapidKey>> {
    let (Some(public), Some(private)) = (read(db, PUBLIC)?, read(db, PRIVATE)?) else {
        return Ok(None);
    };
    let public = webpush::unb64(&public).ok_or(Error::Internal("the stored VAPID key is not base64url"))?;
    let sealed = STANDARD
        .decode(private.as_bytes())
        .map_err(|_| Error::Internal("the stored VAPID key is not base64"))?;
    let private = zeroize::Zeroizing::new(
        aead.decrypt(&sealed, aad::PUSH_VAPID_PRIVATE_KEY)
            .map_err(|_| Error::Internal("the stored VAPID key does not open"))?,
    );
    Ok(Some(
        VapidKey::new(&public, &private).map_err(|_| Error::Internal("the stored VAPID key is not a pair"))?,
    ))
}

/// The stored pair, or a new one written in the same transaction `tx` (call it inside `BEGIN IMMEDIATE`).
pub fn get_or_create(tx: &Connection, aead: &Aead) -> Result<VapidKey> {
    if let Some(key) = stored(tx, aead)? {
        return Ok(key);
    }
    let (key, private) = VapidKey::generate().map_err(|_| Error::Internal("a VAPID key could not be made"))?;
    let sealed = aead
        .encrypt(&private, aad::PUSH_VAPID_PRIVATE_KEY)
        .map_err(|_| Error::Internal("the VAPID key could not be sealed"))?;
    let upsert =
        "INSERT INTO server_setting(name,value) VALUES(?,?) ON CONFLICT(name) DO UPDATE SET value=excluded.value";
    tx.execute(upsert, [PRIVATE, &STANDARD.encode(sealed)])?;
    tx.execute(upsert, [PUBLIC, &webpush::b64(key.public())])?;
    Ok(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> Connection {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE server_setting(name TEXT PRIMARY KEY, value TEXT NOT NULL)")
            .unwrap();
        db
    }

    #[test]
    fn both_halves_are_made_together_then_kept() {
        let aead = wordperch_crypto::Keyset::generate().unwrap().aead().unwrap();
        let db = store();
        assert!(stored(&db, &aead).unwrap().is_none());
        let made = get_or_create(&db, &aead).unwrap();
        let again = get_or_create(&db, &aead).unwrap();
        assert_eq!(made.public(), again.public());
        let public: String = db
            .query_row("SELECT value FROM server_setting WHERE name=?", [PUBLIC], |r| r.get(0))
            .unwrap();
        assert_eq!(public, webpush::b64(made.public()));
        // A lone half, which an interrupted Kotlin could leave, is replaced by a whole pair.
        db.execute("DELETE FROM server_setting WHERE name=?", [PRIVATE])
            .unwrap();
        let replaced = get_or_create(&db, &aead).unwrap();
        assert_ne!(replaced.public(), made.public());
        assert_eq!(stored(&db, &aead).unwrap().unwrap().public(), replaced.public());
    }

    /// A pair Kotlin stored is used as it is: its public half is what devices subscribed with.
    #[test]
    fn a_pair_kotlin_stored_is_reused_unchanged() {
        let aead = wordperch_crypto::Keyset::generate().unwrap().aead().unwrap();
        let (kotlins, private) = VapidKey::generate().unwrap();
        let db = store();
        let sealed = aead.encrypt(&private, aad::PUSH_VAPID_PRIVATE_KEY).unwrap();
        db.execute(
            "INSERT INTO server_setting VALUES(?,?)",
            [PRIVATE, &STANDARD.encode(sealed)],
        )
        .unwrap();
        db.execute(
            "INSERT INTO server_setting VALUES(?,?)",
            [PUBLIC, &webpush::b64(kotlins.public())],
        )
        .unwrap();
        assert_eq!(get_or_create(&db, &aead).unwrap().public(), kotlins.public());
        let other = wordperch_crypto::Keyset::generate().unwrap().aead().unwrap();
        assert!(
            get_or_create(&db, &other).is_err(),
            "a key that doesn't open it is refused, never replaced"
        );
    }
}
