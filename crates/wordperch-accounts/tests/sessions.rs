//! Accounts against the real schema: every migration applied in order, as Flyway applies them.
#![allow(
    clippy::unwrap_used,
    reason = "the shared helpers fail the test the way a test would"
)]

use rusqlite::{Connection, params};
use wordperch_accounts::owner::{self, Claim};
use wordperch_accounts::{display, reader};
use wordperch_crypto::tokens::verifier;
use wordperch_store::{DATABASE_FILE, Store, migrations};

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
    // Kotlin's Store adds the installation's row when it first opens the database.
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

fn issue(store: &Store, recovery: bool, now: i64) {
    store
        .write(|tx| {
            tx.execute(
                "INSERT INTO bootstrap_challenge VALUES(1, ?, ?, 0, ?) ON CONFLICT(singleton) DO UPDATE SET
                 verifier=excluded.verifier, expiry=excluded.expiry, recovery=excluded.recovery, attempts=0",
                params![verifier(CODE).as_slice(), now + 900, recovery],
            )?;
            Ok::<_, wordperch_accounts::Error>(())
        })
        .unwrap();
}

#[test]
fn claims_once_then_recovers() {
    let (_dir, store) = store();
    let now = 1_000_000;
    let claim = |code: &str, name: &str, now| store.write(|tx| owner::claim(tx, code, name, now)).unwrap();
    assert_eq!(claim(CODE, "Owner", now), Claim::Invalid, "no code issued");
    issue(&store, false, now);
    for _ in 0..10 {
        assert_eq!(claim(&"b".repeat(43), "Owner", now), Claim::Invalid);
    }
    assert_eq!(claim(CODE, "Owner", now), Claim::RateLimited, "ten wrong attempts");
    issue(&store, false, now);
    let Claim::Success(session) = claim(CODE, "Owner", now) else {
        panic!()
    };
    let name = store.read(|db| owner::for_session(db, Some(&session), now)).unwrap();
    assert_eq!(name.as_deref(), Some("Owner"));
    assert_eq!(
        store
            .read(|db| owner::for_session(db, Some(&session), now + owner::SESSION_SECONDS))
            .unwrap(),
        None
    );
    assert_eq!(
        claim(CODE, "Other", now),
        Claim::Unavailable,
        "claimed, and no recovery issued"
    );
    // Recovery keeps the owner's name and ends every owner session.
    issue(&store, true, now);
    let Claim::Success(recovered) = claim(CODE, "Ignored", now) else {
        panic!()
    };
    assert_eq!(
        store.read(|db| owner::for_session(db, Some(&session), now)).unwrap(),
        None
    );
    assert_eq!(
        store
            .read(|db| owner::for_session(db, Some(&recovered), now))
            .unwrap()
            .as_deref(),
        Some("Owner")
    );
    let audit: Vec<String> = store
        .read(|db| {
            let mut q = db.prepare("SELECT action FROM installation_audit ORDER BY id")?;
            let rows = q.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
            Ok::<_, wordperch_accounts::Error>(rows)
        })
        .unwrap();
    assert_eq!(audit, ["owner-established", "recovery-completed"]);
}

fn reader_with_session(store: &Store, token: &str, expiry: i64) {
    store
        .write(|tx| {
            tx.execute_batch(
                "INSERT INTO library_connection(id, generation, base_url) VALUES('c1', 1, 'http://kavita.test');
                 INSERT INTO library_active_source VALUES(1, 'c1');",
            )?;
            tx.execute(
                "INSERT INTO library_reader(id, connection_id, upstream_id, name, key_ciphertext, active) VALUES('r1','c1','7','Reader',x'01',1)",
                [],
            )?;
            tx.execute("INSERT INTO reader_session VALUES(?,?,?)", params![verifier(token).as_slice(), "r1", expiry])?;
            Ok::<_, wordperch_accounts::Error>(())
        })
        .unwrap();
}

#[test]
fn a_used_session_moves_its_end_at_most_daily() {
    let (_dir, store) = store();
    let token = "t".repeat(43);
    let now = 2_000_000;
    reader_with_session(&store, &token, now + reader::SESSION_SECONDS);
    let grant = store.read(|db| reader::grant(db, Some(&token), "c1", now)).unwrap();
    assert!(!grant.renew, "renewed under a day ago");
    let later = now + 86_401;
    let grant = store.read(|db| reader::grant(db, Some(&token), "c1", later)).unwrap();
    assert!(grant.renew);
    assert!(store.write(|tx| reader::renew(tx, &grant.digest, later)).unwrap());
    let expiry: i64 = store
        .read(|db| {
            Ok::<_, wordperch_accounts::Error>(db.query_row("SELECT expiry FROM reader_session", [], |r| r.get(0))?)
        })
        .unwrap();
    assert_eq!(expiry, later + reader::SESSION_SECONDS);
    assert!(store.read(|db| reader::still_current(db, &grant, "c1", later)).unwrap());
    // Past its end the session signs nobody in.
    let err = store
        .read(|db| reader::grant(db, Some(&token), "c1", expiry))
        .unwrap_err();
    assert!(matches!(err, wordperch_accounts::Error::Failure("sign_in_required")));
    assert_eq!(
        store.write(|tx| reader::sign_out(tx, &token)).unwrap().as_deref(),
        Some("r1")
    );
}

#[test]
fn a_tv_pairs_once_and_replays_its_exchange() {
    let (_dir, store) = store();
    let now = 3_000_000;
    reader_with_session(&store, &"t".repeat(43), now + 100);
    let code = store.write(|tx| display::create(tx, "TV", now)).unwrap();
    assert!(matches!(
        store.write(|tx| display::redeem(tx, &code.id, &code.proof, now)),
        Err(wordperch_accounts::Error::Failure("display_pairing_pending"))
    ));
    store
        .write(|tx| display::approve(tx, "r1", &code.id, &code.code, now))
        .unwrap();
    let (first, token) = store
        .write(|tx| display::redeem(tx, &code.id, &code.proof, now))
        .unwrap();
    let (again, replayed) = store
        .write(|tx| display::redeem(tx, &code.id, &code.proof, now + 60))
        .unwrap();
    assert_eq!(first.id, again.id);
    assert_ne!(token, replayed);
    assert!(
        store.read(|db| display::current(db, &token, now)).is_err(),
        "the replay replaced the first token"
    );
    let current = store.read(|db| display::current(db, &replayed, now)).unwrap();
    assert_eq!(current.permissions.map(|p| p.download), Some(true));
    assert!(
        store
            .write(|tx| display::redeem(tx, &code.id, &code.proof, now + 121))
            .is_err(),
        "the replay window ended"
    );
}
