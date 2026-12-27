use std::fs;

use rusqlite::Connection;
use wordperch_store::DATABASE_FILE;

use super::again::Again;
use super::{Trip, Written, asked, newest, open, readers};

const BEFORE_THE_DIARY: u64 = readers::NOTE_PAIRS;
const DIARY: &str = include_str!("../../../helpers/examples/en/reading-diary.json");
const WRITTEN: &str = r#"
    INSERT INTO notebook_page(id,principal_id,kind,author,title,title_by,title_revision,title_change,layout,layout_by,layout_change,revision,created_at,updated_at,state_change)
        VALUES('page-diary','alice','page','reader','Reading diary','reader',1,'change-9','plain','reader','change-9',1,1800000002000,1800000002000,'change-9');
    INSERT INTO helper SELECT 'diary',principal_id,'reading-diary','Reading diary','leaf',?1,'{"lines":1}',2,'on',0,1,'request-9',1800000000,1800000000 FROM helper WHERE id='helper-1';
    INSERT INTO helper_version VALUES('diary','alice',1,?1,'{}',1800000000),('diary','alice',2,?1,'{"lines":1}',1800000001);
    INSERT INTO helper_row VALUES('diary','alice','~page',0,NULL,'{"values":{"page":"page-diary"}}'),
        ('diary','alice','~diary',0,'harbor','{"values":{"book":{"book":"harbor"}}}');
    INSERT INTO helper_waits VALUES('diary','alice','write','book.finished');
    INSERT INTO helper_run VALUES('run-diary','diary','alice',2,'write','event','event:9',19679,1800000003,9,'done',NULL,0,'harbor',NULL);
    INSERT INTO helper_run_row VALUES('run-diary','alice',0,'~diary','harbor',NULL,'{}');
    UPDATE helper SET name='Every evening', changed_at=1800000004 WHERE id='helper-1'"#;
const NAMED: &str = "helpers: this version doesn't know what they do, so they come back with the next update (1)";
const HELPERS: &str = "SELECT id,name,state,version FROM helper ORDER BY id";

fn everything_of_helpers(db: &Connection) -> String {
    let tables = [
        "helper",
        "helper_version",
        "helper_row",
        "helper_waits",
        "helper_due",
        "helper_run",
        "helper_run_row",
        "helper_run_shelf",
    ];
    let told = tables.map(|table| asked(db, &format!("SELECT * FROM {table} ORDER BY 1,2,3")));
    told.join("\n")
}

fn writes_a_diary(trip: &Trip) -> String {
    let live = open(&trip.at("live"));
    let quoted = format!("'{}'", DIARY.replace('\'', "''"));
    live.execute_batch(&WRITTEN.replace("?1", &quoted)).unwrap();
    everything_of_helpers(&live)
}

#[test]
fn a_diary_waits_for_the_next_update_and_comes_back_whole() {
    let trip = Trip::new(BEFORE_THE_DIARY, Written::Everything).upgraded();
    let everything = writes_a_diary(&trip);
    let again = Again::after(&trip, "");
    let older = open(&trip.at("ready"));
    assert_eq!(asked(&older, HELPERS), "helper-1|Every evening|on|1");
    assert_eq!(
        asked(&older, "SELECT count(*) FROM helper_run WHERE id='run-diary'"),
        "0"
    );
    let page = "SELECT title FROM notebook_page WHERE id='page-diary'";
    assert_eq!(asked(&older, page), "Reading diary", "what it wrote stays readable");
    assert!(
        !fs::read_to_string(trip.at("writes.json"))
            .unwrap()
            .contains("run-diary")
    );

    let found = again.returned();
    assert_eq!(found.waiting, Vec::<String>::new());
    assert_eq!((&found.changed_since, &found.refused), (&vec![], &vec![]));
    assert_eq!(everything_of_helpers(&again.db()), everything);
    let nothing = r#"{"returned":0,"kinds":[],"waiting":false}"#;
    assert_eq!(again.returned().to_json(), nothing, "it comes back once");
}

#[test]
fn what_an_older_version_does_not_know_is_named() {
    for schema in [BEFORE_THE_DIARY, readers::WATCHING] {
        let trip = Trip::new(schema, Written::Everything).upgraded();
        if schema == readers::WATCHING {
            readers::write(&open(&trip.at("live")), readers::HELPERS);
        }
        writes_a_diary(&trip);
        let brought = trip.back().writes.unwrap();
        assert!(
            brought.left_out.iter().any(|named| named == NAMED),
            "{:?}",
            brought.left_out
        );
    }
}

#[test]
fn a_diary_that_was_already_on_the_older_version_is_taken_out_with_all_it_did() {
    let trip = Trip::filled(BEFORE_THE_DIARY, Written::Everything, |db| {
        let quoted = format!("'{}'", DIARY.replace('\'', "''"));
        db.execute_batch(&WRITTEN.replace("?1", &quoted)).unwrap();
    })
    .upgraded();
    let everything = everything_of_helpers(&open(&trip.at("live")));
    let again = Again::after(&trip, "");
    assert_eq!(asked(&open(&trip.at("ready")), HELPERS), "helper-1|Every evening|on|1");
    again.returned();
    assert_eq!(everything_of_helpers(&again.db()), everything);
}

#[test]
fn a_diary_waits_as_long_as_no_version_knows_it() {
    let trip = Trip::new(BEFORE_THE_DIARY, Written::Everything).upgraded();
    let everything = writes_a_diary(&trip);
    let again = Again::after(&trip, "");
    let file = trip.at("kept/aside.json");
    let whole = fs::read_to_string(&file).unwrap();
    let later = whole.replace("\"sourceSchema\": 156", "\"sourceSchema\": 9999");
    assert_ne!(later, whole);
    fs::write(&file, later).unwrap();
    assert!(again.returned().to_json().contains(r#""waiting":true"#));
    assert_eq!(again.says("SELECT count(*) FROM helper WHERE id='diary'"), "0");
    fs::write(&file, whole).unwrap();
    again.returned();
    assert_eq!(everything_of_helpers(&again.db()), everything);
}

#[test]
fn a_version_that_knows_the_diary_keeps_it() {
    let trip = Trip::new(newest(), Written::Everything).upgraded();
    let everything = writes_a_diary(&trip);
    let brought = trip.back().writes.unwrap();
    assert_eq!(brought.left_out, Vec::<String>::new());
    assert_eq!(everything_of_helpers(&open(&trip.at("ready"))), everything);
    assert!(!trip.at("aside.json").exists());
    assert!(trip.at("ready").join(DATABASE_FILE).exists());
}
