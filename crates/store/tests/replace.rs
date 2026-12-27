#![cfg(test)]

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use rusqlite::Connection;
use sha2::{Digest as _, Sha256};
use wordperch_store::replace::{
    BEFORE_RESTORE, Effects, Foreseen, Outcome, Phase, Restoration, RestoreError, STAGED, Status, Step, foreseen,
    record, status,
};
use wordperch_store::{DATABASE_FILE, Store, UPGRADE_COPY, migrate, snapshot};

#[path = "replace/admitted.rs"]
mod admitted;
#[path = "replace/closed.rs"]
mod closed;
#[path = "replace/helpers.rs"]
mod helpers;
#[path = "replace/links.rs"]
mod links;
#[path = "replace/narrowed.rs"]
mod narrowed;
#[path = "replace/older.rs"]
mod older;
#[path = "replace/passkeys.rs"]
mod passkeys;
#[path = "replace/private_books.rs"]
mod private_books;
#[path = "replace/roles.rs"]
mod roles;
#[path = "replace/withdrawn.rs"]
mod withdrawn;

const CHILD: &str = "WORDPERCH_REPLACE_TEST_CHILD";
const ROOT: &str = "WORDPERCH_REPLACE_TEST_ROOT";
const POINT: &str = "WORDPERCH_REPLACE_TEST_POINT";
const HALTED: i32 = 86;
const BACKUP: &str = "wordperch-20261221-030000-nightly";
const ORIGINAL: &[u8] = b"Synthetic original";

struct Install {
    _dir: tempfile::TempDir,
    root: PathBuf,
}

