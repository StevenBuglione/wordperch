use std::fs;
use std::path::PathBuf;

use rusqlite::Connection;
use wordperch_store::replace::WITHOUT_WRITES;
use wordperch_store::writes::{Returned, return_left_out};
use wordperch_store::{DATABASE_FILE, Store, migrate};

use super::{EDITED_BOOK, Trip, Written, asked, everything_in, newest, open, readers};

const LINKS: &str = "SELECT id,removed_at IS NOT NULL,why,quote FROM notebook_pair ORDER BY id";
const REMOVED_LINK: &str = "
    INSERT INTO notebook_pair SELECT 'pair-2',principal_id,page_id,'b9',book_id,source,'',other_page_id,'b9',other_book_id,
        other_source,'','',places,created_at,1700009000000 FROM notebook_pair WHERE id='pair-1'";

pub(super) struct Again<'a> {
    trip: &'a Trip,
    store: Store,
}

impl<'a> Again<'a> {
    pub(super) fn after(trip: &'a Trip, meanwhile: &str) -> Self {
        trip.back().writes.unwrap();
        fs::create_dir(trip.at("kept")).unwrap();
        fs::copy(trip.at("writes.json"), trip.at("kept/writes.json")).unwrap();
        if trip.at("aside.json").exists() {
            fs::copy(trip.at("aside.json"), trip.at("kept/aside.json")).unwrap();
        }
        fs::copy(trip.at("ready").join(WITHOUT_WRITES), Self::kept(trip)).unwrap();
        fs::create_dir(trip.at("again")).unwrap();
        fs::copy(
            trip.at("ready").join(DATABASE_FILE),
            trip.at("again").join(DATABASE_FILE),
        )
        .unwrap();
        open(&trip.at("again")).execute_batch(meanwhile).unwrap();
        migrate(&trip.at("again"), &trip.at("again.assets")).unwrap();
        let store = Store::open(trip.at("again").join(DATABASE_FILE)).unwrap();
        Self { trip, store }
    }

    fn kept(trip: &Trip) -> PathBuf {
        trip.at("kept").join(WITHOUT_WRITES)
    }

    pub(super) fn returned(&self) -> Returned {
        return_left_out(&self.store, &self.trip.at("kept")).unwrap()
    }

    pub(super) fn db(&self) -> Connection {
        open(&self.trip.at("again"))
    }

    pub(super) fn says(&self, sql: &str) -> String {
        asked(&self.db(), sql)
    }
}

fn counted(name: &str, count: usize) -> Vec<(String, usize)> {
    vec![(name.to_owned(), count)]
}

#[test]
fn a_link_and_a_removed_link_return_once_the_new_version_is_back() {
    let trip = Trip::new(readers::NOTE_PAIRS - 1, Written::Everything).upgraded();
    let live = open(&trip.at("live"));
    readers::write(&live, readers::NOTE_PAIRS);
    live.execute_batch(REMOVED_LINK).unwrap();
    drop(live);
    let again = Again::after(&trip, "");
    assert_eq!(again.says(LINKS), "");
    let found = again.returned();
    let links = "notes on two books that belong together";
    assert_eq!(
        (found.returned, found.out_of_sight),
        (counted(links, 1), counted(links, 1))
    );
    assert_eq!((&found.changed_since, &found.refused), (&vec![], &vec![]));
    assert_eq!(
        again.says(LINKS),
        "pair-1|0|Both are about what is lost.|The tide keeps it.\npair-2|1||"
    );
    let before = everything_in(&trip.at("again").join(DATABASE_FILE));
    assert_eq!(again.returned(), Returned::default());
    assert_eq!(before, everything_in(&trip.at("again").join(DATABASE_FILE)));
}

