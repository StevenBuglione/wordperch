#![cfg(test)]

use workspace_hack as _;

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::Connection;
use wordperch_store::replace::{Access, applied, exchange, prepare_return};
use wordperch_store::snapshot::{self, Sources};
use wordperch_store::{DATABASE_FILE, Store, UPGRADE_COPY, migrations};

const ADA: &str = "
INSERT INTO library_connection(id, base_url) VALUES('source', 'https://library.invalid');
INSERT INTO library_reader(id, connection_id, upstream_id, name, key_ciphertext, active)
    VALUES('ada', 'source', 1, 'Ada', x'01', 1);
";
const BO: &str = "INSERT INTO library_reader(id, connection_id, upstream_id, name, key_ciphertext, active)
    VALUES('bo', 'source', 2, 'Bo', x'02', 1);
INSERT INTO reader_session(verifier, reader_id, expiry) VALUES(x'0A0A', 'ada', 4102444800);";

fn before() -> usize {
    migrations().len() - 1
}

struct Install {
    root: tempfile::TempDir,
}

impl Install {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        for folder in ["state", "assets/originals", "kept"] {
            fs::create_dir_all(root.path().join(folder)).unwrap();
        }
        common::migrated(&root.path().join("state"), before());
        let install = Self { root };
        install.db().execute_batch(ADA).unwrap();
        install
    }

    fn at(&self, name: &str) -> PathBuf {
        self.root.path().join(name)
    }

    fn state(&self) -> PathBuf {
        self.at("state")
    }

    fn db(&self) -> Connection {
        Connection::open(self.state().join(DATABASE_FILE)).unwrap()
    }

    fn back_up(&self) -> PathBuf {
        let target = self.at("backup");
        let store = Store::open(self.state().join(DATABASE_FILE)).unwrap();
        let assets = self.at("assets");
        let sources = Sources {
            assets: Some(&assets),
            earlier: Some(&assets),
        };
        snapshot::write_from(&store, &target, sources, &mut |_, _| true, &|| "now".to_owned()).unwrap();
        target
    }

    fn upgrade(&self) {
        let mut db = self.db();
        let rows = common::history();
        for (migration, row) in migrations().iter().zip(&rows).skip(before()) {
            common::apply(&mut db, migration, row);
        }
    }
}

fn version(path: &Path) -> String {
    applied(path).unwrap().unwrap().to_string()
}

