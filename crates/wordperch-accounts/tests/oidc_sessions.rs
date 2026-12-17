//! Identity-provider sign-ins against the real schema: the pending round trip, and how the provider ends what a
//! sign-in issued (Kotlin's `ProviderSessions`).
#![allow(
    clippy::unwrap_used,
    reason = "the shared helpers fail the test the way a test would"
)]

use rusqlite::{Connection, OptionalExtension as _, params};
use wordperch_accounts::oidc::{Identity, Logout};
use wordperch_accounts::owner::{self, Claim};
use wordperch_accounts::{oidc_sign_in, provider_sessions};
use wordperch_crypto::tokens::verifier;
use wordperch_store::{DATABASE_FILE, Store, migrations};

type Result<T> = std::result::Result<T, wordperch_accounts::Error>;

fn store() -> (tempfile::TempDir, Store) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(DATABASE_FILE);
    let db = Connection::open(&path).unwrap();
    for migration in migrations() {
        if migration.transactional {
            db.execute_batch(&format!("BEGIN;\n{}\nCOMMIT;", migration.sql))
                .unwrap();
        } else {
            db.execute_batch(migration.sql).unwrap();
        }
    }
    db.execute(
        "INSERT OR IGNORE INTO installation(singleton,id) VALUES (1,'test-installation')",
        [],
    )
    .unwrap();
    drop(db);
    let store = Store::open(&path).unwrap();
    (dir, store)
}

const CODE: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const BINDING: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const STATE: &str = "ccccccccccccccccccccccccccccccccccccccccccc";
const NOW: i64 = 1_800_000_000;
const ISSUER: &str = "https://id.example.test";
const CHECK: i64 = 900;
const CONFIRMED: i64 = 3600;

fn claimed(store: &Store) {
    store
        .write(|tx| {
            tx.execute(
                "INSERT INTO bootstrap_challenge VALUES(1, ?, ?, 0, 0)",
                params![verifier(CODE).as_slice(), NOW + 900],
            )?;
            Ok::<_, wordperch_accounts::Error>(())
        })
        .unwrap();
    let claim = store.write(|tx| owner::claim(tx, CODE, "Owner", NOW)).unwrap();
    assert!(matches!(claim, Claim::Success(_)));
}

fn identity(subject: &str) -> Identity {
    Identity {
        issuer: ISSUER.into(),
        subject: subject.into(),
        role: Some("administrator"),
        sid: Some(format!("sid-{subject}")),
        refresh_token: None,
        email: None,
        groups: Vec::new(),
    }
}

/// An owner sign-in through the provider, recorded as the callback records it.
fn owner_sign_in(store: &Store, id: &str, subject: &str, sealed: Option<&[u8]>) -> String {
    store
        .write(|tx| -> Result<String> {
            let token = oidc_sign_in::owner_session(tx, NOW)?.unwrap();
            provider_sessions::record(
                tx,
                id,
                &identity(subject),
                "administrator",
                None,
                None,
                Some(&token),
                sealed,
                NOW,
                CONFIRMED,
            )?;
            Ok(token)
        })
        .unwrap()
}

fn owner_expiry(store: &Store, token: &str) -> Option<i64> {
    store
        .read(|db| -> Result<Option<i64>> {
            Ok(db
                .query_row(
                    "SELECT expiry FROM admin_session WHERE verifier=?",
                    [verifier(token).as_slice()],
                    |row| row.get(0),
                )
                .optional()?)
        })
        .unwrap()
}

#[test]
fn a_started_sign_in_is_taken_once_by_its_own_browser() {
    let (_dir, store) = store();
    let start = || {
        store
            .write(|tx| oidc_sign_in::start(tx, STATE, BINDING, "verifier", "nonce", None, NOW))
            .unwrap();
    };
    let take = |binding: Option<&str>, now| store.write(|tx| oidc_sign_in::take(tx, STATE, binding, now)).unwrap();
    start();
    let pending = take(Some(BINDING), NOW + 1).unwrap();
    assert_eq!(
        (pending.code_verifier.as_str(), pending.nonce.as_str()),
        ("verifier", "nonce")
    );
    assert!(take(Some(BINDING), NOW + 1).is_none(), "spent");
    // Another browser's cookie, or none, spends the state all the same.
    start();
    assert!(take(Some(&"d".repeat(43)), NOW + 1).is_none());
    assert!(take(Some(BINDING), NOW + 1).is_none());
    start();
    assert!(take(None, NOW + 1).is_none());
    start();
    assert!(
        take(Some(BINDING), NOW + oidc_sign_in::PENDING_SECONDS).is_none(),
        "expired"
    );
}

