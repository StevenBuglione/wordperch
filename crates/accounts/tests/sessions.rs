#![expect(
    clippy::unwrap_used,
    reason = "the shared helpers fail the test the way a test would"
)]

#[path = "sessions/local.rs"]
mod standalone;

#[path = "sessions/crossing.rs"]
mod crossing;

#[path = "sessions/setup.rs"]
mod setup;

#[path = "sessions/lent.rs"]
mod lent;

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
    db.execute(
        "INSERT OR IGNORE INTO installation(singleton,id) VALUES (1,'test-installation')",
        [],
    )
    .unwrap();
    drop(db);
    let store = Store::open(&path).unwrap();
    (dir, store)
}

const NOTHING: display::Wishes = display::Wishes {
    ask_first: false,
    ai: display::Lending {
        on: false,
        by_use: None,
    },
};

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
fn a_remembered_owner_stays_for_thirty_days() {
    let (_dir, store) = store();
    let now = 1_000_000;
    issue(&store, false, now);
    let Claim::Success(session) = store
        .write(|tx| owner::claim(tx, CODE, "Owner", owner::Stay::Remembered, now))
        .unwrap()
    else {
        panic!()
    };
    let at = |seconds| {
        store
            .read(|db| owner::for_session(db, Some(&session), now + seconds))
            .unwrap()
    };
    assert_eq!(at(owner::REMEMBERED_SESSION_SECONDS - 1).as_deref(), Some("Owner"));
    assert_eq!(at(owner::REMEMBERED_SESSION_SECONDS), None);
}

