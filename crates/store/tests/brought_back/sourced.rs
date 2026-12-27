use super::again::Again;
use super::{Trip, Written, asked, newest, open, readers};

const CHOSEN: &str = r#"
    INSERT INTO source_state(source,name,enabled) VALUES('new-source','New source',1);
    INSERT INTO book_answer(connection_id,book,source,outcome,records,chosen,source_version,shape,asked_at,again_at)
        VALUES('kavita','1','new-source','found','[{"title":"Tides"}]',1,'1',1,1800000000,4000000000)"#;
const ANSWERS: &str = "SELECT source,records,chosen FROM book_answer WHERE source='new-source'";
const ANSWER: &str = r#"new-source|[{"title":"Tides"}]|1"#;
const SOURCE: &str = "SELECT enabled FROM source_state WHERE source='new-source'";
const LEFT_OUT: &str = "chosen book details: its source is not on this server (1)";

fn chosen_since(schema: u64) -> Trip {
    let trip = Trip::new(schema, Written::Everything).upgraded();
    open(&trip.at("live")).execute_batch(CHOSEN).unwrap();
    trip
}

#[test]
fn a_chosen_detail_from_a_source_the_older_version_lacks_returns_by_itself() {
    let trip = chosen_since(newest());
    let again = Again::after(&trip, "");
    assert_eq!(asked(&open(&trip.at("ready")), ANSWERS), "");
    let found = again.returned();
    assert_eq!(
        (again.says(ANSWERS), again.says(SOURCE)),
        (ANSWER.to_owned(), "0".to_owned())
    );
    assert_eq!((&found.changed_since, &found.refused), (&vec![], &vec![]));
    let told = r#"{"returned":1,"kinds":["chosen book details"],"waiting":true}"#;
    assert_eq!(found.to_json(), told, "it waits in case the source isn't here yet");

    again
        .db()
        .execute("DELETE FROM source_state WHERE source='new-source'", [])
        .unwrap();
    assert_eq!(again.says(ANSWERS), "");
    again
        .db()
        .execute(
            "INSERT INTO source_state(source,name,enabled) VALUES('new-source','New source',0)",
            [],
        )
        .unwrap();
    assert!(again.returned().to_json().contains(r#""waiting":false"#));
    assert_eq!(again.says(ANSWERS), ANSWER);
    again
        .db()
        .execute("DELETE FROM book_answer WHERE source='new-source'", [])
        .unwrap();
    again.returned();
    assert_eq!(again.says(ANSWERS), "", "it returns once");
}

#[test]
fn a_detail_from_a_missing_source_is_named_plainly() {
    let trip = chosen_since(newest());
    assert_eq!(trip.back().writes.unwrap().left_out, [LEFT_OUT]);
}

#[test]
fn a_chosen_detail_returns_to_a_version_that_had_no_place_for_any() {
    for schema in [readers::ADDED_BOOKS, readers::FITTED_BOOKS] {
        let trip = chosen_since(schema);
        let again = Again::after(&trip, "");
        again.returned();
        assert_eq!(again.says(ANSWERS), ANSWER, "{schema}");
    }
}

const ASKED: &str = r#"
    INSERT INTO book_lookup(connection_id,book,state,asked) VALUES
        ('kavita','as the file says','left',0), ('kavita','none of these','unknown',1), ('kavita','by itself','certain',0);
    INSERT INTO book_lookup(connection_id,book,state,asked,question_id,question) VALUES
        ('kavita','still open','asking',1,'q1','[{"id":"r1","source":"new-source","record":{"title":"Tides"}}]')"#;
const LOOKED_UP: &str =
    "SELECT book,state,asked,question_id FROM book_lookup WHERE connection_id='kavita' ORDER BY book";

#[test]
fn nobody_is_asked_twice_which_book_it_is() {
    let trip = Trip::new(newest(), Written::Everything).upgraded();
    let earlier = asked(&open(&trip.at("live")), LOOKED_UP);
    open(&trip.at("live")).execute_batch(ASKED).unwrap();
    let writes = trip.back().writes.unwrap();
    assert!(
        !writes.left_out.iter().any(|one| one.contains("which book it is")),
        "{:?}",
        writes.left_out
    );
    let back = asked(&open(&trip.at("ready")), LOOKED_UP);
    for kept in [
        "as the file says|left|0",
        "none of these|unknown|1",
        "still open|asking|1|q1",
    ] {
        assert!(back.contains(kept), "{kept}: {back}");
    }
    assert!(!back.contains("by itself"), "looked up again without asking: {back}");
    assert_eq!(earlier, "");
}
