use super::*;

pub(super) const LATER: &str = "wordperch-20261222-030000-nightly";

fn key(install: &Install, id: &str) {
    install.sql(&format!(
        "INSERT INTO api_key(id,kind,label,hint,verifier,scopes,created_at)
           VALUES('{id}','script','{id}','','{id}','admin',1);"
    ));
}

fn revoked(install: &Install) -> Vec<String> {
    install.list(
        "SELECT id||' '||revoked_at FROM (SELECT id,revoked_at FROM api_key UNION ALL SELECT id,revoked_at
           FROM reading_app_password) WHERE revoked_at IS NOT NULL ORDER BY id",
    )
}

fn live(install: &Install) -> Vec<String> {
    install.list(
        "SELECT id FROM (SELECT id,revoked_at FROM api_key UNION ALL SELECT id,revoked_at
           FROM reading_app_password) WHERE revoked_at IS NULL ORDER BY id",
    )
}

pub(super) fn back_up(install: &Install) -> PathBuf {
    let folder = install.root.join(LATER);
    let store = Store::open(install.database()).unwrap();
    snapshot::write(&store, &folder, None, &mut |_, _| true, &|| {
        "2026-12-22T03:00:00Z".to_owned()
    })
    .unwrap();
    folder
}

pub(super) fn restore(install: &Install, backup: &Path) {
    install.preparing();
    Restoration::new(&install.state(), &install.assets())
        .stage(backup)
        .unwrap();
    assert_eq!(install.open(), Outcome::Restored);
}

pub(super) fn effects(install: &Install) -> Effects {
    status(&install.state()).unwrap().effects.unwrap()
}

pub(super) fn foresee(install: &Install) -> Foreseen {
    let db = Connection::open(install.database()).unwrap();
    foreseen(&db, &install.backup()).unwrap()
}

#[test]
fn keys_and_app_passwords_revoked_since_the_backup_stay_revoked() {
    let install = Install::new();
    install.sql("UPDATE api_key SET revoked_at=7 WHERE id='k-leaked'; UPDATE reading_app_password SET revoked_at=8 WHERE id='p-leaked';");
    restore(&install, &install.backup());
    assert_eq!(revoked(&install), ["k-early 1", "k-leaked 7", "p-leaked 8"]);
    assert_eq!(live(&install), ["k-good", "p-good"]);
    assert!(effects(&install).access_kept);
}

#[test]
fn a_key_revoked_before_one_restore_stays_revoked_through_the_next() {
    let install = Install::new();
    key(&install, "k-later");
    let later = back_up(&install);
    install.sql("UPDATE api_key SET revoked_at=9 WHERE id='k-later'");
    restore(&install, &install.backup());
    assert!(!live(&install).contains(&"k-later".to_owned()));
    restore(&install, &later);
    assert_eq!(revoked(&install), ["k-early 1", "k-later 9"]);
}

#[test]
fn a_key_deleted_with_its_profile_stays_revoked() {
    let install = Install::new();
    install.sql(
        "DELETE FROM reading_app_password WHERE id='p-leaked';
         INSERT INTO installation_audit(action,occurred_at) VALUES('key-withdrawn:p-leaked',6);",
    );
    restore(&install, &install.backup());
    assert_eq!(revoked(&install), ["k-early 1", "p-leaked 6"]);
}

#[test]
fn undoing_a_restore_brings_back_a_key_nobody_revoked() {
    let install = Install::new();
    key(&install, "k-later");
    let later = back_up(&install);
    restore(&install, &install.backup());
    assert!(!live(&install).contains(&"k-later".to_owned()));
    restore(&install, &later);
    assert!(live(&install).contains(&"k-later".to_owned()));
}

#[test]
fn revocations_that_cannot_be_read_do_not_stop_a_restore_and_are_reported() {
    let install = Install::new();
    install.sql("UPDATE api_key SET revoked_at=7 WHERE id='k-leaked'; DROP TABLE reading_app_password;");
    restore(&install, &install.backup());
    assert_eq!(
        live(&install),
        ["k-good", "p-good", "p-leaked"],
        "what could be read still counts"
    );
    let found = effects(&install);
    assert!(!found.access_kept);
    assert_eq!(found.passwords, Some(vec!["Ann".to_owned()]));
}

#[test]
fn passwords_that_cannot_be_compared_are_reported_as_unknown() {
    let install = Install::new();
    install.sql("ALTER TABLE reader_account DROP COLUMN password_hash;");
    restore(&install, &install.backup());
    assert_eq!(effects(&install).passwords, None);
    assert!(effects(&install).access_kept);
}

#[test]
fn only_people_whose_password_differs_are_named() {
    let install = Install::new();
    let named = |install: &Install| foresee(install).passwords.unwrap();
    assert_eq!(
        named(&install),
        ["Ann"],
        "Bea isn't in the backup and Cal's is the same"
    );
    install.sql(
        "INSERT INTO reader_account(principal_id,username,password_hash,recovery_verifier,changed_at,legacy_sign_in)
           VALUES('dot','dot','first',randomblob(32),9,1);",
    );
    assert_eq!(named(&install), ["Ann", "Dot"], "a first password goes away too");
    restore(&install, &install.backup());
    assert_eq!(named(&install), Vec::<String>::new());
    assert_eq!(
        install.list("SELECT password_hash FROM reader_account ORDER BY principal_id"),
        ["ann-then", "cal-then"]
    );
}

#[test]
fn a_backup_from_before_passwords_existed_names_everyone_who_has_one() {
    let install = Install::new();
    let file = install.backup().join(DATABASE_FILE);
    Connection::open(file)
        .unwrap()
        .execute_batch("DROP TABLE reader_passkey; DROP TABLE reader_account;")
        .unwrap();
    let found = foresee(&install);
    assert_eq!(found.passwords.unwrap(), ["Ann", "Cal"]);
    assert_eq!(found.passkeys, Some(Vec::new()));
}