#[test]
fn claims_once_then_recovers() {
    let (_dir, store) = store();
    let now = 1_000_000;
    let claim = |code: &str, name: &str, now| {
        store
            .write(|tx| owner::claim(tx, code, name, owner::Stay::Brief, now))
            .unwrap()
    };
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

#[test]
fn the_command_issues_codes_a_claim_redeems() {
    let (_dir, store) = store();
    let now = 1_000_000;
    let issue = |recovery| store.write(|tx| owner::issue(tx, recovery, now));
    assert_eq!(issue(true).unwrap_err().to_string(), "This installation has no owner.");
    let first = issue(false).unwrap();
    assert!(wordperch_accounts::token_shaped(&first), "{first}");
    assert_eq!(
        store
            .write(|tx| owner::claim(tx, &"b".repeat(43), "Owner", owner::Stay::Brief, now))
            .unwrap(),
        Claim::Invalid
    );
    let code = issue(false).unwrap();
    let (expiry, attempts, recovery): (i64, i64, i64) = store
        .read(|db| {
            db.query_row("SELECT expiry, attempts, recovery FROM bootstrap_challenge", [], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })
            .map_err(wordperch_accounts::Error::from)
        })
        .unwrap();
    assert_eq!((expiry, attempts, recovery), (now + 900, 0, 0));
    assert_eq!(
        store
            .write(|tx| owner::claim(tx, &first, "Owner", owner::Stay::Brief, now))
            .unwrap(),
        Claim::Invalid,
        "the new code replaced the first"
    );
    assert!(matches!(
        store
            .write(|tx| owner::claim(tx, &code, "Owner", owner::Stay::Brief, now))
            .unwrap(),
        Claim::Success(_)
    ));
    assert_eq!(issue(false).unwrap_err().to_string(), "An owner already exists.");
    let recovery = issue(true).unwrap();
    assert!(matches!(
        store
            .write(|tx| owner::claim(tx, &recovery, "Ignored", owner::Stay::Brief, now + 899))
            .unwrap(),
        Claim::Success(_)
    ));
    let audit: Vec<String> = store
        .read(|db| {
            let mut q = db.prepare("SELECT action FROM installation_audit ORDER BY id")?;
            let rows = q.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
            Ok::<_, wordperch_accounts::Error>(rows)
        })
        .unwrap();
    assert_eq!(
        audit,
        [
            "claim-issued",
            "claim-issued",
            "owner-established",
            "recovery-issued",
            "recovery-completed"
        ]
    );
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
fn reading_needs_a_live_session_with_a_library_and_moves_its_end_even_when_the_read_fails() {
    let (_dir, store) = store();
    let token = "t".repeat(43);
    let now = 2_000_000;
    let reading = |at: i64, asked: &str| {
        let mut ran = false;
        let found = reader::reading(&store, Some(asked), false, at, |_, grant, source| {
            ran = true;
            Ok((grant.id.clone(), source))
        });
        (ran, found.map(|(_, found)| found))
    };
    let refused = |at: i64, asked: &str| {
        let (ran, found) = reading(at, asked);
        !ran && matches!(found, Err(wordperch_accounts::Error::Failure("sign_in_required")))
    };
    let expiry = || -> i64 {
        store
            .read(|db| {
                Ok::<_, wordperch_accounts::Error>(db.query_row("SELECT expiry FROM reader_session", [], |r| r.get(0))?)
            })
            .unwrap()
    };
    reader_with_session(&store, &token, now + reader::SESSION_SECONDS);
    let (ran, found) = reading(now, &token);
    assert!(ran);
    assert_eq!(found.unwrap(), ("r1".to_owned(), "c1".to_owned()));
    assert!(refused(now, &"u".repeat(43)));
    assert!(refused(now + reader::SESSION_SECONDS, &token));
    let active = |change: &'static str| {
        store
            .write(|tx| Ok::<_, wordperch_accounts::Error>(tx.execute_batch(change)?))
            .unwrap();
    };
    active("CREATE TEMP TABLE was AS SELECT * FROM library_active_source; DELETE FROM library_active_source;");
    assert!(refused(now, &token));
    active("INSERT INTO library_active_source SELECT * FROM was;");
    assert!(reading(now, &token).0);

    let later = now + 86_401;
    let failed: Result<(_, ()), _> = reader::reading(&store, Some(&token), false, later, |_, _, _| {
        Err(wordperch_accounts::Error::Failure("book_not_found"))
    });
    assert!(matches!(
        failed,
        Err(wordperch_accounts::Error::Failure("book_not_found"))
    ));
    assert_eq!(expiry(), later + reader::SESSION_SECONDS);

    store
        .write(|tx| {
            tx.execute("UPDATE library_reader SET active=0", [])?;
            Ok::<_, wordperch_accounts::Error>(())
        })
        .unwrap();
    assert!(refused(later, &token));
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
        .write(|tx| display::approve(tx, "r1", &code.id, &code.code, NOTHING, now))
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

fn signed_in_owner(store: &Store, now: i64) -> String {
    issue(store, false, now);
    match store
        .write(|tx| owner::claim(tx, CODE, "Owner", owner::Stay::Brief, now))
        .unwrap()
    {
        Claim::Success(session) => session,
        other @ (Claim::Invalid | Claim::Unavailable | Claim::RateLimited) => unreachable!("claim failed: {other:?}"),
    }
}

#[test]
fn a_kavita_key_is_relinked_for_the_same_account() {
    use wordperch_accounts::{Error, kavita, upstream, vault};
    let (_dir, store) = store();
    let now = 2_000_000;
    let key = wordperch_crypto::tink::Keyset::generate().unwrap().aead().unwrap();
    let account = kavita::Account {
        id: "7",
        name: "ada",
        created: "2024-05-01T12:34:56Z",
    };
    let token = "k".repeat(43);
    reader_with_session(&store, &token, now + 900);
    store
        .write(|tx| {
            tx.execute("UPDATE library_reader SET upstream_created_utc=?", [account.created])?;
            Ok::<_, Error>(())
        })
        .unwrap();
    let current = || {
        store
            .read(|db| wordperch_accounts::local::profile(db, Some(&token), now))
            .unwrap()
    };
    let attach = |key_text: &str| {
        let grant = current();
        let link = kavita::VerifiedLink {
            connection: "c1",
            account: account.clone(),
            key: key_text,
        };
        store.write(|tx| kavita::attach(tx, &key, &grant, link, now))
    };
    attach("kavita-key-1").unwrap();
    let grant = reader::signed_in(&store, Some(&token), false, now).unwrap();
    let linked = store.read(|db| upstream::of_grant(db, &grant)).unwrap();
    assert!(kavita::same_account(&linked, &account));
    assert!(!kavita::same_account(
        &linked,
        &kavita::Account {
            id: "8",
            ..account.clone()
        }
    ));
    let elsewhere = kavita::Account {
        created: "2020-01-01T00:00:00Z",
        ..account.clone()
    };
    assert!(!kavita::same_account(&linked, &elsewhere));

    store
        .write(|tx| kavita::relink(tx, &key, &grant, "c1", "kavita-key-2", now))
        .unwrap();
    let kept = store
        .read(|db| vault::peek(db, &key, &grant.id, vault::KAVITA, false, now))
        .unwrap()
        .unwrap();
    assert_eq!(kept.as_str(), "kavita-key-2");
    let relinked = store.write(|tx| kavita::relink(tx, &key, &grant, "c1", "kavita-key-3", now));
    assert!(matches!(relinked, Err(Error::Failure("upstream_unavailable"))));
}

#[test]
fn removing_or_refusing_the_library_key_keeps_the_sign_in() {
    use wordperch_accounts::{Error, kavita, upstream};
    let (_dir, store) = store();
    let now = 2_000_000;
    let key = wordperch_crypto::tink::Keyset::generate().unwrap().aead().unwrap();
    let token = "k".repeat(43);
    reader_with_session(&store, &token, now + 900);
    let current = || {
        store
            .read(|db| wordperch_accounts::local::profile(db, Some(&token), now))
            .unwrap()
    };
    let attach = |key_text: &str| {
        let grant = current();
        let link = kavita::VerifiedLink {
            connection: "c1",
            account: kavita::Account {
                id: "7",
                name: "ada",
                created: "2024-05-01T12:34:56Z",
            },
            key: key_text,
        };
        store.write(|tx| kavita::attach(tx, &key, &grant, link, now))
    };
    attach("kavita-key-1").unwrap();
    let grant = reader::signed_in(&store, Some(&token), false, now).unwrap();
    let handle: String = store
        .read(|db| {
            Ok::<_, Error>(db.query_row(
                "SELECT handle FROM reader_credential WHERE principal_id=? AND provider='kavita'",
                [&grant.id],
                |r| r.get(0),
            )?)
        })
        .unwrap();
    store.write(|tx| kavita::unlink(tx, &grant.id, &handle, now)).unwrap();
    assert!(matches!(
        reader::signed_in(&store, Some(&token), false, now),
        Err(Error::Failure("sign_in_required"))
    ));
    assert_eq!(current().id, grant.id, "the reader stays signed in without the library");
    attach("kavita-key-4").unwrap();
    assert_eq!(
        reader::signed_in(&store, Some(&token), false, now).unwrap().id,
        grant.id
    );
    let linked = store.read(|db| upstream::of_grant(db, &current())).unwrap();
    let under_way = current();
    let ends = |grant: &reader::Grant| store.read(|db| reader::require_current(db, grant, "c1", now));
    ends(&under_way).unwrap();
    assert!(matches!(ends(&grant), Err(Error::Failure("upstream_unavailable"))));
    store.write(|tx| upstream::key_rejected(tx, &linked, now)).unwrap();
    assert!(matches!(ends(&under_way), Err(Error::Failure("upstream_key_rejected"))));
    assert_eq!(current().id, grant.id, "a refused key signs nobody out");
    let missing = store.write(|tx| kavita::unlink(tx, &grant.id, &handle, now));
    assert!(matches!(missing, Err(Error::Failure("credential_not_found"))));
}

fn recorded_kavita_key() -> (wordperch_crypto::tink::Aead, serde_json::Value) {
    use base64::Engine as _;
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/crypto/vectors.json");
    let vectors: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let keyset = base64::engine::general_purpose::STANDARD
        .decode(vectors.get("keyset").and_then(serde_json::Value::as_str).unwrap())
        .unwrap();
    let entry = vectors
        .get("aead")
        .and_then(serde_json::Value::as_array)
        .unwrap()
        .iter()
        .find(|e| e["use"] == "kavita-key")
        .unwrap()
        .clone();
    (wordperch_crypto::tink::Aead::from_keyset_bytes(&keyset).unwrap(), entry)
}

fn field<'a>(value: &'a serde_json::Value, name: &str) -> &'a str {
    value.get(name).and_then(serde_json::Value::as_str).unwrap()
}

