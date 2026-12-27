use super::super::withdrawn::{LATER, back_up, effects, restore};
use super::super::*;

const OPEN: &str = "
    INSERT INTO server_setting(name,value) VALUES('sign_in_covers','true'),('ai.claude_readers','true'),
      ('ai.reader_opencode','true'),('ai.codex_operator','ann'),('ai.codex_voice','true'),('plugins.developer','on'),
      ('server_name','Then'),('offline_cache_gb','20');
    INSERT INTO server_setting(name,value) VALUES('oidc.issuer','https://id.example'),('oidc.client_id','books'),
      ('oidc.name','Family'),('oidc.role_claim','groups'),('oidc.admin_groups','[\"admins\",\"friends\"]'),
      ('oidc.reader_groups','[]');
    INSERT INTO server_secret VALUES('oidc.client_secret',x'01',1);
    INSERT INTO source_state(source,name,enabled) VALUES('books','Books',1),('people','People',1);
    INSERT INTO library_member(connection_id,key,name,provider,position,owner_link,added_at)
      VALUES('c1','one','One','kavita',1,x'01',1);
    INSERT INTO reader_oidc_identity(issuer,subject,principal_id,role,linked_at)
      VALUES('https://id.example','a','ann','administrator',1),('https://id.example','c','cal','reader',1),
        ('https://id.example','d','dot','administrator',1);
    INSERT INTO reader_sign_in_email VALUES('ann','ann@example.test',1),('cal','cal@example.test',1);
    INSERT INTO book_loan(id,book_id,lender_id,borrower_id,lent_at,due_at)
      VALUES('kept','one','ann','cal',5,90),('recalled','two','ann','cal',5,90),('shorter','three','ann','dot',5,90);";

const SETTINGS: &str = "SELECT name||' '||value FROM server_setting ORDER BY name";
const LOANS: &str =
    "SELECT id||' '||due_at||' '||coalesce(ended_at||' '||ended_reason,'open') FROM book_loan ORDER BY id";
const PEOPLE: &str = "SELECT subject||' '||role FROM reader_oidc_identity ORDER BY 1";
const EMAILS: &str = "SELECT email FROM reader_sign_in_email ORDER BY 1";
const SOURCES: &str = "SELECT source||' '||enabled FROM source_state ORDER BY 1";
const LIBRARIES: &str = "SELECT connection_id||' '||enabled FROM library_member";

fn restored(meanwhile: &str) -> Install {
    let install = Install::new();
    install.sql(OPEN);
    let backup = back_up(&install);
    install.sql(meanwhile);
    restore(&install, &backup);
    install
}

fn setting(install: &Install, name: &str) -> String {
    install
        .list(&format!("SELECT value FROM server_setting WHERE name='{name}'"))
        .concat()
}

#[test]
fn what_an_admin_closed_for_everybody_since_stays_closed() {
    let install = restored(
        "UPDATE server_setting SET value='false' WHERE name IN ('sign_in_covers','ai.claude_readers','ai.codex_voice');
         DELETE FROM server_setting WHERE name='ai.reader_opencode';
         UPDATE server_setting SET value='off' WHERE name='plugins.developer';
         INSERT INTO server_setting(name,value) VALUES('lending','false')",
    );
    for (name, wanted) in [
        ("sign_in_covers", "false"),
        ("ai.claude_readers", "false"),
        ("ai.reader_opencode", "false"),
        ("ai.codex_voice", "false"),
        ("ai.codex_operator", "ann"),
        ("plugins.developer", "off"),
        ("lending", "false"),
    ] {
        assert_eq!(setting(&install, name), wanted, "{name}");
    }
    assert!(effects(&install).access_kept);
}

#[test]
fn every_other_setting_follows_the_backup() {
    let install = restored(
        "UPDATE server_setting SET value='Now' WHERE name='server_name'; UPDATE server_setting SET value='1' WHERE name='offline_cache_gb'",
    );
    assert_eq!(setting(&install, "server_name"), "Then");
    assert_eq!(setting(&install, "offline_cache_gb"), "20");
    assert_eq!(setting(&install, "sign_in_covers"), "true");
    assert_eq!(setting(&install, "plugins.developer"), "on");
}

