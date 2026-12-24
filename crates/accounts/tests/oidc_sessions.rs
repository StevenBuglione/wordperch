#![expect(
    clippy::unwrap_used,
    reason = "the shared helpers fail the test the way a test would"
)]

use rusqlite::{Connection, OptionalExtension as _};
use wordperch_accounts::oidc::{Identity, Logout};
use wordperch_accounts::outside::{self, Opening};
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

const BINDING: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const STATE: &str = "ccccccccccccccccccccccccccccccccccccccccccc";
const NOW: i64 = 1_800_000_000;
const ISSUER: &str = "https://id.example.test";
const CHECK: i64 = 900;
const CONFIRMED: i64 = 3600;

fn reader(store: &Store, id: &str) {
    store
        .write(|tx| {
            tx.execute(
                "INSERT INTO library_connection(id, generation, base_url) VALUES('c1', 1, 'http://library.test')
                 ON CONFLICT DO NOTHING",
                [],
            )?;
            tx.execute(
                "INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active)
                 VALUES(?1,'c1',?1,?1,x'01',1)",
                [id],
            )?;
            tx.execute(
                "INSERT INTO reader_account(principal_id, username, password_hash, recovery_verifier, changed_at, legacy_sign_in)
                 VALUES(?1, ?1, 'unused', randomblob(32), 1, 1)",
                [id],
            )?;
            outside::link(tx, id, &identity(id), "reader", NOW)?;
            Ok::<_, wordperch_accounts::Error>(())
        })
        .unwrap();
}

fn identity(subject: &str) -> Identity {
    Identity {
        issuer: ISSUER.into(),
        subject: subject.into(),
        role: Some("reader"),
        sid: Some(format!("sid-{subject}")),
        refresh_token: None,
        groups: Vec::new(),
    }
}

fn sign_in(store: &Store, id: &str, subject: &str, sealed: Option<&[u8]>) -> String {
    store
        .write(|tx| -> Result<String> {
            let opened = outside::open(tx, &identity(subject), "reader", NOW)?;
            let Opening::Opened { principal, token } = opened else {
                unreachable!("a linked identity opens its account")
            };
            provider_sessions::record(
                tx,
                provider_sessions::SignIn {
                    id,
                    identity: &identity(subject),
                    role: "reader",
                    principal: &principal,
                    token: &token,
                    sealed,
                },
                NOW,
                CONFIRMED,
            )?;
            Ok(token)
        })
        .unwrap()
}

fn expiry(store: &Store, token: &str) -> Option<i64> {
    store
        .read(|db| -> Result<Option<i64>> {
            Ok(db
                .query_row(
                    "SELECT expiry FROM reader_session WHERE verifier=?",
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
            .write(|tx| {
                let started = oidc_sign_in::Started {
                    state: STATE,
                    binding: BINDING,
                    code_verifier: "verifier",
                    nonce: "nonce",
                    principal: None,
                };
                oidc_sign_in::start(tx, started, NOW)
            })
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
fn an_outside_sign_in_never_opens_the_server() {
    let (_dir, store) = store();
    reader(&store, "account-1");
    let token = sign_in(&store, "s1", "account-1", None);
    assert_eq!(expiry(&store, &token), Some(NOW + CONFIRMED));
    let opened: i64 = store
        .read(|db| -> Result<i64> { Ok(db.query_row("SELECT count(*) FROM admin_session", [], |row| row.get(0))?) })
        .unwrap();
    assert_eq!(opened, 0);
}

#[test]
fn a_logout_token_ends_what_it_names_once() {
    let (_dir, store) = store();
    reader(&store, "account-1");
    reader(&store, "account-2");
    let first = sign_in(&store, "s1", "account-1", None);
    let second = sign_in(&store, "s2", "account-2", None);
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
    assert_eq!(expiry(&store, &first), None);
    assert!(expiry(&store, &second).is_some());
    let again = sign_in(&store, "s3", "account-1", None);
    assert_eq!(
        store.write(|tx| provider_sessions::logout(tx, &logout, NOW)).unwrap(),
        0
    );
    assert!(expiry(&store, &again).is_some());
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
    assert_eq!(expiry(&store, &second), None);
}

#[test]
fn a_round_checks_what_is_due_and_ends_what_lapsed() {
    let (_dir, store) = store();
    reader(&store, "account-1");
    reader(&store, "account-2");
    let checked = sign_in(&store, "s1", "account-1", Some(b"sealed"));
    let unchecked = sign_in(&store, "s2", "account-2", None);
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
    store
        .write(|tx| provider_sessions::confirmed(tx, "s1", "reader", Some(b"rotated"), NOW + CHECK, CONFIRMED))
        .unwrap();
    assert_eq!(expiry(&store, &checked), Some(NOW + CHECK + CONFIRMED));
    assert_eq!(expiry(&store, &unchecked), Some(NOW + CONFIRMED));
    drop(due(NOW + CONFIRMED));
    assert_eq!(expiry(&store, &unchecked), None);
    let left: Vec<String> = store
        .read(|db| -> Result<Vec<String>> {
            let mut statement = db.prepare("SELECT id FROM oidc_sign_in ORDER BY id")?;
            let rows = statement.query_map([], |row| row.get(0))?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        })
        .unwrap();
    assert_eq!(left, ["s1"]);
}