#[test]
fn an_owner_session_needs_a_claimed_installation() {
    let (_dir, store) = store();
    assert_eq!(store.write(|tx| oidc_sign_in::owner_session(tx, NOW)).unwrap(), None);
    claimed(&store);
    let token = owner_sign_in(&store, "s1", "account-1", None);
    // Capped to the confirmed window, well inside the owner session's eight hours.
    assert_eq!(owner_expiry(&store, &token), Some(NOW + CONFIRMED));
    let audited: i64 = store
        .read(|db| -> Result<i64> {
            Ok(db.query_row(
                "SELECT count(*) FROM installation_audit WHERE action='owner-oidc-sign-in'",
                [],
                |row| row.get(0),
            )?)
        })
        .unwrap();
    assert_eq!(audited, 1);
}

#[test]
fn a_logout_token_ends_what_it_names_once() {
    let (_dir, store) = store();
    claimed(&store);
    let first = owner_sign_in(&store, "s1", "account-1", None);
    let second = owner_sign_in(&store, "s2", "account-2", None);
    let logout = Logout {
        issuer: ISSUER.into(),
        subject: Some("account-1".into()),
        sid: None,
        jti: "logout-1".into(),
        expires_at: NOW + 720,
    };
    assert_eq!(
        store.write(|tx| provider_sessions::logout(tx, &logout, NOW)).unwrap(),
        1
    );
    assert_eq!(owner_expiry(&store, &first), None);
    assert!(owner_expiry(&store, &second).is_some());
    // A replay acts no more, even on a sign-in made since.
    let again = owner_sign_in(&store, "s3", "account-1", None);
    assert_eq!(
        store.write(|tx| provider_sessions::logout(tx, &logout, NOW)).unwrap(),
        0
    );
    assert!(owner_expiry(&store, &again).is_some());
    // By provider session.
    let by_sid = Logout {
        subject: None,
        sid: Some("sid-account-2".into()),
        jti: "logout-2".into(),
        ..logout
    };
    assert_eq!(
        store.write(|tx| provider_sessions::logout(tx, &by_sid, NOW)).unwrap(),
        1
    );
    assert_eq!(owner_expiry(&store, &second), None);
}

#[test]
fn a_round_checks_what_is_due_and_ends_what_lapsed() {
    let (_dir, store) = store();
    claimed(&store);
    let checked = owner_sign_in(&store, "s1", "account-1", Some(b"sealed"));
    let unchecked = owner_sign_in(&store, "s2", "account-2", None);
    let due = |now| {
        store
            .write(|tx| provider_sessions::due(tx, now, CHECK, CONFIRMED, 50))
            .unwrap()
    };
    assert!(due(NOW + CHECK - 1).is_empty(), "not yet due");
    let found = due(NOW + CHECK);
    assert_eq!(found.len(), 1, "only a sign-in with a refresh token is asked about");
    assert_eq!(
        (found[0].id.as_str(), found[0].sealed.as_slice()),
        ("s1", b"sealed".as_slice())
    );
    // Confirmed as a reader now: the owner session ends, the window moves on.
    store
        .write(|tx| provider_sessions::confirmed(tx, "s1", "reader", Some(b"rotated"), NOW + CHECK, CONFIRMED))
        .unwrap();
    assert_eq!(owner_expiry(&store, &checked), None);
    // The unconfirmed sign-in lapses when the window runs out.
    assert_eq!(owner_expiry(&store, &unchecked), Some(NOW + CONFIRMED));
    let _ = due(NOW + CONFIRMED);
    assert_eq!(owner_expiry(&store, &unchecked), None);
    let left: Vec<String> = store
        .read(|db| -> Result<Vec<String>> {
            let mut statement = db.prepare("SELECT id FROM oidc_sign_in ORDER BY id")?;
            let rows = statement.query_map([], |row| row.get(0))?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        })
        .unwrap();
    // s1 has nothing left to end, so it is forgotten too.
    assert!(left.is_empty(), "{left:?}");
}