impl Install {
    fn empty() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let install = Self {
            root: dir.path().to_owned(),
            _dir: dir,
        };
        fs::create_dir_all(install.state()).unwrap();
        migrate(&install.state(), &install.assets()).unwrap();
        install
    }

    fn new() -> Self {
        let install = Self::empty();
        fs::create_dir_all(install.assets().join("originals")).unwrap();
        fs::write(install.original(), ORIGINAL).unwrap();
        install.sql(&format!(
            "UPDATE installation SET owner='Owner';
             INSERT INTO library_connection(id, generation, base_url) VALUES('c1',1,'https://fixture.example');
             INSERT INTO library_reader(id, connection_id, upstream_id, name, key_ciphertext, active)
               VALUES('ann','c1','1','Ann',x'01',1),('cal','c1','3','Cal',x'01',1),('dot','c1','4','Dot',x'01',1);
             INSERT INTO reader_account(principal_id,username,password_hash,recovery_verifier,changed_at,legacy_sign_in)
               VALUES('ann','ann','ann-then',randomblob(32),1,1),('cal','cal','cal-then',randomblob(32),1,1);
             INSERT INTO api_key(id,kind,label,hint,verifier,scopes,created_at,revoked_at)
               VALUES('k-good','script','','','a','admin',1,NULL),('k-leaked','script','','','b','admin',1,NULL),
                 ('k-early','script','','','c','admin',1,1);
             INSERT INTO reading_app_password(id,principal_id,label,login,verifier,created_at)
               VALUES('p-good','ann','','a',x'01',1),('p-leaked','ann','','b',x'02',1);
             INSERT INTO library_series(id) VALUES('series');
             INSERT INTO reading_edition(id,series_id,source_sha256,text_version)
               VALUES('edition','series','{}','wp-epub-text-1');
             INSERT INTO reader_preference(principal_id,name,value,updated_at) VALUES('ann','theme','before',1);
             INSERT INTO reader_session(verifier,reader_id,expiry) VALUES(x'0a','ann',10);
             INSERT INTO push_device(principal_id,device_id,session_verifier,device_name,transport,endpoint,pushed_through,
               created_at,updated_at) VALUES('ann','old',x'0a','Old phone','relay','old',0,1,1);
             INSERT INTO admin_session(verifier,expiry) VALUES(x'0b',10);
             UPDATE session_device SET reported_name='Old phone';
             INSERT INTO admin_account(principal_id,linked_at) VALUES('ann',1);
             INSERT INTO admin_trusted_device(verifier,secret_verifier,trusted_at) VALUES(x'0a',x'aa',1);
             INSERT INTO admin_session_device(verifier,device) VALUES(x'0b',x'0a');
             INSERT INTO admin_approval(id,verifier,state,requested_at,expires_at) VALUES('old',x'0a','approved',1,10);
             INSERT INTO signed_out_session(verifier,ended_at) VALUES(x'0e',1),(x'0f',1);",
            sha(ORIGINAL)
        ));
        let store = Store::open(install.database()).unwrap();
        snapshot::write(
            &store,
            &install.backup(),
            Some(&install.assets()),
            &mut |_, _| true,
            &|| "2026-12-21T03:00:00Z".to_owned(),
        )
        .unwrap();
        drop(store);
        install.sql(
            "UPDATE reader_preference SET value='after';
             UPDATE reader_account SET password_hash='ann-now',recovery_verifier=randomblob(32) WHERE principal_id='ann';
             INSERT INTO library_reader(id, connection_id, upstream_id, name, key_ciphertext, active)
               VALUES('bea','c1','2','Bea',x'01',1);
             INSERT INTO reader_account(principal_id,username,password_hash,recovery_verifier,changed_at,legacy_sign_in)
               VALUES('bea','bea','bea-now',randomblob(32),2,1);
             DELETE FROM admin_account; DELETE FROM reader_session; DELETE FROM admin_session;
             DELETE FROM signed_out_session WHERE verifier=x'0e';
             UPDATE signed_out_session SET ended_at=2 WHERE verifier=x'0f';
             INSERT INTO signed_out_session(verifier,ended_at) VALUES(x'0a',2);
             INSERT INTO reader_session(verifier,reader_id,expiry) VALUES(x'1a','ann',20),(x'1b','bea',20);
             INSERT INTO account_session(verifier) VALUES(x'1a');
             INSERT INTO admin_session(verifier,expiry) VALUES(x'1c',20);
             UPDATE session_device SET id=CASE verifier WHEN x'1a' THEN 'anns' ELSE 'beas' END,kind='phone',
               reported_name='Phone',chosen_name='Kitchen phone',signed_in_at=5,last_active_at=6;
             INSERT INTO display_device(id,principal_id,name,verifier,expires_at,last_active_at)
               VALUES('tv','ann','TV',x'1d',20,7),('tv2','bea','TV 2',x'1e',20,7);
             INSERT INTO push_device(principal_id,device_id,session_verifier,device_name,transport,endpoint,pushed_through,
               created_at,updated_at) VALUES('ann','new',x'1a','Phone','relay','new',0,1,1),
               ('bea','hers',x'1b','Phone','relay','hers',0,1,1);
             INSERT INTO oidc_sign_in(id,issuer,subject,principal_id,role,reader_session,signed_in_at,checked_at)
               VALUES('s1','https://id.example','a','ann','reader',x'1a',1,1),
                     ('s2','https://id.example','b','bea','reader',x'1b',1,1);",
        );
        install
    }

    fn at(root: &Path) -> (PathBuf, PathBuf) {
        (root.join("state"), root.join("assets"))
    }

    fn state(&self) -> PathBuf {
        self.root.join("state")
    }

    fn assets(&self) -> PathBuf {
        self.root.join("assets")
    }

    fn database(&self) -> PathBuf {
        self.state().join(DATABASE_FILE)
    }

    fn backup(&self) -> PathBuf {
        self.root.join(BACKUP)
    }

    fn original(&self) -> PathBuf {
        self.assets().join(format!("originals/{}.epub", sha(ORIGINAL)))
    }

    fn sql(&self, sql: &str) {
        let db = Connection::open(self.database()).unwrap();
        db.pragma_update(None, "foreign_keys", true).unwrap();
        db.execute_batch(sql).unwrap();
    }

    fn list(&self, sql: &str) -> Vec<String> {
        let db = Connection::open(self.database()).unwrap();
        let mut query = db.prepare(sql).unwrap();
        query
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
    }

    fn theme(&self) -> String {
        self.list("SELECT value FROM reader_preference WHERE name='theme'")
            .remove(0)
    }

    fn preparing(&self) {
        record(&self.state(), &Status::new(BACKUP.to_owned(), Phase::Preparing, None)).unwrap();
    }

    fn stage(&self) {
        self.preparing();
        Restoration::new(&self.state(), &self.assets())
            .stage(&self.backup())
            .unwrap();
        record(&self.state(), &Status::new(BACKUP.to_owned(), Phase::Restarting, None)).unwrap();
    }

    fn open(&self) -> Outcome {
        let (state, assets) = Self::at(&self.root);
        Restoration::new(&state, &assets)
            .open(&|| starts(&state, &assets))
            .unwrap()
            .0
    }

    fn ended(&self) -> (Phase, Option<String>) {
        let found = status(&self.state()).unwrap();
        assert_eq!(found.backup, BACKUP);
        (found.phase, found.reason)
    }

    fn is_tidy(&self) {
        for left in [STAGED, BEFORE_RESTORE, UPGRADE_COPY] {
            assert!(!self.state().join(left).exists(), "{left} was left behind");
        }
        assert_eq!(self.list("PRAGMA integrity_check"), ["ok"]);
        assert!(self.original().is_file());
    }

    fn has_restored(&self) {
        assert_eq!(self.theme(), "before");
        assert_eq!(self.ended(), (Phase::Done, None));
        assert_eq!(
            status(&self.state()).unwrap().effects,
            Some(Effects {
                access_kept: true,
                tvs_signed_out: 0,
                passwords: Some(vec!["Ann".to_owned()]),
                passkeys: Some(Vec::new()),
            })
        );
        assert_eq!(self.list("SELECT hex(verifier) FROM reader_session"), ["1A"]);
        assert_eq!(self.list("SELECT hex(verifier) FROM admin_session"), ["1C"]);
        self.is_tidy();
    }

    fn has_kept(&self, reason: &str) {
        assert_eq!(self.theme(), "after");
        assert_eq!(self.ended(), (Phase::Failed, Some(reason.to_owned())));
        assert_eq!(status(&self.state()).unwrap().effects, None);
        assert_eq!(
            self.list("SELECT hex(verifier) FROM reader_session ORDER BY 1"),
            ["1A", "1B"]
        );
        self.is_tidy();
    }
}

