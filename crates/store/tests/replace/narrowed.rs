use super::withdrawn::{back_up, effects, restore};
use super::*;

fn token(install: &Install, id: &str, allow: bool) {
    install.sql(&format!(
        "INSERT INTO api_key(id,kind,label,hint,verifier,scopes,created_at,principal_id,allow_changes)
           VALUES('{id}','agent','{id}','','{id}','',1,'ann',{});",
        i64::from(allow)
    ));
}

fn may_change(install: &Install) -> Vec<String> {
    install.list("SELECT id FROM api_key WHERE kind='agent' AND allow_changes=1 ORDER BY id")
}

fn permit(install: &Install, libraries: &str, download: u8, daily: &str, by: &str, at: i64) {
    install.sql(&format!(
        "INSERT OR REPLACE INTO reader_permission(principal_id,libraries,download,updated_at,daily_requests,set_by)
           VALUES('ann',{libraries},{download},{at},{daily},'{by}');"
    ));
}

fn permitted(install: &Install) -> Vec<String> {
    install.list(
        "SELECT COALESCE(libraries,'all')||' '||download||' '||COALESCE(daily_requests,'any')||' '||set_by
           FROM reader_permission WHERE principal_id='ann'",
    )
}

fn group(install: &Install, rules: &[(&str, &str, u8)], at: i64) {
    install.sql("DELETE FROM oidc_group_permission");
    for (name, libraries, download) in rules {
        install.sql(&format!(
            "INSERT INTO oidc_group_permission VALUES('{name}',{libraries},{download},1,1,1,{at});"
        ));
    }
}

fn groups(install: &Install) -> Vec<String> {
    install.list(
        "SELECT group_name||' '||COALESCE(libraries,'all')||' '||download FROM oidc_group_permission ORDER BY group_name",
    )
}

#[test]
fn an_agent_token_keeps_the_narrower_permission() {
    let install = Install::new();
    token(&install, "narrowed", true);
    token(&install, "widened", false);
    token(&install, "unchanged", true);
    let backup = back_up(&install);
    install.sql("UPDATE api_key SET allow_changes=(id='widened') WHERE id IN ('narrowed','widened')");
    restore(&install, &backup);
    assert_eq!(may_change(&install), ["unchanged"]);
    assert!(effects(&install).access_kept);
}

#[test]
fn a_read_only_token_missing_from_one_backup_stays_read_only_in_the_next() {
    let install = Install::new();
    token(&install, "narrowed", true);
    token(&install, "unchanged", true);
    let backup = back_up(&install);
    install.sql("UPDATE api_key SET allow_changes=0 WHERE id='narrowed'");
    restore(&install, &install.backup());
    restore(&install, &backup);
    assert_eq!(may_change(&install), ["unchanged"]);
    install.sql("UPDATE api_key SET allow_changes=1 WHERE id='narrowed'");
    restore(&install, &backup);
    assert_eq!(
        may_change(&install),
        ["narrowed", "unchanged"],
        "turned on again since, so the old record no longer counts"
    );
}

#[test]
fn a_reader_keeps_the_narrower_permissions() {
    let install = Install::new();
    permit(&install, "'[1,2,\"three\"]'", 1, "50", "owner", 10);
    let backup = back_up(&install);
    permit(&install, "'[2,\"three\",4]'", 0, "NULL", "groups", 20);
    restore(&install, &backup);
    assert_eq!(permitted(&install), ["[2,\"three\"] 0 50 owner"]);
}

#[test]
fn limits_set_since_the_backup_are_kept() {
    let install = Install::new();
    permit(&install, "'[1]'", 0, "NULL", "owner", 20);
    restore(&install, &install.backup());
    assert_eq!(permitted(&install), ["[1] 0 any owner"]);
}

#[test]
fn undoing_a_restore_returns_the_permissions_from_before_it() {
    let install = Install::new();
    permit(&install, "'[1]'", 0, "NULL", "owner", 10);
    let narrow = back_up(&install);
    permit(&install, "NULL", 1, "NULL", "owner", 20);
    let wide = install.root.join("wordperch-20261222-040000-nightly");
    fs::rename(&narrow, install.root.join("narrow")).unwrap();
    fs::rename(back_up(&install), &wide).unwrap();
    fs::rename(install.root.join("narrow"), &narrow).unwrap();
    restore(&install, &narrow);
    assert_eq!(permitted(&install), ["[1] 0 any owner"]);
    restore(&install, &wide);
    assert_eq!(permitted(&install), ["all 1 any owner"]);
}

#[test]
fn group_rules_never_give_more_than_they_do_today() {
    let install = Install::new();
    group(&install, &[("family", "NULL", 1), ("removed", "NULL", 1)], 10);
    let backup = back_up(&install);
    group(&install, &[("family", "'[1]'", 0), ("guests", "'[2]'", 0)], 20);
    restore(&install, &backup);
    assert_eq!(groups(&install), ["family [1] 0", "guests [2] 0"]);
}

#[test]
fn a_server_without_group_rules_takes_them_from_the_backup() {
    let install = Install::new();
    group(&install, &[("family", "'[1]'", 1)], 10);
    let backup = back_up(&install);
    install.sql("DELETE FROM oidc_group_permission");
    restore(&install, &backup);
    assert_eq!(groups(&install), ["family [1] 1"]);
}

#[test]
fn permissions_that_cannot_be_read_are_reported() {
    let install = Install::new();
    install.sql("DROP TABLE reader_permission");
    restore(&install, &install.backup());
    assert!(!effects(&install).access_kept);
}
