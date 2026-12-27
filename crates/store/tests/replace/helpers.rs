use super::withdrawn::{LATER, back_up, restore};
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

const RUNNING: &str = "
    WITH named(id) AS (VALUES('kept'),('paused'),('stopped'),('gone'),('off-tv'))
    INSERT INTO helper(id,principal_id,name,icon,file,chosen,state,on_tv,messages,operation,created_at,changed_at)
      SELECT id,'ann',id,'bell','{}','{}','on',1,3,id,1,1 FROM named;
    INSERT INTO helper(id,principal_id,name,icon,file,chosen,state,on_tv,messages,operation,created_at,changed_at)
      VALUES('resumed','ann','resumed','bell','{}','{}','paused',0,1,'resumed',1,1);
    INSERT INTO helper_due SELECT id,'ann','daily',0,1,1,1 FROM helper WHERE state='on';
    INSERT INTO helper_waits SELECT id,'ann','added','book.added' FROM helper WHERE state='on';";

const HELPERS: &str =
    "SELECT id||' '||state||' '||on_tv||' '||messages||' '||(SELECT count(*) FROM helper_due WHERE helper_id=id)
        ||' '||(SELECT count(*) FROM helper_waits WHERE helper_id=id) FROM helper ORDER BY id";

#[test]
fn a_helper_that_was_paused_deleted_or_taken_off_the_tv_since_does_no_more_than_today() {
    let install = Install::new();
    install.sql(RUNNING);
    let backup = back_up(&install);
    install.sql(
        "UPDATE helper SET state='paused' WHERE id='paused';
         UPDATE helper SET state='stopped' WHERE id='stopped';
         UPDATE helper SET state='on',on_tv=1,messages=3 WHERE id='resumed';
         UPDATE helper SET on_tv=0,messages=1 WHERE id='off-tv';
         DELETE FROM helper WHERE id='gone';",
    );
    restore(&install, &backup);
    assert_eq!(
        install.list(HELPERS),
        [
            "gone paused 0 3 0 0",
            "kept on 1 3 1 1",
            "off-tv on 0 1 1 1",
            "paused paused 1 3 0 0",
            "resumed paused 0 1 0 0",
            "stopped stopped 1 3 0 0"
        ]
    );
}

#[test]
fn a_new_server_runs_the_helpers_in_the_backup() {
    let install = Install::new();
    install.sql(RUNNING);
    let backup = back_up(&install);
    let before = install.list(HELPERS);
    let elsewhere = Install::empty();
    let brought = elsewhere.root.join(LATER);
    fs::rename(backup, &brought).unwrap();
    restore(&elsewhere, &brought);
    assert_eq!(elsewhere.list(HELPERS), before);
}