fn sha(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().fold(String::new(), |mut hex, b| {
        let _ = write!(hex, "{b:02x}");
        hex
    })
}

fn starts(state: &Path, assets: &Path) -> Result<(), String> {
    migrate(state, assets).map_err(|error| error.to_string())?;
    let store = Store::open(state.join(DATABASE_FILE)).map_err(|error| error.to_string())?;
    store.verify().map(drop).map_err(|error| error.to_string())
}

fn refuses_the_restored(state: &Path, assets: &Path) -> Result<(), String> {
    starts(state, assets)?;
    let db = Connection::open(state.join(DATABASE_FILE)).unwrap();
    let theme: String = db
        .query_row("SELECT value FROM reader_preference WHERE name='theme'", [], |r| {
            r.get(0)
        })
        .unwrap();
    if theme == "after" {
        return Ok(());
    }
    db.execute_batch("UPDATE reader_preference SET value='half upgraded'")
        .unwrap();
    fs::copy(state.join(DATABASE_FILE), state.join(UPGRADE_COPY)).unwrap();
    #[expect(
        clippy::mem_forget,
        reason = "the write-ahead log stays beside the database, as a failed start leaves it"
    )]
    std::mem::forget(db);
    Err("the restored database can't start".to_owned())
}

#[test]
fn a_restore_brings_back_the_data_and_keeps_todays_sign_ins() {
    let install = Install::new();
    install.stage();
    assert_eq!(install.theme(), "after", "staging changes nothing the server uses");
    assert_eq!(install.open(), Outcome::Restored);
    install.has_restored();
    assert_eq!(install.list("SELECT hex(verifier) FROM account_session"), ["1A"]);
    assert_eq!(install.list("SELECT id FROM display_device"), ["tv"]);
    assert_eq!(install.list("SELECT device_id FROM push_device"), ["new"]);
    assert_eq!(install.list("SELECT id FROM oidc_sign_in"), ["s1"]);
    assert_eq!(install.list("SELECT owner FROM installation"), ["Owner"]);
    assert_eq!(install.list("SELECT count(*)||'' FROM pragma_foreign_key_check"), ["0"]);
    assert_eq!(install.open(), Outcome::Nothing, "it happens once");
}

