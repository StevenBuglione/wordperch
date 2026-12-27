use super::withdrawn::{LATER, back_up, effects, restore};
use super::*;

pub(super) fn given(install: &Install, rows: &str) {
    install.sql(&format!(
        "INSERT OR IGNORE INTO video_sources(source,first_at) VALUES('films',1);
         DELETE FROM music_access; DELETE FROM video_access; DELETE FROM enrichment_curator_grant;
         {rows}"
    ));
}

fn listens(install: &Install) -> Vec<String> {
    install.list("SELECT principal_id||' '||source FROM music_access ORDER BY 1")
}

fn watches(install: &Install) -> Vec<String> {
    install.list("SELECT principal_id||' '||source||' '||section FROM video_access ORDER BY 1")
}

fn curates(install: &Install) -> Vec<String> {
    install.list("SELECT principal_id FROM enrichment_curator_grant ORDER BY 1")
}

pub(super) const EVERYBODY: &str = "INSERT INTO music_access VALUES('ann','server',1),('cal','server',1),('cal','radio',1);
    INSERT INTO video_access VALUES('ann','films','',1),('cal','films','',1),('dot','films','kids',1),('dot','films','late',1);
    INSERT INTO enrichment_curator_grant VALUES('ann',1),('cal',1);";

const FEWER: &str = "INSERT INTO music_access VALUES('ann','server',1),('cal','radio',1);
    INSERT INTO video_access VALUES('ann','films','',1),('cal','films','kids',5),('dot','films','kids',1);
    INSERT INTO enrichment_curator_grant VALUES('ann',1);";

fn everybody_had(install: &Install) -> PathBuf {
    given(install, EVERYBODY);
    back_up(install)
}

fn only_what_fewer_gives(install: &Install) {
    assert_eq!(listens(install), ["ann server", "cal radio"]);
    assert_eq!(watches(install), ["ann films ", "cal films kids", "dot films kids"]);
    assert_eq!(curates(install), ["ann"]);
}

#[test]
fn access_to_music_films_and_shared_details_taken_away_since_does_not_come_back() {
    let install = Install::new();
    let backup = everybody_had(&install);
    given(&install, FEWER);
    restore(&install, &backup);
    only_what_fewer_gives(&install);
    assert!(effects(&install).access_kept);
}

#[test]
fn undoing_a_restore_leaves_that_access_as_it_was_before_it() {
    let install = Install::new();
    given(&install, FEWER);
    let before = back_up(&install);
    restore(&install, &install.backup());
    only_what_fewer_gives(&install);
    restore(&install, &before);
    only_what_fewer_gives(&install);
}

#[test]
fn an_admin_who_may_not_watch_is_not_let_in_by_a_backup_from_before_the_films() {
    let install = Install::new();
    given(&install, "");
    restore(&install, &install.backup());
    assert_eq!(install.list("SELECT source FROM video_sources"), ["films"]);
    assert_eq!(watches(&install), Vec::<String>::new());
}

#[test]
fn a_new_server_takes_that_access_from_the_backup() {
    let install = Install::new();
    let backup = everybody_had(&install);
    let elsewhere = Install::empty();
    elsewhere.sql("INSERT INTO video_sources(source,first_at) VALUES('others',1)");
    let brought = elsewhere.root.join(LATER);
    fs::rename(backup, &brought).unwrap();
    restore(&elsewhere, &brought);
    assert_eq!(listens(&elsewhere), ["ann server", "cal radio", "cal server"]);
    assert_eq!(
        watches(&elsewhere),
        ["ann films ", "cal films ", "dot films kids", "dot films late"]
    );
    assert_eq!(curates(&elsewhere), ["ann", "cal"]);
    assert_eq!(elsewhere.list("SELECT source FROM video_sources"), ["films"]);
}

#[test]
fn a_book_a_library_refused_since_does_not_open_offline_again() {
    let install = Install::new();
    install.sql("INSERT INTO offline_access VALUES('ann','kept','Kept',1),('ann','refused','Refused',1)");
    let backup = back_up(&install);
    install.sql("DELETE FROM offline_access WHERE work_id='refused'");
    restore(&install, &backup);
    assert_eq!(install.list("SELECT work_id FROM offline_access"), ["kept"]);
}

#[test]
fn access_that_cannot_be_read_is_reported_and_given_to_nobody() {
    let install = Install::new();
    let backup = everybody_had(&install);
    install.sql("DROP TABLE music_access");
    restore(&install, &backup);
    assert_eq!(listens(&install), Vec::<String>::new());
    assert_eq!(watches(&install).len(), 4);
    assert!(!effects(&install).access_kept);
}
