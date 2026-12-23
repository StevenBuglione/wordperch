#![expect(clippy::expect_used, reason = "a database that can't be written fails the test")]

use wordperch_backup_storage::BackupStorage;
use wordperch_backup_storage_api::{Choices as _, Confirmed, Last, Opened, Place, Problem, Ready, Sent, Shown};
use wordperch_crypto::copies::SetKey;
use wordperch_crypto::tink::{Aead, Keyset};
use wordperch_store::{Connection, migrations};

fn database() -> Connection {
    let db = Connection::open_in_memory().expect("a database");
    for migration in migrations() {
        db.execute_batch(migration.sql).expect("a migration");
    }
    db
}

fn keys() -> Aead {
    Keyset::generate().and_then(|keyset| keyset.aead()).expect("a key")
}

fn place(bucket: &str) -> Place {
    Place {
        address: "https://storage.example".to_owned(),
        bucket: bucket.to_owned(),
        region: "synthetic-1".to_owned(),
        key_id: "SYNTHETICKEY".to_owned(),
        secret: "synthetic-secret".to_owned(),
    }
}

fn end(shown: &Shown) -> String {
    shown.0.end().to_string()
}

fn opened(db: &Connection, keys: &Aead) -> Opened {
    match BackupStorage::open(db, keys).expect("the settings") {
        Ready::On(opened) => *opened,
        other @ (Ready::Off | Ready::Locked) => unreachable!("{other:?}"),
    }
}

fn sent(number: i64, at: i64) -> Sent {
    Sent {
        last: Last {
            number,
            copy: format!("copy-{number}"),
            name: format!("wordperch-{number}"),
            made_at: at,
            sent_at: at + 5,
            bytes: 77,
        },
        earlier_gone: false,
    }
}

#[test]
fn nothing_is_copied_until_the_recovery_key_is_confirmed() {
    let (db, keys) = (database(), keys());
    assert_eq!(BackupStorage::status(&db).expect("nothing"), None);
    assert!(matches!(BackupStorage::open(&db, &keys).expect("nothing"), Ready::Off));
    assert_eq!(
        BackupStorage::confirm(&db, &keys, "ABCD", 1).expect("nothing"),
        Confirmed::NothingToConfirm
    );
    let first = BackupStorage::enter(&db, &keys, &place("one"))
        .expect("entered")
        .expect("a key");
    let status = BackupStorage::status(&db).expect("a status").expect("set up");
    assert_eq!((status.on, status.unconfirmed), (false, true));
    assert!(matches!(
        BackupStorage::open(&db, &keys).expect("unconfirmed"),
        Ready::Off
    ));
    let second = BackupStorage::enter(&db, &keys, &place("one"))
        .expect("entered")
        .expect("another key");
    assert_ne!(*first.0.written(), *second.0.written());
    assert_eq!(
        BackupStorage::confirm(&db, &keys, &end(&first), 1).expect("read"),
        Confirmed::Mistyped
    );
    let typed = format!(" {} ", end(&second).to_lowercase());
    assert_eq!(
        BackupStorage::confirm(&db, &keys, &typed, 1).expect("read"),
        Confirmed::Done
    );
    assert_eq!(
        BackupStorage::confirm(&db, &keys, &typed, 1).expect("read"),
        Confirmed::NothingToConfirm
    );
    let opened = opened(&db, &keys);
    assert_eq!(opened.place, place("one"));
    let made = SetKey::new(&second.0, &opened.set.id).expect("a key");
    assert_eq!(opened.set.key.as_bytes(), made.as_bytes());
    assert!(opened.former.is_empty());
}