fn readers(database: &Path) -> Vec<String> {
    Connection::open(database)
        .unwrap()
        .prepare("SELECT id FROM library_reader ORDER BY id")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

#[test]
fn the_older_database_returns_and_the_newer_one_is_kept_whole() {
    let install = Install::new();
    let older = version(&install.state());
    let backup = install.back_up();
    install.upgrade();
    let newer = version(&install.state());
    assert_ne!(older, newer);
    install.db().execute_batch(BO).unwrap();
    fs::write(install.state().join(UPGRADE_COPY), "left over").unwrap();
    prepare_return(
        &install.state(),
        &install.at("assets"),
        &backup,
        &install.at("ready"),
        Access::AsBackedUp,
    )
    .unwrap();
    assert_eq!(version(&install.state()), newer, "preparing changes nothing");
    exchange(
        &install.state(),
        &install.at("ready").join(DATABASE_FILE),
        &install.at("kept"),
    )
    .unwrap();
    assert_eq!(version(&install.state()), older);
    assert_eq!(readers(&install.state().join(DATABASE_FILE)), ["ada"]);
    assert_eq!(readers(&install.at("kept").join(DATABASE_FILE)), ["ada", "bo"]);
    let signed_in: i64 = install
        .db()
        .query_row("SELECT count(*) FROM reader_session WHERE reader_id='ada'", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(signed_in, 1, "a device that signed in after the backup stays signed in");
    assert_eq!(version(&install.at("kept")), newer);
    assert!(!install.state().join(UPGRADE_COPY).exists());
}

#[test]
fn a_damaged_backup_never_replaces_the_database() {
    let install = Install::new();
    let backup = install.back_up();
    install.upgrade();
    let newer = version(&install.state());
    let file = backup.join(DATABASE_FILE);
    let mut bytes = fs::read(&file).unwrap();
    let middle = bytes.len() / 2;
    bytes[middle] ^= 1;
    fs::write(&file, bytes).unwrap();
    prepare_return(
        &install.state(),
        &install.at("assets"),
        &backup,
        &install.at("ready"),
        Access::AsBackedUp,
    )
    .unwrap_err();
    assert!(!install.at("ready").exists());
    assert_eq!(version(&install.state()), newer);
}

#[test]
fn going_back_keeps_where_encrypted_copies_go() {
    let install = Install::new();
    install.upgrade();
    let storage =
        "INSERT INTO backup_storage(singleton, address, bucket, region, key_id, secret, set_id, set_key, number)
        VALUES(1, 'https://storage.invalid', 'books', 'here', 'id', x'01', 'set', x'02', ";
    install.db().execute_batch(&format!("{storage}4)")).unwrap();
    let backup = install.back_up();
    install
        .db()
        .execute_batch("UPDATE backup_storage SET number=9")
        .unwrap();
    prepare_return(
        &install.state(),
        &install.at("assets"),
        &backup,
        &install.at("ready"),
        Access::AsBackedUp,
    )
    .unwrap();
    let number = |file: PathBuf| -> Option<i64> {
        Connection::open(file)
            .unwrap()
            .query_row("SELECT max(number) FROM backup_storage", [], |row| row.get(0))
            .unwrap()
    };
    assert_eq!(number(backup.join(DATABASE_FILE)), None, "a backup never holds it");
    assert_eq!(number(install.at("ready").join(DATABASE_FILE)), Some(9));
}

#[test]
fn no_database_has_no_version() {
    let empty = tempfile::tempdir().unwrap();
    assert!(applied(empty.path()).unwrap().is_none());
}

#[test]
fn a_database_in_use_is_never_exchanged() {
    let install = Install::new();
    let backup = install.back_up();
    install.upgrade();
    let newer = version(&install.state());
    prepare_return(
        &install.state(),
        &install.at("assets"),
        &backup,
        &install.at("ready"),
        Access::AsBackedUp,
    )
    .unwrap();
    let ready = install.at("ready").join(DATABASE_FILE);
    let server = install.db();
    server
        .execute_batch("PRAGMA journal_mode=WAL; BEGIN IMMEDIATE;")
        .unwrap();
    exchange(&install.state(), &ready, &install.at("kept")).unwrap_err();
    server.execute_batch("COMMIT;").unwrap();
    drop(server);
    assert_eq!(version(&install.state()), newer);
    assert!(!install.at("kept").join(DATABASE_FILE).exists());
}

#[test]
fn a_damaged_database_still_gives_way_and_is_kept() {
    let install = Install::new();
    let older = version(&install.state());
    let backup = install.back_up();
    prepare_return(
        &install.state(),
        &install.at("assets"),
        &backup,
        &install.at("ready"),
        Access::AsBackedUp,
    )
    .unwrap();
    let ready = install.at("ready").join(DATABASE_FILE);
    fs::write(
        install.state().join(DATABASE_FILE),
        "not a database, but longer than a header would be",
    )
    .unwrap();
    exchange(&install.state(), &ready, &install.at("kept")).unwrap();
    assert_eq!(version(&install.state()), older);
    assert!(
        fs::read_to_string(install.at("kept").join(DATABASE_FILE))
            .unwrap()
            .starts_with("not a database")
    );
}

#[test]
fn a_server_that_takes_its_data_back_keeps_every_door_that_was_closed_since() {
    let install = Install::new();
    let account = |reader: &str, password: &str| {
        format!(
            "INSERT INTO reader_account(principal_id,username,password_hash,recovery_verifier,changed_at,legacy_sign_in)
             VALUES('{reader}','{reader}','{password}',randomblob(32),1,0);"
        )
    };
    install
        .db()
        .execute_batch(&format!(
            "{BO}
             INSERT INTO library_reader(id, connection_id, upstream_id, name, key_ciphertext, active)
                 VALUES('cy', 'source', 3, 'Cy', x'03', 1);
             {}{}{}
             INSERT INTO account_invitation(verifier,username,expires_at) VALUES(randomblob(32),'dee',4102444800);
             INSERT INTO reader_oidc_identity(issuer,subject,principal_id,role,linked_at) VALUES
                 ('https://id.invalid','a','ada','administrator',1),('https://id.invalid','c','cy','reader',1);
             INSERT INTO display_device(id,principal_id,name,verifier,expires_at)
                 VALUES('tv','ada','TV',x'0B',4102444800);
             INSERT INTO admin_account(principal_id,linked_at) VALUES('ada',1),('bo',1);",
            account("ada", "then"),
            account("bo", "same"),
            account("cy", "gone"),
        ))
        .unwrap();
    let backup = install.back_up();
    install.upgrade();
    install
        .db()
        .execute_batch(
            "PRAGMA foreign_keys=ON;
             UPDATE reader_account SET password_hash='now', recovery_verifier=x'0101010101010101010101010101010101010101010101010101010101010101' WHERE principal_id='ada';
             UPDATE library_reader SET active=0 WHERE id='cy';
             DELETE FROM reader_session; DELETE FROM display_device; DELETE FROM account_invitation;
             DELETE FROM admin_account WHERE principal_id='bo';
             UPDATE reader_oidc_identity SET role='reader' WHERE subject='a';
             DELETE FROM reader_oidc_identity WHERE subject='c';",
        )
        .unwrap();
    let ready = install.at("ready");
    let effects = prepare_return(
        &install.state(),
        &install.at("assets"),
        &backup,
        &ready,
        Access::AsToday,
    )
    .unwrap();
    assert!(effects.access_kept);
    assert_eq!(effects.passwords, Some(Vec::new()), "no password went back");
    let db = Connection::open(ready.join(DATABASE_FILE)).unwrap();
    let say = |asked: &str| -> String { db.query_row(asked, [], |row| row.get(0)).unwrap() };
    let passwords =
        "SELECT group_concat(principal_id||':'||password_hash) FROM (SELECT * FROM reader_account ORDER BY 1)";
    assert!(say(passwords).starts_with("ada:now,bo:same"), "{}", say(passwords));
    assert_eq!(say("SELECT group_concat(id) FROM library_reader WHERE active=0"), "cy");
    assert_eq!(say("SELECT group_concat(principal_id) FROM admin_account"), "ada");
    assert_eq!(
        say("SELECT group_concat(subject||':'||role) FROM reader_oidc_identity"),
        "a:reader"
    );
    for table in ["reader_session", "display_device", "account_invitation"] {
        assert_eq!(say(&format!("SELECT count(*)||'' FROM {table}")), "0", "{table}");
    }
}