fn seed_kavita_readers(store: &Store, aead: &wordperch_crypto::tink::Aead, entry: &serde_json::Value) -> Vec<u8> {
    use base64::Engine as _;
    use wordperch_accounts::Error;
    let context = entry.get("context").unwrap();
    let connection = field(context, "connection");
    let recorded_sealed = base64::engine::general_purpose::STANDARD
        .decode(field(entry, "ciphertext"))
        .unwrap();
    let rust_sealed = aead
        .encrypt(
            concat!("synthetic-", "kavita-key-b").as_bytes(),
            &wordperch_crypto::aad::kavita_key(connection, "reader-b", "13"),
        )
        .unwrap();
    let misplaced = aead
        .encrypt(
            b"synthetic-kavita-key-c",
            &wordperch_crypto::aad::kavita_key(connection, "reader-x", "14"),
        )
        .unwrap();
    store
        .write(|tx| {
            tx.execute(
                "INSERT INTO library_connection(id, generation, base_url) VALUES(?, 1, 'http://kavita.test')",
                [connection],
            )?;
            tx.execute("INSERT INTO library_active_source VALUES(1, ?)", [connection])?;
            let reader = "INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES(?,?,?,?,?,1)";
            tx.execute(reader, params![field(context, "reader"), connection, field(context, "upstream"), "ada", recorded_sealed])?;
            tx.execute(reader, params!["reader-b", connection, "13", "bea", rust_sealed])?;
            tx.execute(reader, params!["reader-c", connection, "14", "cal", misplaced])?;
            Ok::<_, Error>(())
        })
        .unwrap();
    misplaced
}

