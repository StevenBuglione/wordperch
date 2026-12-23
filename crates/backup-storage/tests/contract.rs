#![expect(clippy::expect_used, reason = "a database that can't be written fails the test")]

use wordperch_backup_storage::BackupStorage;
use wordperch_backup_storage_api::{Choices as _, Place, Ready, Shown, backup_storage_choices_contract};
use wordperch_crypto::tink::{Aead, Keyset};
use wordperch_store::{Connection, Sqlite, migrations};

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

backup_storage_choices_contract!(Sqlite, BackupStorage, database());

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
    let Ready::On(opened) = BackupStorage::open(&db, &keys).expect("the settings") else {
        unreachable!("it is set up");
    };
    let set = &opened.set;
    let hidden = [
        b"synthetic-secret".as_slice(),
        shown.0.written().as_bytes(),
        set.key.as_bytes(),
    ]
    .map(<[u8]>::to_vec);
    for secret in hidden {
        assert!(!bytes.windows(secret.len()).any(|part| part == secret));
    }
    let told = format!("{shown:?} {:?} {:?}", place("one"), opened);
    assert!(
        !told.contains("synthetic-secret") && !told.contains(shown.0.written().as_str()),
        "{told}"
    );
}