#[test]
fn a_restore_keeps_what_each_signed_in_device_is_called() {
    let install = Install::new();
    install.stage();
    assert_eq!(install.open(), Outcome::Restored);
    assert_eq!(
        install.list(
            "SELECT hex(verifier)||' '||id||' '||kind||' '||reported_name||' '||chosen_name||' '||signed_in_at||' '||
               last_active_at FROM session_device"
        ),
        ["1A anns phone Phone Kitchen phone 5 6"]
    );
    assert_eq!(install.list("SELECT last_active_at||'' FROM display_device"), ["7"]);
    install.has_restored();
}

#[test]
fn a_restore_keeps_a_device_someone_signed_out_signed_out() {
    let install = Install::new();
    install.stage();
    assert_eq!(install.open(), Outcome::Restored);
    assert_eq!(
        install.list("SELECT hex(verifier)||' '||ended_at FROM signed_out_session ORDER BY verifier"),
        ["0A 2", "0E 1", "0F 2"]
    );
}

#[test]
fn trust_removed_since_the_backup_stays_removed() {
    let install = Install::new();
    install.stage();
    assert_eq!(install.open(), Outcome::Restored);
    for table in [
        "admin_account",
        "admin_trusted_device",
        "admin_session_device",
        "admin_approval",
    ] {
        assert_eq!(
            install.list(&format!("SELECT count(*)||'' FROM {table}")),
            ["0"],
            "{table}"
        );
    }
    install.has_restored();
}

fn trusts(install: &Install, reader: &str, session: &str) {
    install.sql(&format!(
        "INSERT INTO admin_account(principal_id,linked_at) VALUES('{reader}',3);
         INSERT INTO admin_trusted_device(verifier,secret_verifier,trusted_at,failures) VALUES(x'{session}',x'bb',3,2);
         INSERT INTO admin_session(verifier,expiry) VALUES(x'2c',20);
         INSERT INTO admin_session_device(verifier,device) VALUES(x'2c',x'{session}');
         INSERT INTO admin_approval(id,verifier,state,requested_at,expires_at)
           VALUES('new',x'{session}','waiting',3,20);"
    ));
}

#[test]
fn todays_trusted_device_still_opens_administration_after_a_restore() {
    let install = Install::new();
    trusts(&install, "ann", "1a");
    install.stage();
    assert_eq!(install.open(), Outcome::Restored);
    assert_eq!(
        install.list("SELECT principal_id||' '||linked_at FROM admin_account"),
        ["ann 3"]
    );
    assert_eq!(
        install.list("SELECT hex(verifier)||' '||hex(secret_verifier)||' '||failures FROM admin_trusted_device"),
        ["1A BB 2"]
    );
    assert_eq!(
        install.list("SELECT hex(verifier)||' '||hex(device) FROM admin_session_device"),
        ["2C 1A"]
    );
    assert_eq!(
        install.list("SELECT hex(verifier) FROM admin_session ORDER BY 1"),
        ["1C", "2C"]
    );
    assert_eq!(install.list("SELECT id FROM admin_approval"), Vec::<String>::new());
    assert_eq!(install.list("SELECT device_id FROM push_device"), ["new"]);
    assert_eq!(install.list("SELECT count(*)||'' FROM pragma_foreign_key_check"), ["0"]);
}