#[test]
fn a_removal_that_is_remembered_again_is_nothing_that_came_back() {
    let trip = Trip::new(readers::NOTE_PAIRS - 1, Written::Everything).upgraded();
    let live = open(&trip.at("live"));
    readers::write(&live, readers::NOTE_PAIRS);
    live.execute_batch(REMOVED_LINK).unwrap();
    live.execute_batch("DELETE FROM notebook_pair WHERE id='pair-1'")
        .unwrap();
    drop(live);
    let again = Again::after(&trip, "");
    let found = again.returned();
    assert_eq!(again.says(LINKS), "pair-2|1||");
    assert_eq!(found.to_json(), r#"{"returned":0,"kinds":[],"waiting":false}"#);
}

#[test]
fn what_was_changed_or_removed_on_the_older_version_stays_that_way() {
    let trip = Trip::new(readers::NOTE_PAIRS - 1, Written::Everything).upgraded();
    let live = open(&trip.at("live"));
    readers::write(&live, readers::NOTE_PAIRS);
    live.execute_batch(
        "UPDATE reader_note SET body='Since the update.', revision=8, updated_at=1800000000 WHERE id='note-1';
         UPDATE notebook_page SET title='Since the update', revision=9, updated_at=1800000000000 WHERE id='page-tide'",
    )
    .unwrap();
    drop(live);
    let again = Again::after(
        &trip,
        "DELETE FROM reader_note WHERE id='note-1';
         UPDATE notebook_page SET title='After going back', revision=10, updated_at=1800000001000 WHERE id='page-tide';
         DELETE FROM reader_book_rating",
    );
    assert_eq!(
        again.returned().returned,
        counted("notes on two books that belong together", 1)
    );
    for (sql, wanted) in [
        ("SELECT count(*) FROM reader_note WHERE id='note-1'", "0"),
        ("SELECT count(*) FROM reader_book_rating", "0"),
        (
            "SELECT title FROM notebook_page WHERE id='page-tide'",
            "After going back",
        ),
    ] {
        assert_eq!(again.says(sql), wanted, "{sql}");
    }
}

#[test]
fn a_link_to_notes_that_are_gone_stays_away() {
    let trip = Trip::new(readers::NOTE_PAIRS - 1, Written::Everything).upgraded();
    readers::write(&open(&trip.at("live")), readers::NOTE_PAIRS);
    let again = Again::after(&trip, "DELETE FROM notebook_page WHERE id='page-kay'");
    let found = again.returned();
    assert_eq!((found.returned, again.says(LINKS).as_str()), (vec![], ""));
    assert!(
        found
            .refused
            .iter()
            .all(|(why, _)| why.contains("its page is not on this server"))
    );
}

const DATES: &str = r#"
    INSERT INTO home_date(id,title,starts,ends,words,created_at,yearly) VALUES
        ('date-kept','Founding day','2020-05-04','2020-05-04','["port"]',1800000000,1),
        ('date-moved','Regatta','2020-06-04','2020-06-04','["boat"]',1800000000,1),
        ('date-gone','Old fair','2020-07-04','2020-07-04','["fair"]',1800000000,1)"#;

#[test]
fn a_part_that_had_no_place_returns_only_to_what_nobody_changed_since() {
    let trip = Trip::new(147, Written::Everything).upgraded();
    open(&trip.at("live")).execute_batch(DATES).unwrap();
    let again = Again::after(
        &trip,
        "UPDATE home_date SET starts='2020-06-11', ends='2020-06-11' WHERE id='date-moved';
         DELETE FROM home_date WHERE id='date-gone'",
    );
    let dates = "SELECT id,starts,yearly FROM home_date WHERE created_at=1800000000 ORDER BY id";
    assert_eq!(again.says(dates), "date-kept|2020-05-04|0\ndate-moved|2020-06-11|0");
    let found = again.returned();
    assert_eq!(found.returned, counted("dates on the home page", 1));
    assert_eq!(found.changed_since, counted("dates on the home page", 1));
    assert_eq!(again.says(dates), "date-kept|2020-05-04|1\ndate-moved|2020-06-11|0");
}

#[test]
fn details_the_older_version_refused_return_and_the_ones_it_took_stay_as_they_are() {
    for schema in [146, 144] {
        let trip = Trip::new(schema, Written::Everything).upgraded();
        open(&trip.at("live")).execute_batch(EDITED_BOOK).unwrap();
        let again = Again::after(
            &trip,
            "UPDATE own_detail SET value='\"Quieter\"', edited_at=1800000009 WHERE copy_id='diary' AND field='title'",
        );
        assert_eq!(again.returned().returned, counted("own book details", 2), "{schema}");
        assert_eq!(
            again.says("SELECT field,value FROM own_detail WHERE copy_id='diary' AND edited_at>=1800000000 ORDER BY 1"),
            "number|2\nseries|\"Harbour Diaries\"\ntitle|\"Quieter\"",
            "{schema}"
        );
    }
}

const WAITING: &str = "
    INSERT INTO helper_waits VALUES('helper-1','alice','keep','book.added');
    UPDATE helper SET changed_at=1800000000 WHERE id='helper-1'";
const WAITS: &str = "SELECT rule,kind FROM helper_waits WHERE rule='keep'";

#[test]
fn what_a_helper_waits_for_returns_unless_somebody_changed_the_helper() {
    for (meanwhile, wanted) in [
        ("", "keep|book.added"),
        ("UPDATE helper SET state='stopped', changed_at=1800000009", ""),
        ("DELETE FROM helper", ""),
    ] {
        let trip = Trip::new(readers::HELPERS, Written::Everything).upgraded();
        open(&trip.at("live")).execute_batch(WAITING).unwrap();
        let again = Again::after(&trip, meanwhile);
        again.returned();
        assert_eq!(again.says(WAITS), wanted, "{meanwhile}");
        let rows = "SELECT count(*) FROM helper_row";
        assert_eq!(again.says(rows) == "0", meanwhile.starts_with("DELETE"), "{meanwhile}");
    }
}

#[test]
fn helpers_turned_off_since_are_off_again_and_access_is_never_given_back() {
    let trip = Trip::new(readers::WATCHING, Written::Everything).upgraded();
    let live = open(&trip.at("live"));
    readers::write(&live, readers::HELPERS);
    live.execute_batch(
        "UPDATE helper_server SET off=1;
         INSERT INTO video_access VALUES('bob','video.example','',1800000000);
         INSERT INTO music_access VALUES('bob','server',1800000005);
         INSERT INTO voice_consent(principal_id,agent,destination,given_at) SELECT 'bob','another',destination,given_at
             FROM voice_consent WHERE principal_id='alice'",
    )
    .unwrap();
    drop(live);
    let again = Again::after(&trip, "");
    assert!(again.returned().returned.iter().any(|(name, _)| name == "helpers"));
    for (sql, wanted) in [
        ("SELECT off FROM helper_server", "1"),
        ("SELECT id FROM helper", "helper-1"),
        ("SELECT count(*) FROM video_access WHERE principal_id='bob'", "0"),
        ("SELECT count(*) FROM music_access WHERE principal_id='bob'", "0"),
        ("SELECT count(*) FROM voice_consent WHERE agent='another'", "0"),
        ("PRAGMA foreign_key_check", ""),
    ] {
        assert_eq!(again.says(sql), wanted, "{sql}");
    }
}

#[test]
fn it_waits_on_while_the_version_still_has_no_place() {
    let trip = Trip::new(newest(), Written::Everything).upgraded();
    trip.back().writes.unwrap();
    let kept = trip.at("kept");
    fs::create_dir(&kept).unwrap();
    let text = fs::read_to_string(trip.at("writes.json")).unwrap();
    let mut file: serde_json::Value = serde_json::from_str(&text).unwrap();
    file["kinds"]["something newer still"] = serde_json::json!({ "changed": [{ "id": "one" }] });
    fs::write(kept.join("writes.json"), file.to_string()).unwrap();
    fs::copy(trip.at("ready").join(WITHOUT_WRITES), kept.join(WITHOUT_WRITES)).unwrap();
    let store = Store::open(trip.at("live").join(DATABASE_FILE)).unwrap();
    let found = return_left_out(&store, &kept).unwrap();
    assert_eq!(found.waiting, ["something newer still"]);
    assert_eq!(found.returned, vec![]);
    assert_eq!(
        return_left_out(&store, &kept).unwrap().waiting,
        ["something newer still"]
    );
}

#[test]
fn a_part_without_a_place_in_this_version_either_waits_with_the_rest_of_its_kind() {
    let trip = Trip::new(147, Written::Everything).upgraded();
    open(&trip.at("live")).execute_batch(DATES).unwrap();
    let again = Again::after(&trip, "");
    let file = trip.at("kept/writes.json");
    let text = fs::read_to_string(&file).unwrap();
    let later = text.replace(r#""yearly": 1"#, r#""yearly": 1, "moons": 3"#);
    assert_ne!(text, later);
    fs::write(&file, later).unwrap();
    let found = again.returned();
    assert_eq!(found.waiting, ["dates on the home page"]);
    assert_eq!(
        again.says("SELECT count(*) FROM home_date WHERE yearly=1 AND created_at=1800000000"),
        "0"
    );
    fs::write(&file, text).unwrap();
    assert_eq!(again.returned().returned, counted("dates on the home page", 3));
}

#[test]
fn what_came_back_and_was_then_removed_does_not_come_back_again() {
    let trip = Trip::new(readers::NOTE_PAIRS - 1, Written::Everything).upgraded();
    readers::write(&open(&trip.at("live")), readers::NOTE_PAIRS);
    let again = Again::after(&trip, "");
    again.returned();
    again.db().execute_batch("DELETE FROM notebook_pair").unwrap();
    assert_eq!(
        (again.returned(), again.says(LINKS)),
        (Returned::default(), String::new())
    );
}

#[test]
fn writes_from_another_server_are_refused() {
    let trip = Trip::new(newest(), Written::Everything).upgraded();
    let again = Again::after(&trip, "");
    let file = trip.at("kept/writes.json");
    let text = fs::read_to_string(&file).unwrap();
    fs::write(&file, text.replace("installation-1", "installation-2")).unwrap();
    let error = return_left_out(&again.store, &trip.at("kept")).unwrap_err();
    assert_eq!(error.to_string(), "These writes come from another installation.");
}
