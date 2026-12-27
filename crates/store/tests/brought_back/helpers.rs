use wordperch_store::replace::WITHOUT_WRITES;
use wordperch_store::writes::import_writes;
use wordperch_store::{DATABASE_FILE, Store};

use super::{Trip, Written, asked, everything_in, newest, open, open_file, readers};

const HELPED: &str = r#"
    UPDATE helper SET state='stopped' WHERE id='helper-1';
    INSERT INTO helper_row VALUES('helper-1','alice','picks',1,'tides','{"values":{"book":{"book":"tides"}},"reached":[]}');
    UPDATE helper_due SET next_day=19686, next_at=1701000000, look_at=1701000000 WHERE helper_id='helper-1';
    INSERT INTO helper_run VALUES('run-2','helper-1','alice',1,'pick','time','time:pick:0:1701000000',19679,1701000000,9,'done','Today.',1,'gone-book',NULL);
    INSERT INTO helper_run_row VALUES('run-2','alice',0,'picks','tides',NULL,'{}');
    INSERT INTO helper_waits VALUES('helper-1','alice','keep','book.added');
    INSERT INTO reader_shelf(id,principal_id,kind,name,position,created_at,updated_at) VALUES('shelf-new','alice','collection','Finished',9,1800000000,1800000000);
    INSERT INTO helper_run_shelf VALUES('run-2','alice','shelf-new','tides');
    INSERT INTO helper SELECT 'helper-2',principal_id,example,'Paused one',icon,file,chosen,1,'paused',0,1,'request-9',1800000000,1800000000 FROM helper;
    INSERT INTO helper_reader VALUES('bob','Europe/Madrid','es',NULL,NULL,1);
    UPDATE helper_reader SET zone='Europe/Madrid' WHERE principal_id='alice';
    UPDATE helper_server SET off=1"#;

#[test]
fn helpers_come_back_with_what_they_collected_and_none_that_was_stopped_runs_again() {
    let trip = Trip::new(newest(), Written::Everything).upgraded();
    open(&trip.at("live")).execute_batch(HELPED).unwrap();
    let brought = trip.back().writes.unwrap();
    assert_eq!(brought.left_out, Vec::<String>::new());
    let ready = open(&trip.at("ready"));
    for (sql, wanted) in [
        (
            "SELECT id,state FROM helper ORDER BY id",
            "helper-1|stopped\nhelper-2|paused",
        ),
        ("SELECT book_id FROM helper_row ORDER BY position", "harbor\ntides"),
        ("SELECT helper_id,next_day FROM helper_due", "helper-1|19686"),
        (
            "SELECT id,book_id FROM helper_run ORDER BY id",
            "run-1|harbor\nrun-2|gone-book",
        ),
        ("SELECT count(*) FROM helper_run_row WHERE run_id='run-2'", "1"),
        (
            "SELECT rule,kind FROM helper_waits ORDER BY 1",
            "keep|book.added\nnext|book.finished",
        ),
        (
            "SELECT shelf_id,book_id FROM helper_run_shelf WHERE run_id='run-2'",
            "shelf-new|tides",
        ),
        (
            "SELECT principal_id,zone,off FROM helper_reader ORDER BY 1",
            "alice|Europe/Madrid|0\nbob|Europe/Madrid|1",
        ),
        ("SELECT off FROM helper_server", "1"),
    ] {
        assert_eq!(asked(&ready, sql), wanted, "{sql}");
    }
    drop(ready);
    let database = trip.at("ready").join(DATABASE_FILE);
    let before = everything_in(&database);
    let store = Store::open(&database).unwrap();
    let again = import_writes(&store, &trip.at("writes.json")).unwrap();
    assert_eq!((again.applied, again.kept_newer), (vec![], vec![]));
    drop(store);
    assert_eq!(before, everything_in(&database));

    let older = trip.at("ready").join(WITHOUT_WRITES);
    let store = Store::open(&older).unwrap();
    let by_hand = import_writes(&store, &trip.at("writes.json")).unwrap();
    assert!(by_hand.kept_newer.contains(&("helpers".to_owned(), 1)), "{by_hand:?}");
    drop(store);
    assert_eq!(asked(&open_file(&older), "SELECT off FROM helper_server"), "1");
}

#[test]
fn a_helper_removed_since_does_not_come_back() {
    let trip = Trip::new(newest(), Written::Everything).upgraded();
    open(&trip.at("live"))
        .execute_batch("DELETE FROM helper WHERE id='helper-1'")
        .unwrap();
    trip.back();
    let ready = open(&trip.at("ready"));
    for table in [
        "helper",
        "helper_version",
        "helper_row",
        "helper_due",
        "helper_run",
        "helper_run_row",
        "helper_run_shelf",
        "helper_waits",
        "helper_event",
    ] {
        assert_eq!(asked(&ready, &format!("SELECT count(*) FROM {table}")), "0", "{table}");
    }
}

#[test]
fn helpers_an_admin_allowed_again_since_stay_off_and_that_is_named() {
    let trip = Trip::filled(newest(), Written::Everything, |db| {
        db.execute_batch("UPDATE helper_server SET off=1; UPDATE helper_reader SET off=1")
            .unwrap();
    })
    .upgraded();
    open(&trip.at("live"))
        .execute_batch("UPDATE helper_server SET off=0; UPDATE helper_reader SET off=0")
        .unwrap();
    let brought = trip.back().writes.unwrap();
    assert_eq!(
        brought.left_out,
        [
            "readers' settings for helpers: allowed again since, so it has to be allowed again (1)",
            "whether anybody may use helpers: allowed again since, so it has to be allowed again (1)",
        ]
    );
    let ready = open(&trip.at("ready"));
    let sql = "SELECT off FROM helper_server UNION ALL SELECT off FROM helper_reader";
    assert_eq!(asked(&ready, sql), "1\n1");
}

#[test]
fn a_version_without_helpers_names_them() {
    let trip = Trip::new(readers::WATCHING, Written::Everything).upgraded();
    let live = open(&trip.at("live"));
    readers::write(&live, readers::HELPERS);
    live.execute_batch(HELPED).unwrap();
    drop(live);
    let left_out = trip.back().writes.unwrap().left_out;
    let helpers = "helpers: this build has nowhere to keep them (2)";
    assert!(left_out.iter().any(|named| named == helpers), "{left_out:?}");
}