#[test]
fn an_owner_session_ends_when_the_device_that_opened_it_is_not_in_the_backup() {
    let install = Install::new();
    trusts(&install, "bea", "1b");
    install.stage();
    assert_eq!(install.open(), Outcome::Restored);
    for table in ["admin_account", "admin_trusted_device", "admin_session_device"] {
        assert_eq!(
            install.list(&format!("SELECT count(*)||'' FROM {table}")),
            ["0"],
            "{table}"
        );
    }
    install.has_restored();
}

fn in_the_backup(install: &Install, sql: &str) {
    let db = Connection::open(install.backup().join(DATABASE_FILE)).unwrap();
    db.execute_batch(&format!("PRAGMA journal_mode=DELETE; {sql}")).unwrap();
    drop(db);
    let manifest = snapshot::read_manifest(&install.backup()).unwrap();
    let file = install.backup().join(DATABASE_FILE);
    let changed = snapshot::Manifest {
        sha256: snapshot::file_digest(&file).unwrap(),
        bytes: fs::metadata(&file).unwrap().len(),
        ..manifest
    };
    fs::write(install.backup().join("manifest.json"), changed.to_text()).unwrap();
}

#[test]
fn a_backup_from_before_the_owner_keeps_todays_owner() {
    let install = Install::new();
    in_the_backup(&install, "UPDATE installation SET owner=NULL;");
    install.stage();
    assert_eq!(install.open(), Outcome::Restored);
    assert_eq!(install.list("SELECT owner FROM installation"), ["Owner"]);
}

#[test]
fn a_missing_original_comes_back_and_none_is_deleted() {
    let install = Install::new();
    fs::remove_file(install.original()).unwrap();
    let newer = install.assets().join("originals/newer.epub");
    fs::write(&newer, b"added since").unwrap();
    install.stage();
    assert_eq!(fs::read(install.original()).unwrap(), ORIGINAL);
    assert_eq!(install.open(), Outcome::Restored);
    assert!(newer.is_file());
    assert_eq!(fs::read_dir(install.assets().join("originals")).unwrap().count(), 2);
}

#[test]
fn a_damaged_backup_changes_nothing() {
    let install = Install::new();
    let copy = install.backup().join(format!("originals/{}.epub", sha(ORIGINAL)));
    fs::write(copy, b"Synthetic damaged!").unwrap();
    install.preparing();
    let refused = Restoration::new(&install.state(), &install.assets())
        .stage(&install.backup())
        .unwrap_err();
    assert_eq!(refused.reason(), "backup_damaged");
    assert!(!install.state().join(STAGED).exists());
    assert_eq!(install.theme(), "after");
}

#[test]
fn a_full_disk_refuses_before_anything_is_written() {
    let install = Install::new();
    let full = |_: &Path| Ok(1_000_000_u64);
    let refused = Restoration::new(&install.state(), &install.assets())
        .free(&full)
        .stage(&install.backup())
        .unwrap_err();
    assert!(matches!(refused, RestoreError::Space), "{refused}");
    assert_eq!(refused.reason(), "restore_no_space");
    assert!(!install.state().join(STAGED).exists());
}

#[test]
fn a_restored_database_that_cannot_start_puts_the_previous_one_back() {
    let install = Install::new();
    install.stage();
    let (state, assets) = Install::at(&install.root);
    let (outcome, ()) = Restoration::new(&state, &assets)
        .open(&|| refuses_the_restored(&state, &assets))
        .unwrap();
    assert_eq!(outcome, Outcome::Failed("the restored database can't start".to_owned()));
    install.has_kept("restore_not_started");
    assert_eq!(install.open(), Outcome::Nothing);
}

#[test]
fn a_staged_database_that_was_damaged_is_dropped() {
    let install = Install::new();
    install.stage();
    fs::write(install.state().join(STAGED).join(DATABASE_FILE), b"not a database").unwrap();
    assert!(matches!(install.open(), Outcome::Failed(_)));
    install.has_kept("restore_not_started");
}

#[test]
fn an_interrupted_upgrades_copy_is_never_put_over_the_restored_data() {
    let install = Install::new();
    install.stage();
    fs::copy(install.database(), install.state().join(UPGRADE_COPY)).unwrap();
    install.sql("UPDATE reader_preference SET value='half upgraded'");
    assert_eq!(install.open(), Outcome::Restored);
    install.has_restored();
}