#[test]
fn a_changed_key_keeps_the_copies_and_another_bucket_starts_over() {
    let (db, keys) = (database(), keys());
    let shown = BackupStorage::enter(&db, &keys, &place("one"))
        .expect("entered")
        .expect("a key");
    BackupStorage::confirm(&db, &keys, &end(&shown), 1).expect("confirmed");
    let set = opened(&db, &keys).set.id;
    assert_eq!(BackupStorage::begin(&db, &set, 9).expect("a number"), Some(1));
    assert_eq!(BackupStorage::begin(&db, "another", 9).expect("no number"), None);
    assert!(BackupStorage::sent(&db, &set, &sent(1, 100)).expect("kept"));
    assert!(!BackupStorage::sent(&db, "another", &sent(2, 100)).expect("not kept"));
    BackupStorage::failed(&db, Problem::KeyRefused, 200).expect("noted");
    BackupStorage::failed(&db, Problem::Unreachable, 300).expect("noted");
    let trouble = BackupStorage::status(&db)
        .expect("a status")
        .and_then(|status| status.trouble);
    let trouble = trouble.expect("trouble");
    assert_eq!((trouble.problem, trouble.since), (Problem::Unreachable, 200));

    let changed = Place {
        secret: "another secret".to_owned(),
        ..place("one")
    };
    assert!(BackupStorage::enter(&db, &keys, &changed).expect("entered").is_none());
    let status = BackupStorage::status(&db).expect("a status").expect("set up");
    assert_eq!((status.trouble, status.tried_at), (None, None));
    assert_eq!(status.last, Some(sent(1, 100).last));
    assert_eq!(opened(&db, &keys).place, changed);

    assert!(
        BackupStorage::enter(&db, &keys, &place("two"))
            .expect("entered")
            .is_none()
    );
    let status = BackupStorage::status(&db).expect("a status").expect("set up");
    assert_eq!(status.last, None);
    assert_eq!(opened(&db, &keys).set.id, set, "the recovery key stays the same");
    assert_eq!(
        BackupStorage::begin(&db, &set, 9).expect("a number"),
        Some(2),
        "numbers never start over"
    );
}

#[test]
fn a_new_recovery_key_replaces_the_old_one_once_it_is_confirmed() {
    let (db, keys) = (database(), keys());
    assert!(BackupStorage::renew(&db, &keys).expect("nothing to renew").is_none());
    let shown = BackupStorage::enter(&db, &keys, &place("one"))
        .expect("entered")
        .expect("a key");
    BackupStorage::confirm(&db, &keys, &end(&shown), 1).expect("confirmed");
    let before = opened(&db, &keys).set;
    let new = BackupStorage::renew(&db, &keys).expect("renewed").expect("a key");
    assert_eq!(
        opened(&db, &keys).set.id,
        before.id,
        "until then copies use the old key"
    );
    let gone = Sent {
        earlier_gone: true,
        ..sent(1, 100)
    };
    BackupStorage::sent(&db, &before.id, &gone).expect("kept");
    let status = BackupStorage::status(&db).expect("a status").expect("set up");
    assert_eq!((status.on, status.unconfirmed, status.gone_at), (true, true, Some(105)));
    assert_eq!(
        BackupStorage::confirm(&db, &keys, &end(&new), 2).expect("read"),
        Confirmed::Done
    );
    let now = opened(&db, &keys);
    assert_ne!(now.set.id, before.id);
    let former: Vec<&str> = now.former.iter().map(|set| set.id.as_str()).collect();
    assert_eq!(former, [before.id.as_str()]);
    let status = BackupStorage::status(&db).expect("a status").expect("set up");
    assert_eq!((status.last, status.gone_at), (None, None));
    BackupStorage::emptied(&db, &before.id).expect("removed");
    assert!(opened(&db, &keys).former.is_empty());
    BackupStorage::forget(&db).expect("turned off");
    assert_eq!(BackupStorage::status(&db).expect("nothing"), None);
}

#[test]
fn another_server_key_opens_nothing_and_no_key_is_stored_in_the_clear() {
    let (db, keys) = (database(), keys());
    let shown = BackupStorage::enter(&db, &keys, &place("one"))
        .expect("entered")
        .expect("a key");
    BackupStorage::confirm(&db, &keys, &end(&shown), 1).expect("confirmed");
    BackupStorage::renew(&db, &keys).expect("renewed");
    let another = Keyset::generate().and_then(|keyset| keyset.aead()).expect("a key");
    assert!(matches!(
        BackupStorage::open(&db, &another).expect("locked"),
        Ready::Locked
    ));
    assert_eq!(BackupStorage::place(&db, &another).expect("locked"), None);
    let dir = tempfile::tempdir().expect("a folder");
    let file = dir.path().join("copy.sqlite3");
    db.execute("VACUUM INTO ?", [file.to_str().expect("a path")])
        .expect("a copy");
    let bytes = std::fs::read(file).expect("a copy");
    let set = opened(&db, &keys).set;
    let hidden = [
        b"synthetic-secret".as_slice(),
        shown.0.written().as_bytes(),
        set.key.as_bytes(),
    ]
    .map(<[u8]>::to_vec);
    for secret in hidden {
        assert!(!bytes.windows(secret.len()).any(|part| part == secret));
    }
    let told = format!("{shown:?} {:?} {:?}", place("one"), opened(&db, &keys));
    assert!(
        !told.contains("synthetic-secret") && !told.contains(shown.0.written().as_str()),
        "{told}"
    );
}
