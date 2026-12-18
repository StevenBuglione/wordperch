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

/// `wordperch admin claim|recover` (Kotlin `Store.issue`): a code only for the state it fits, which a claim then
/// redeems, each issue audited; a new code replaces the last and its attempts.
#[test]
fn the_command_issues_codes_a_claim_redeems() {
    let (_dir, store) = store();
    let now = 1_000_000;
    let issue = |recovery| store.write(|tx| owner::issue(tx, recovery, now));
    assert_eq!(
        issue(true).unwrap_err().to_string(),
        "This installation has no owner. Use admin claim."
    );
    let first = issue(false).unwrap();
    assert!(wordperch_accounts::token_shaped(&first), "{first}");
    assert_eq!(
        store
            .write(|tx| owner::claim(tx, &"b".repeat(43), "Owner", now))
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
        store.write(|tx| owner::claim(tx, &first, "Owner", now)).unwrap(),
        Claim::Invalid,
        "the new code replaced the first"
    );
    assert!(matches!(
        store.write(|tx| owner::claim(tx, &code, "Owner", now)).unwrap(),
        Claim::Success(_)
    ));
    assert_eq!(
        issue(false).unwrap_err().to_string(),
        "An owner already exists. Use admin recover."
    );
    let recovery = issue(true).unwrap();
    assert!(matches!(
        store
            .write(|tx| owner::claim(tx, &recovery, "Ignored", now + 899))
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

fn library(store: &Store) {
    store
        .write(|tx| {
            tx.execute_batch(
                "INSERT INTO library_connection(id, generation, base_url) VALUES('c1', 1, 'http://kavita.test');
                 INSERT INTO library_active_source VALUES(1, 'c1');",
            )?;
            Ok::<_, wordperch_accounts::Error>(())
        })
        .unwrap();
}

fn signed_in_owner(store: &Store, now: i64) -> String {
    issue(store, false, now);
    match store.write(|tx| owner::claim(tx, CODE, "Owner", now)).unwrap() {
        Claim::Success(session) => session,
        other => panic!("claim failed: {other:?}"),
    }
}

#[test]
fn invitations_admit_one_account_each() {
    use wordperch_accounts::{Error, invitations, kavita, vault};
    let (_dir, store) = store();
    let now = 2_000_000;
    library(&store);
    let session = signed_in_owner(&store, now);
    let invite = |name: &str, who: Option<&str>| store.write(|tx| invitations::invite(tx, who, "c1", name, now));
    assert!(matches!(invite("someone", None), Err(Error::Failure("owner_required"))));
    let first = invite("ada", Some(&session)).unwrap();
    assert_eq!(first.expires_at, now + 3600);
    // Inviting the same account again replaces its code.
    let again = invite("ada", Some(&session)).unwrap();
    assert_ne!(first.code, again.code);
    // Ada's own counts: nineteen more make twenty outstanding.
    for i in 0..19 {
        invite(&format!("reader{i}"), Some(&session)).unwrap();
    }
    assert!(matches!(
        invite("one-too-many", Some(&session)),
        Err(Error::Failure("invitation_limit"))
    ));

    let key = wordperch_crypto::tink::Keyset::generate().unwrap().aead().unwrap();
    let account = kavita::Account {
        id: "42",
        name: "ada",
        created: "2024-05-01T12:34:56Z",
    };
    let closed = kavita::Admission {
        invitation: None,
        owner: false,
        open: false,
    };
    let sign_in = |code: Option<&str>, admission: kavita::Admission<'_>| {
        store.write(|tx| {
            kavita::sign_in(
                tx,
                &key,
                "kavita-key-1",
                &account,
                kavita::Admission {
                    invitation: code,
                    ..admission
                },
                now,
            )
        })
    };
    assert!(matches!(
        sign_in(None, closed),
        Err(Error::Failure("reader_admission_closed"))
    ));
    assert!(matches!(
        sign_in(Some(&first.code), closed),
        Err(Error::Failure("invitation_invalid_or_expired"))
    ));
    let token = sign_in(Some(&again.code), closed).unwrap();
    assert!(matches!(
        sign_in(Some(&again.code), closed),
        Err(Error::Failure("invitation_invalid_or_expired"))
    ));
    // Known now: the same account signs in again without an invitation, and its key is in the vault.
    let second = sign_in(None, closed).unwrap();
    assert_ne!(token, second);
    let reader: String = store
        .read(|db| {
            Ok::<_, Error>(db.query_row("SELECT id FROM library_reader WHERE upstream_id='42'", [], |r| r.get(0))?)
        })
        .unwrap();
    let kept = store
        .read(|db| vault::peek(db, &key, &reader, vault::KAVITA, false, now))
        .unwrap()
        .unwrap();
    assert_eq!(kept.as_str(), "kavita-key-1");
    // Another account claiming the same Kavita id is refused.
    let stranger = kavita::Account {
        created: "2020-01-01T00:00:00Z",
        ..account.clone()
    };
    let refused = store.write(|tx| kavita::sign_in(tx, &key, "kavita-key-2", &stranger, closed, now));
    assert!(matches!(refused, Err(Error::Failure("upstream_identity_changed"))));
}

#[test]
fn a_kavita_key_is_relinked_for_the_same_account_and_unlinked_with_every_session() {
    use wordperch_accounts::{Error, kavita, upstream, vault};
    let (_dir, store) = store();
    let now = 2_000_000;
    library(&store);
    let key = wordperch_crypto::tink::Keyset::generate().unwrap().aead().unwrap();
    let account = kavita::Account {
        id: "42",
        name: "ada",
        created: "2024-05-01T12:34:56Z",
    };
    let open = kavita::Admission {
        invitation: None,
        owner: false,
        open: true,
    };
    let token = store
        .write(|tx| kavita::sign_in(tx, &key, "kavita-key-1", &account, open, now))
        .unwrap();
    let grant = reader::signed_in(&store, Some(&token), false, now).unwrap();
    let linked = store.read(|db| upstream::of_grant(db, &grant)).unwrap();
    assert!(kavita::same_account(&linked, &account));
    assert!(!kavita::same_account(
        &linked,
        &kavita::Account {
            id: "43",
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
    // A new link generation: the old grant is no longer current, the session still is.
    let relinked = store.write(|tx| kavita::relink(tx, &key, &grant, "c1", "kavita-key-3", now));
    assert!(matches!(relinked, Err(Error::Failure("sign_in_required"))));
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
    let missing = store.write(|tx| kavita::unlink(tx, &grant.id, &handle, now));
    assert!(matches!(missing, Err(Error::Failure("credential_not_found"))));
}

#[test]
fn setup_tracks_the_household() {
    use wordperch_accounts::household::{self, Change};
    let (_dir, store) = store();
    let states = |p: &household::Progress| p.steps.iter().map(|s| s.state).collect::<Vec<_>>();
    let progress = store.read(household::progress).unwrap();
    assert_eq!(states(&progress), ["done", "todo", "todo", "todo", "todo"]);
    assert_eq!(progress.next, Some("library"));
    let change = |step: Option<&str>, action: &str| {
        let change = Change {
            step: step.map(str::to_owned),
            action: action.to_owned(),
        };
        store.write(|tx| household::change(tx, &change))
    };
    let skipped = change(Some("library"), "skip").unwrap();
    assert_eq!(states(&skipped), ["done", "skipped", "skipped", "skipped", "skipped"]);
    assert!(change(Some("owner"), "skip").is_err());
    assert!(change(Some("invite"), "done").is_err());
    library(&store);
    let resumed = change(Some("library"), "resume").unwrap();
    assert_eq!(states(&resumed), ["done", "done", "todo", "todo", "todo"]);
    let seen = change(Some("preview"), "done").unwrap();
    assert_eq!(seen.next, Some("invite"));
    let stored: String = store
        .read(|db| {
            Ok::<_, wordperch_accounts::Error>(db.query_row(
                "SELECT value FROM server_setting WHERE name='setup_progress'",
                [],
                |r| r.get(0),
            )?)
        })
        .unwrap();
    assert_eq!(stored, r#"{"skipped":[],"seen":["preview"],"dismissed":false}"#);
}

/// The Kotlin server's `kavita-key` vector (`tests/fixtures/crypto/vectors.json`, made by `CryptoVectorsTest` with a
/// throwaway keyset): the installation key and one key sealed in `library_reader` as servers before #91 sealed it.
fn kotlin_sealed_kavita_key() -> (wordperch_crypto::tink::Aead, serde_json::Value) {
    use base64::Engine as _;
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/crypto/vectors.json");
    let vectors: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let keyset = base64::engine::general_purpose::STANDARD
        .decode(vectors["keyset"].as_str().unwrap())
        .unwrap();
    let entry = vectors["aead"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["use"] == "kavita-key")
        .unwrap()
        .clone();
    (wordperch_crypto::tink::Aead::from_keyset_bytes(&keyset).unwrap(), entry)
}

/// `Library.moveKeysIntoVault`: a Kotlin-sealed key and a Rust-sealed one move into their readers' vaults, audited
/// as the server's, with a random link generation in their place; one that doesn't open stays; a second start moves
/// nothing.
#[test]
fn legacy_kavita_keys_move_into_the_vault_and_unopened_ones_stay() {
    use base64::Engine as _;
    use wordperch_accounts::{Error, kavita, vault};
    let (_dir, store) = store();
    let now = 3_000_000;
    let (aead, entry) = kotlin_sealed_kavita_key();
    let context = &entry["context"];
    let connection = context["connection"].as_str().unwrap();
    let kotlin_sealed = base64::engine::general_purpose::STANDARD
        .decode(entry["ciphertext"].as_str().unwrap())
        .unwrap();
    let rust_sealed = aead
        .encrypt(
            concat!("synthetic-", "kavita-key-b").as_bytes(),
            &wordperch_crypto::aad::kavita_key(connection, "reader-b", "13"),
        )
        .unwrap();
    // Sealed for another reader: it doesn't open for reader-c.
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
            tx.execute(reader, params![context["reader"].as_str().unwrap(), connection, context["upstream"].as_str().unwrap(), "ada", kotlin_sealed])?;
            tx.execute(reader, params!["reader-b", connection, "13", "bea", rust_sealed])?;
            tx.execute(reader, params!["reader-c", connection, "14", "cal", misplaced])?;
            Ok::<_, Error>(())
        })
        .unwrap();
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
    let kotlin_key = String::from_utf8(
        base64::engine::general_purpose::STANDARD
            .decode(entry["plaintext"].as_str().unwrap())
            .unwrap(),
    )
    .unwrap();
    assert_eq!(peek("reader-a"), Some(kotlin_key));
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