#[test]
fn an_interrupted_upgrades_copy_is_what_a_failed_restore_returns_to() {
    let install = Install::new();
    install.stage();
    fs::copy(install.database(), install.state().join(UPGRADE_COPY)).unwrap();
    install.sql("UPDATE reader_preference SET value='half upgraded'");
    let (state, assets) = Install::at(&install.root);
    let (outcome, ()) = Restoration::new(&state, &assets)
        .open(&|| refuses_the_restored(&state, &assets))
        .unwrap();
    assert!(matches!(outcome, Outcome::Failed(_)));
    install.has_kept("restore_not_started");
}

#[test]
fn a_database_still_in_use_is_left_alone() {
    let install = Install::new();
    install.stage();
    let other = Connection::open(install.database()).unwrap();
    other
        .execute_batch("PRAGMA journal_mode=WAL; BEGIN; SELECT * FROM installation;")
        .unwrap();
    let mut held = other.prepare("SELECT id FROM installation").unwrap();
    let mut rows = held.query([]).unwrap();
    assert!(rows.next().unwrap().is_some());
    assert!(matches!(install.open(), Outcome::Failed(_)));
    drop(rows);
    drop(held);
    drop(other);
    install.has_kept("restore_not_started");
}

#[test]
fn child() {
    let Ok(mode) = std::env::var(CHILD) else { return };
    let root = PathBuf::from(std::env::var(ROOT).unwrap());
    let point = std::env::var(POINT).unwrap();
    let (state, assets) = Install::at(&root);
    let stop = move |step: Step| {
        if format!("{step:?}") == point {
            #[expect(clippy::exit, reason = "the process dies here, as a power cut would leave it")]
            std::process::exit(HALTED);
        }
    };
    let restoration = Restoration::new(&state, &assets).on_step(&stop);
    match mode.as_str() {
        "stage" => drop(restoration.stage(&root.join(BACKUP))),
        "open" => drop(restoration.open(&|| starts(&state, &assets))),
        _ => drop(restoration.open(&|| refuses_the_restored(&state, &assets))),
    }
}

fn killed(install: &Install, mode: &str, step: Step) {
    let ran = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "child"])
        .env(CHILD, mode)
        .env(ROOT, &install.root)
        .env(POINT, format!("{step:?}"))
        .output()
        .unwrap();
    assert_eq!(
        ran.status.code(),
        Some(HALTED),
        "{mode} {step:?}: {}",
        String::from_utf8_lossy(&ran.stdout)
    );
}

#[test]
fn a_server_killed_while_preparing_keeps_its_data() {
    for step in [Step::Checked, Step::Copied, Step::Upgraded] {
        let install = Install::new();
        install.preparing();
        killed(&install, "stage", step);
        assert!(matches!(install.open(), Outcome::Failed(_)), "{step:?}");
        install.has_kept("restore_interrupted");
    }
}

#[test]
fn a_server_killed_once_the_backup_is_ready_finishes_the_restore() {
    let install = Install::new();
    install.preparing();
    killed(&install, "stage", Step::Ready);
    assert_eq!(install.open(), Outcome::Restored);
    install.has_restored();
}

#[test]
fn a_server_killed_anywhere_in_the_swap_finishes_the_restore() {
    for step in [
        Step::SignInsKept,
        Step::OneFile,
        Step::PreviousKept,
        Step::Swapped,
        Step::Finished,
    ] {
        let install = Install::new();
        install.stage();
        killed(&install, "open", step);
        assert_eq!(install.open(), Outcome::Restored, "{step:?}");
        install.has_restored();
    }
}

#[test]
fn a_server_killed_while_going_back_still_goes_back() {
    for step in [Step::Reverting, Step::PutBack] {
        let install = Install::new();
        install.stage();
        killed(&install, "refuse", step);
        assert!(matches!(install.open(), Outcome::Failed(_)), "{step:?}");
        install.has_kept("restore_not_started");
    }
}
