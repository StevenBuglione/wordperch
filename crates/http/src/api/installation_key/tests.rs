use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _, symlink};
use std::path::PathBuf;
use std::sync::Barrier;

use super::*;
use crate::api::served::tests::migrated;

struct Install {
    dir: tempfile::TempDir,
    db: Connection,
}

impl Install {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let db = migrated(dir.path());
        Self { dir, db }
    }

    fn with_sealed_data() -> Self {
        let install = Self::new();
        install
            .db
            .execute(
                "INSERT INTO server_secret(name,ciphertext,updated_at) VALUES('oidc.client_secret',X'01',0)",
                [],
            )
            .unwrap();
        install
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    fn prepare(&self, key: &Path) -> Prepared {
        prepare(self.dir.path(), key)
    }

    fn state(&self, key: &Path) -> KeyState {
        state(Some(key), &self.db).unwrap()
    }

    fn drafts(&self) -> usize {
        fs::read_dir(self.dir.path())
            .unwrap()
            .filter(|entry| {
                entry
                    .as_ref()
                    .unwrap()
                    .file_name()
                    .to_string_lossy()
                    .starts_with(".wordperch-key-")
            })
            .count()
    }
}

#[test]
fn a_new_server_makes_its_key_where_it_was_told_and_keeps_it() {
    let install = Install::new();
    let key = install.path("chosen.tink");
    assert_eq!(install.state(&key), KeyState::Unavailable);
    assert_eq!(install.prepare(&key), Prepared::Made);
    assert_eq!(fs::metadata(&key).unwrap().mode() & 0o777, 0o600);
    assert_eq!(install.state(&key), KeyState::Ready);
    let first = fs::read(&key).unwrap();
    assert_eq!(install.prepare(&key), Prepared::Kept);
    assert_eq!(fs::read(&key).unwrap(), first);
    assert_eq!(install.drafts(), 0);
    assert_eq!(state(None, &install.db).unwrap(), KeyState::Unavailable);
}

#[test]
fn a_reader_account_alone_is_not_a_lost_key() {
    let install = Install::new();
    install
        .db
        .execute(
            "INSERT INTO library_reader(id,name,key_ciphertext,active,key_in_vault) VALUES('r','Ann',randomblob(32),1,1)",
            [],
        )
        .unwrap();
    assert_eq!(install.prepare(&install.path("key")), Prepared::Made);
}

#[test]
fn a_lost_key_is_never_replaced() {
    let install = Install::with_sealed_data();
    let key = install.path("key");
    assert_eq!(install.prepare(&key), Prepared::Lost);
    assert!(!key.exists());
    assert_eq!(install.state(&key), KeyState::Lost);
    assert_eq!(install.drafts(), 0);
}

#[test]
fn an_existing_key_is_untouched_beside_sealed_data() {
    let install = Install::with_sealed_data();
    let key = install.path("key");
    tink::initialize_key(&key).unwrap();
    let before = (fs::read(&key).unwrap(), fs::metadata(&key).unwrap().mtime_nsec());
    assert_eq!(install.prepare(&key), Prepared::Kept);
    assert_eq!(
        (fs::read(&key).unwrap(), fs::metadata(&key).unwrap().mtime_nsec()),
        before
    );
    assert_eq!(install.state(&key), KeyState::Ready);
}

#[test]
fn a_file_that_is_not_a_usable_key_is_left_alone() {
    let install = Install::new();
    let damaged = install.path("damaged");
    fs::write(&damaged, b"not a key").unwrap();
    assert_eq!(install.prepare(&damaged), Prepared::Kept);
    assert_eq!(fs::read(&damaged).unwrap(), b"not a key");
    assert_eq!(install.state(&damaged), KeyState::Unavailable);

    let dangling = install.path("dangling");
    symlink(install.path("elsewhere"), &dangling).unwrap();
    assert_eq!(install.prepare(&dangling), Prepared::Kept);
    assert!(!install.path("elsewhere").exists());
}

#[test]
fn a_place_that_cannot_be_written_says_why() {
    let install = Install::new();
    let absent = install.path("absent").join("key");
    let Prepared::Refused(said) = install.prepare(&absent) else {
        panic!("a key was made in a folder that doesn't exist")
    };
    assert_eq!(
        said,
        format!("the folder {} doesn't exist", install.path("absent").display())
    );
    assert!(!install.path("absent").exists());
    assert_eq!(install.state(&absent), KeyState::Unavailable);

    let locked = install.path("locked");
    fs::create_dir(&locked).unwrap();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o500)).unwrap();
    if fs::write(locked.join("probe"), b"").is_err() {
        assert_eq!(
            install.prepare(&locked.join("key")),
            Prepared::Refused("permission denied".to_owned())
        );
        assert_eq!(install.state(&locked.join("key")), KeyState::Unavailable);
    }
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o700)).unwrap();
}

#[test]
fn a_server_waits_its_turn_for_a_busy_database() {
    let install = Install::new();
    let (file, key) = (install.path(wordperch_store::DATABASE_FILE), install.path("key"));
    let brief = StoreOptions {
        busy_timeout: Duration::from_millis(1),
        ..StoreOptions::default()
    };
    install.db.execute_batch("BEGIN IMMEDIATE").unwrap();
    let refused = in_turn(&file, &key, brief, Duration::ZERO);
    assert!(matches!(refused, Prepared::Refused(_)), "{refused:?}");
    std::thread::scope(|scope| {
        let waiting = scope.spawn(|| in_turn(&file, &key, brief, PATIENCE));
        std::thread::sleep(Duration::from_millis(100));
        assert!(!waiting.is_finished());
        install.db.execute_batch("ROLLBACK").unwrap();
        assert_eq!(waiting.join().unwrap(), Prepared::Made);
    });
    install.db.execute_batch("BEGIN IMMEDIATE").unwrap();
    assert_eq!(
        in_turn(&file, &key, brief, Duration::ZERO),
        Prepared::Kept,
        "another server made it"
    );
    install.db.execute_batch("ROLLBACK").unwrap();
}

#[test]
fn servers_starting_together_share_one_key() {
    let install = Install::new();
    let key = install.path("key");
    let folder = install.dir.path().to_owned();
    let start = Barrier::new(8);
    let outcomes: Vec<_> = std::thread::scope(|scope| {
        let starting: Vec<_> = (0..8)
            .map(|_| {
                scope.spawn(|| {
                    start.wait();
                    let prepared = prepare(&folder, &key);
                    (prepared, fs::read(&key).unwrap())
                })
            })
            .collect();
        starting.into_iter().map(|server| server.join().unwrap()).collect()
    });
    let made = outcomes
        .iter()
        .filter(|(prepared, _)| *prepared == Prepared::Made)
        .count();
    assert_eq!(made, 1, "{outcomes:?}");
    assert!(outcomes.iter().all(|(_, seen)| *seen == outcomes[0].1));
    assert_eq!(install.drafts(), 0);
}
