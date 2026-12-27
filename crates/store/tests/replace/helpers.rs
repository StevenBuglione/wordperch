use super::withdrawn::{back_up, restore};
use super::*;

fn turn(install: &Install, who: &str, off: u8) {
    install.sql(&format!(
        "INSERT INTO helper_reader(principal_id,zone,off) VALUES('{who}','UTC',{off})
           ON CONFLICT(principal_id) DO UPDATE SET off={off};"
    ));
}

fn turn_everybody(install: &Install, off: u8) {
    install.sql(&format!("INSERT OR REPLACE INTO helper_server VALUES(1,{off});"));
}

fn switches(install: &Install) -> Vec<String> {
    install.list(
        "SELECT principal_id||' '||off||' '||COALESCE(zone,'unknown') FROM helper_reader
         UNION ALL SELECT 'everybody '||off FROM helper_server",
    )
}

#[test]
fn helpers_an_admin_turned_off_since_the_backup_stay_off() {
    let install = Install::new();
    turn(&install, "ann", 0);
    turn_everybody(&install, 0);
    let backup = back_up(&install);
    turn(&install, "ann", 1);
    turn_everybody(&install, 1);
    restore(&install, &backup);
    assert_eq!(switches(&install), ["ann 1 UTC", "everybody 1"]);
}

#[test]
fn a_backup_from_before_anybody_used_helpers_leaves_them_off_too() {
    let install = Install::new();
    let backup = back_up(&install);
    turn(&install, "ann", 1);
    turn_everybody(&install, 1);
    restore(&install, &backup);
    assert_eq!(switches(&install), ["ann 1 unknown", "everybody 1"]);
}

#[test]
fn helpers_that_were_off_in_the_backup_are_off_again() {
    let install = Install::new();
    turn(&install, "ann", 1);
    let backup = back_up(&install);
    turn(&install, "ann", 0);
    restore(&install, &backup);
    assert_eq!(switches(&install), ["ann 1 UTC"]);
}
