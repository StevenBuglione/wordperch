use std::collections::{HashMap, HashSet};

use rusqlite::Connection;
use serde_json::{Value, json};
use wordperch_library::Library;
use wordperch_reading::restore::{self, Here};
use wordperch_reading::{Reading, archive, forget};
use wordperch_reading_api::music::{BookMusic as _, Choice, Chosen, Kind, Part};
use wordperch_store::Error;

use super::{count, store};

const NOW: i64 = 1_772_625_600;

type Music = Reading<Library>;

fn pick(kind: Kind, item: &str) -> Choice {
    if kind == Kind::None {
        return Choice::silence();
    }
    Choice {
        kind,
        source: "fixture.music".into(),
        item: item.into(),
        title: format!("The {item}"),
    }
}

fn choose(db: &Connection, reader: &str, book: &str) -> Result<(), Error> {
    let chapters = ["a.xhtml".to_owned()];
    let quiet = ["b.xhtml".to_owned()];
    let part = |hrefs| Part::Chapters { edition: "e1", hrefs };
    Music::choose(db, reader, book, Part::Book, Some(&pick(Kind::Album, "evening")), NOW)?;
    if book == "lantern" {
        Music::choose(db, reader, book, part(&chapters), Some(&pick(Kind::Track, "tide")), NOW)?;
        Music::choose(db, reader, book, part(&quiet), Some(&pick(Kind::None, "")), NOW)?;
    }
    Music::switch(db, reader, book, true, NOW)
}

fn chosen(db: &Connection, reader: &str, book: &str) -> Chosen {
    Music::chosen(db, reader, book, Some("e1")).unwrap()
}

fn nothing(chosen: &Chosen) -> bool {
    !chosen.on && chosen.book.is_none() && chosen.chapters.is_empty()
}

fn export(db: &Connection, reader: &str) -> Value {
    serde_json::to_value(archive::archive::<Library>(db, reader, NOW).unwrap()).unwrap()
}

#[test]
fn the_music_of_a_book_and_its_chapters_goes_out_and_comes_back_switched_off() {
    let (_here, first) = store();
    let written = first
        .write(|db| {
            choose(db, "ann", "lantern")?;
            choose(db, "bob", "harbour")?;
            Ok::<_, Error>(export(db, "ann"))
        })
        .unwrap();
    let music: Vec<Value> = written["music"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| json!([m["bookId"], m["href"], m["kind"], m["item"], m["itemTitle"]]))
        .collect();
    assert_eq!(
        music,
        [
            json!(["lantern", "", "album", "evening", "The evening"]),
            json!(["lantern", "a.xhtml", "track", "tide", "The tide"]),
            json!(["lantern", "b.xhtml", "none", "", ""]),
        ],
        "only Ann's own, with the title each had"
    );

    let (_there, second) = store();
    let archive = restore::parse(&written.to_string()).expect("the export reads");
    assert_eq!(archive.books(), ["lantern"]);
    let visible: HashSet<String> = ["lantern".to_owned()].into();
    let editions: HashMap<String, (String, String)> =
        [("lantern".to_owned(), ("e1".to_owned(), "sha-1".to_owned()))].into();
    let here = Here {
        visible: &visible,
        editions: &editions,
    };
    second
        .write(|db| {
            let mine = pick(Kind::Playlist, "mine");
            Music::choose(db, "bob", "lantern", Part::Book, Some(&mine), NOW)?;
            let report = restore::restore::<Library>(db, "ann", &archive, &here, NOW)?;
            assert_eq!(report.music, 3);
            let back = chosen(db, "ann", "lantern");
            assert_eq!(back.book, Some(pick(Kind::Album, "evening")));
            assert_eq!(
                back.chapters,
                [
                    ("a.xhtml".to_owned(), pick(Kind::Track, "tide")),
                    ("b.xhtml".to_owned(), pick(Kind::None, "")),
                ]
            );
            assert!(!back.on, "an import never starts music");
            assert_eq!(chosen(db, "bob", "lantern").book, Some(mine));

            let later = pick(Kind::Album, "morning");
            Music::choose(db, "ann", "lantern", Part::Book, Some(&later), NOW)?;
            let again = restore::restore::<Library>(db, "ann", &archive, &here, NOW)?;
            assert_eq!(again.music, 0);
            assert_eq!(chosen(db, "ann", "lantern").book, Some(later), "a newer choice stays");
            Ok::<_, Error>(())
        })
        .unwrap();
}

#[test]
fn forgetting_a_book_or_deleting_a_profile_takes_its_music_and_nobody_elses() {
    let (_dir, store) = store();
    store
        .write(|db| {
            for (reader, book) in [("ann", "lantern"), ("ann", "harbour"), ("bob", "lantern")] {
                choose(db, reader, book)?;
            }
            forget::forget_book::<Library>(db, "ann", "lantern")?;
            assert!(nothing(&chosen(db, "ann", "lantern")));
            assert!(chosen(db, "ann", "harbour").on);
            assert!(chosen(db, "ann", "harbour").book.is_some());
            assert_eq!(export(db, "ann")["music"].as_array().unwrap().len(), 1);

            forget::delete_profile(db, "ann")?;
            for table in ["reader_music", "reader_music_book"] {
                let left = format!("SELECT count(*) FROM {table} WHERE principal_id='ann'");
                assert_eq!(count(db, &left), 0, "{table}");
            }
            let theirs = chosen(db, "bob", "lantern");
            assert!(theirs.on && theirs.book.is_some());
            assert_eq!(theirs.chapters.len(), 2);
            Ok::<_, Error>(())
        })
        .unwrap();
}
