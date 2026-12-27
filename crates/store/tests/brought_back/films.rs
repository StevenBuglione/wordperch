use std::fs;

use wordperch_store::writes::import_writes;
use wordperch_store::{DATABASE_FILE, Store};

use super::{Trip, Written, asked, everything_in, newest, open, readers};

const WATCHED: &str = "
    INSERT INTO screen_works(id,kind,parent,number,title,name,added_at,filed) VALUES('series','SERIES',NULL,NULL,'The Coast','the coast',1800000000,'coast');
    INSERT INTO screen_works(id,kind,parent,number,title,name,added_at) VALUES('season','SEASON',NULL,1,'Season 1','season 1',1800000000),
        ('unseen','FILM',NULL,NULL,'Unseen','unseen',1800000000);
    INSERT INTO screen_works(rowid,id,kind,parent,number,title,name,added_at) VALUES(-2,'episode','EPISODE','season',1,'Low Water','low water',1800000000);
    UPDATE screen_works SET rowid=-1, parent='series' WHERE id='season';
    INSERT INTO screen_identifiers VALUES('series','name','the coast|');
    INSERT INTO watch_places VALUES('alice','episode',600000,1800000,NULL,1,1800000000000,'Tablet'),
        ('bob','episode',0,1800000,1800000000000,0,1800000000000,NULL);
    UPDATE watch_places SET at_ms=0, going=0, finished_at=1800000000000, changed_at=1800000000000 WHERE principal_id='alice' AND work='film-1';
    INSERT INTO watch_history VALUES('play-2','alice','episode',1799999000000,1800000000000);
    DELETE FROM watch_off_tv;
    INSERT INTO watch_off_tv VALUES('alice','series');
    UPDATE screen_works SET filed='harbour again' WHERE id='film-1';
    INSERT INTO video_access VALUES('bob','video.example','',1800000000);
    DELETE FROM video_access WHERE principal_id='alice'";

const ACCESS_TO_FILMS: &str = "who may see films: given or changed since, so it has to be given again (1)";

#[test]
fn places_in_films_come_back_with_their_series_and_who_may_watch_never_does() {
    let trip = Trip::new(newest(), Written::Everything).upgraded();
    open(&trip.at("live")).execute_batch(WATCHED).unwrap();
    let brought = trip.back().writes.unwrap();
    let ready = open(&trip.at("ready"));
    for (sql, wanted) in [
        (
            "SELECT principal_id,work,at_ms,going,finished_at IS NOT NULL FROM watch_places ORDER BY 1,2",
            "alice|episode|600000|1|0\nalice|film-1|0|0|1\nbob|episode|0|0|1",
        ),
        (
            "SELECT id,work FROM watch_history ORDER BY id",
            "play-1|film-1\nplay-2|episode",
        ),
        ("SELECT work FROM watch_off_tv", "series"),
        (
            "SELECT id,parent,filed FROM screen_works WHERE id<>'film-1' ORDER BY id",
            "episode|season|-\nseason|series|-\nseries|-|coast",
        ),
        ("SELECT value FROM screen_identifiers WHERE work='series'", "the coast|"),
        ("SELECT count(*) FROM video_access", "0"),
        ("PRAGMA foreign_key_check", ""),
    ] {
        assert_eq!(asked(&ready, sql), wanted, "{sql}");
    }
    assert_eq!(brought.left_out, [ACCESS_TO_FILMS]);
    drop(ready);
    let before = everything_in(&trip.at("ready").join(DATABASE_FILE));
    let store = Store::open(trip.at("ready").join(DATABASE_FILE)).unwrap();
    let again = import_writes(&store, &trip.at("writes.json")).unwrap();
    assert_eq!((again.applied, again.removed, again.replaced), (vec![], vec![], None));
    assert_eq!(before, everything_in(&trip.at("ready").join(DATABASE_FILE)));
}

const OWN_DATES: &str = r#"
    INSERT INTO home_date(id,title,starts,ends,words,created_at,yearly) VALUES
        ('date-new','Winter club','2027-01-04','2027-01-05','["snow"]',1800000000,0),
        ('date-year','Ada''s birthday','1990-05-04','1990-05-04','[]',1800000000,1);
    UPDATE home_setting SET body='{"holidays":false,"frozen":null,"off":["summer"],"pinned":null}'"#;

#[test]
fn places_in_films_and_yearly_dates_are_named_where_the_older_version_has_no_place_for_them() {
    let trip = Trip::new(147, Written::Everything).upgraded();
    let live = open(&trip.at("live"));
    readers::write(&live, readers::WATCHING);
    live.execute_batch(WATCHED).unwrap();
    live.execute_batch(OWN_DATES).unwrap();
    drop(live);
    let brought = trip.back().writes.unwrap();
    let mut left_out = brought.left_out;
    left_out.sort();
    assert_eq!(
        left_out,
        [
            "dates on the home page: a part of them has no place in this version (1)",
            "dates on the home page: this version shows no books for a date without words (1)",
            "films kept off shared screens: this build has nowhere to keep them (1)",
            "films watched: this build has nowhere to keep them (2)",
            "places in films: this build has nowhere to keep them (3)",
            "the home page: this version can't leave out holidays, so they show again (1)",
            ACCESS_TO_FILMS,
        ]
    );
    let ready = open(&trip.at("ready"));
    assert_eq!(
        asked(
            &ready,
            "SELECT id,starts,words FROM home_date WHERE created_at=1800000000 ORDER BY id"
        ),
        "date-new|2027-01-04|[\"snow\"]\ndate-year|1990-05-04|[]"
    );
    assert_eq!(asked(&ready, "SELECT count(*) FROM video_access"), "0");
    let file = fs::read_to_string(trip.at("writes.json")).unwrap();
    assert!(file.contains("\"at_ms\": 600000") && file.contains("\"yearly\": 1"));
}

#[test]
fn own_dates_and_the_holidays_switch_come_back_whole() {
    let trip = Trip::new(newest(), Written::Everything).upgraded();
    open(&trip.at("live")).execute_batch(OWN_DATES).unwrap();
    let brought = trip.back().writes.unwrap();
    assert_eq!(brought.left_out, Vec::<String>::new());
    let ready = open(&trip.at("ready"));
    assert_eq!(
        asked(&ready, "SELECT yearly,words FROM home_date WHERE id='date-year'"),
        "1|[]"
    );
    assert_eq!(
        asked(&ready, "SELECT json_extract(body,'$.holidays') FROM home_setting"),
        "0"
    );
}