#[test]
fn what_the_backup_had_closed_is_closed_again() {
    let install = Install::new();
    install.sql("INSERT INTO server_setting(name,value) VALUES('sign_in_covers','false'),('lending','false')");
    let backup = back_up(&install);
    install.sql(
        "UPDATE server_setting SET value='true'; INSERT INTO server_setting(name,value)
           VALUES('oidc.issuer','https://id.example'),('oidc.client_id','books'),('ai.claude_readers','true')",
    );
    restore(&install, &backup);
    assert_eq!(install.list(SETTINGS), ["lending false", "sign_in_covers false"]);
}

#[test]
fn an_account_that_no_longer_runs_ai_for_everybody_does_not_again() {
    for since in [
        "DELETE FROM server_setting WHERE name IN ('ai.codex_operator','ai.codex_voice')",
        "UPDATE server_setting SET value='cal' WHERE name='ai.codex_operator'",
    ] {
        let install = restored(since);
        assert_eq!(setting(&install, "ai.codex_operator"), "", "{since}");
        assert_eq!(setting(&install, "ai.codex_voice"), "", "{since}");
    }
}

#[test]
fn single_sign_on_that_was_removed_since_stays_removed() {
    let install = restored("DELETE FROM server_setting WHERE name LIKE 'oidc.%'; DELETE FROM server_secret");
    let left = "SELECT name FROM server_setting WHERE name LIKE 'oidc.%' UNION SELECT name FROM server_secret";
    assert_eq!(install.list(left), Vec::<String>::new());
}

#[test]
fn single_sign_on_with_another_provider_is_todays() {
    let install = restored(
        "UPDATE server_setting SET value='https://new.example' WHERE name='oidc.issuer';
         UPDATE server_setting SET value='[\"family\"]' WHERE name='oidc.reader_groups';
         UPDATE server_secret SET ciphertext=x'02'",
    );
    assert_eq!(setting(&install, "oidc.issuer"), "https://new.example");
    assert_eq!(setting(&install, "oidc.reader_groups"), "[\"family\"]");
    assert_eq!(install.list("SELECT hex(ciphertext) FROM server_secret"), ["02"]);
}

#[test]
fn fewer_groups_may_sign_in_when_either_side_says_so() {
    let install = restored(
        "UPDATE server_setting SET value='[\"friends\",\"others\"]' WHERE name='oidc.admin_groups';
         UPDATE server_setting SET value='[\"family\"]' WHERE name='oidc.reader_groups'",
    );
    assert_eq!(setting(&install, "oidc.admin_groups"), "[\"friends\"]");
    assert_eq!(setting(&install, "oidc.reader_groups"), "[\"family\"]");
}

#[test]
fn an_outside_account_that_was_unlinked_since_stays_unlinked() {
    let install = restored(
        "DELETE FROM reader_oidc_identity WHERE subject='c'; DELETE FROM reader_sign_in_email WHERE principal_id='cal';
         UPDATE reader_oidc_identity SET role='reader' WHERE subject='d'",
    );
    assert_eq!(install.list(PEOPLE), ["a administrator", "d reader"]);
    assert_eq!(install.list(EMAILS), ["ann@example.test"]);
}

#[test]
fn an_outside_source_and_a_library_that_were_turned_off_stay_off() {
    let install =
        restored("UPDATE source_state SET enabled=0 WHERE source='people'; UPDATE library_member SET enabled=0");
    assert_eq!(install.list(SOURCES), ["books 1", "people 0"]);
    assert_eq!(install.list(LIBRARIES), ["c1 0"]);
}

#[test]
fn a_book_that_was_given_back_or_recalled_is_not_lent_again() {
    let install = restored(
        "UPDATE book_loan SET ended_at=7,ended_reason='recalled' WHERE id='recalled'; UPDATE book_loan SET due_at=20 WHERE id='shorter'",
    );
    assert_eq!(
        install.list(LOANS),
        ["kept 90 open", "recalled 90 7 recalled", "shorter 20 open"]
    );
}

#[test]
fn a_new_server_takes_all_of_it_from_the_backup() {
    let install = Install::new();
    install.sql(OPEN);
    let backup = back_up(&install);
    let held = |install: &Install| [SETTINGS, LOANS, PEOPLE, EMAILS, SOURCES, LIBRARIES].map(|sql| install.list(sql));
    let before = held(&install);
    let elsewhere = Install::empty();
    let brought = elsewhere.root.join(LATER);
    fs::rename(backup, &brought).unwrap();
    restore(&elsewhere, &brought);
    assert_eq!(held(&elsewhere), before);
}