#[test]
fn legacy_kavita_keys_move_into_the_vault_and_unopened_ones_stay() {
    use base64::Engine as _;
    use wordperch_accounts::{Error, kavita, vault};
    let (_dir, store) = store();
    let now = 3_000_000;
    let (aead, entry) = recorded_kavita_key();
    let misplaced = seed_kavita_readers(&store, &aead, &entry);
    let moved = store.write(|tx| kavita::move_keys_into_vault(tx, &aead, now)).unwrap();
    assert_eq!(moved, 2);
    let row = |id: &str| {
        store
            .read(|db| {
                Ok::<_, Error>(db.query_row(
                    "SELECT key_ciphertext, key_in_vault FROM library_reader WHERE id=?",
                    [id],
                    |r| Ok((r.get::<_, Vec<u8>>(0)?, r.get::<_, i64>(1)?)),
                )?)
            })
            .unwrap()
    };
    let peek = |id: &str| {
        store
            .read(|db| vault::peek(db, &aead, id, vault::KAVITA, false, now))
            .unwrap()
            .map(|k| k.as_str().to_owned())
    };
    let recorded_key = String::from_utf8(
        base64::engine::general_purpose::STANDARD
            .decode(entry["plaintext"].as_str().unwrap())
            .unwrap(),
    )
    .unwrap();
    assert_eq!(peek("reader-a"), Some(recorded_key));
    assert_eq!(peek("reader-b").as_deref(), Some("synthetic-kavita-key-b"));
    for id in ["reader-a", "reader-b"] {
        let (generation, in_vault) = row(id);
        assert_eq!((generation.len(), in_vault), (32, 1), "{id}");
    }
    assert_eq!(row("reader-c"), (misplaced, 0), "a key that doesn't open stays");
    assert_eq!(peek("reader-c"), None);
    let actors: Vec<(String, String)> = store
        .read(|db| {
            let mut q = db.prepare("SELECT action, actor FROM credential_audit ORDER BY principal_id")?;
            let rows = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
            Ok::<_, Error>(rows.collect::<rusqlite::Result<_>>()?)
        })
        .unwrap();
    assert_eq!(actors, vec![("linked".to_owned(), "server".to_owned()); 2]);
    assert_eq!(
        store.write(|tx| kavita::move_keys_into_vault(tx, &aead, now)).unwrap(),
        0
    );
    assert_eq!(row("reader-c").1, 0);
}
