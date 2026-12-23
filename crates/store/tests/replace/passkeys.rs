use super::withdrawn::{back_up, effects, foresee, restore};
use super::*;

fn add(install: &Install, id: &str, reader: &str) {
    install.sql(&format!(
        "INSERT INTO reader_passkey(credential_id,principal_id,origin,record,added_at)
           VALUES(x'{id}','{reader}','https://reader.example.test','{{}}',1);"
    ));
}

fn remove(install: &Install, id: &str) {
    install.sql(&format!(
        "DELETE FROM reader_passkey WHERE credential_id=x'{id}';
         INSERT INTO installation_audit(action,occurred_at) VALUES('passkey-removed:{id}',7);"
    ));
}

fn held(install: &Install) -> Vec<String> {
    install.list("SELECT lower(hex(credential_id)) FROM reader_passkey ORDER BY 1")
}

fn with_two() -> (Install, PathBuf) {
    let install = Install::new();
    add(&install, "a1", "ann");
    add(&install, "c1", "cal");
    let backup = back_up(&install);
    (install, backup)
}

#[test]
fn a_removed_passkey_stays_removed_and_the_others_return() {
    let (install, backup) = with_two();
    remove(&install, "a1");
    install.sql("DELETE FROM reader_passkey WHERE credential_id=x'c1'");
    restore(&install, &backup);
    assert_eq!(held(&install), ["c1"], "nobody is recorded as removing Cal's");
    assert_eq!(effects(&install).passkeys, Some(vec!["Ann".to_owned()]));
    assert!(effects(&install).access_kept);
}

#[test]
fn a_removed_passkey_stays_removed_through_later_restores() {
    let (install, backup) = with_two();
    remove(&install, "a1");
    restore(&install, &install.backup());
    assert_eq!(
        held(&install),
        Vec::<String>::new(),
        "that backup is from before passkeys"
    );
    restore(&install, &backup);
    assert_eq!(held(&install), ["c1"]);
    restore(&install, &backup);
    assert_eq!(held(&install), ["c1"]);
}

#[test]
fn undoing_a_restore_returns_only_passkeys_nobody_removed() {
    let (install, before_the_restore) = with_two();
    restore(&install, &install.backup());
    install.sql("INSERT INTO installation_audit(action,occurred_at) VALUES('passkey-removed:a1',7)");
    restore(&install, &before_the_restore);
    assert_eq!(held(&install), ["c1"]);
}

#[test]
fn someone_whose_only_passkey_was_removed_keeps_a_password_and_a_recovery_code() {
    let (install, backup) = with_two();
    let sign_in = "SELECT password_hash||' '||hex(recovery_verifier) FROM reader_account WHERE principal_id='ann'";
    let then = install.list(sign_in);
    remove(&install, "a1");
    install.sql(
        "UPDATE reader_account SET password_hash='newer',recovery_verifier=randomblob(32) WHERE principal_id='ann'",
    );
    let sessions = install.list("SELECT hex(verifier) FROM admin_session");
    restore(&install, &backup);
    assert_eq!(install.list(sign_in), then);
    assert_eq!(install.list("SELECT hex(verifier) FROM admin_session"), sessions);
}

#[test]
fn removed_passkeys_are_foreseen_by_name() {
    let (install, _) = with_two();
    install.sql("DELETE FROM installation_audit");
    assert_eq!(foresee(&install).passkeys, Some(Vec::new()));
    let db = Connection::open(install.backup().join(DATABASE_FILE)).unwrap();
    db.execute_batch(
        "INSERT INTO reader_passkey(credential_id,principal_id,origin,record,added_at)
           VALUES(x'a1','ann','https://reader.example.test','{}',1),(x'c1','cal','https://reader.example.test','{}',1);",
    )
    .unwrap();
    drop(db);
    remove(&install, "c1");
    assert_eq!(foresee(&install).passkeys, Some(vec!["Cal".to_owned()]));
}

#[test]
fn removals_that_cannot_be_read_are_reported() {
    let (install, backup) = with_two();
    remove(&install, "a1");
    install.sql("ALTER TABLE installation_audit RENAME COLUMN occurred_at TO noted_at");
    restore(&install, &backup);
    assert_eq!(held(&install), ["a1", "c1"]);
    let found = effects(&install);
    assert_eq!((found.access_kept, found.passkeys), (false, None));
}
