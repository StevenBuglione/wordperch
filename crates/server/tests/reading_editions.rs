#![expect(
    clippy::unwrap_used,
    reason = "the shared helpers fail the test the way a test would"
)]

use rusqlite::{Connection, params};
use serde_json::Value;
use wordperch_content::blocks::reading_blocks;
use wordperch_core::reading::checkpoint::{CheckpointRequest, Reading};
use wordperch_library::Library;
use wordperch_library::notes::{self, Input, Note, Place};
use wordperch_reading::position::{self, Saved};
use wordperch_reading::prepared::{self, Carried, Contents, Section};
use wordperch_reading::{evidence, marks};
use wordperch_store::{DATABASE_FILE, Error, Store, migrations};

#[path = "reading_editions/again.rs"]
mod again;

const NOW: i64 = 1_772_625_600;

struct Shelf {
    _dir: tempfile::TempDir,
    store: Store,
    old: Vec<(String, String)>,
    new: Vec<(String, String)>,
}

fn text_of<'a>(section: &'a Value, key: &str) -> &'a str {
    section.get(key).and_then(Value::as_str).unwrap()
}

fn sections(editions: &Value, key: &str) -> Vec<(String, String)> {
    editions
        .get(key)
        .and_then(Value::as_array)
        .unwrap()
        .iter()
        .map(|s| (text_of(s, "file").to_owned(), text_of(s, "canonicalText").to_owned()))
        .collect()
}

fn shelf() -> Shelf {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(DATABASE_FILE);
    let db = Connection::open(&path).unwrap();
    for migration in migrations() {
        if migration.transactional {
            db.execute_batch(&format!("BEGIN;\n{}\nCOMMIT;", migration.sql))
                .unwrap();
        } else {
            db.execute_batch(migration.sql).unwrap();
        }
    }
    db.execute_batch(
        "INSERT OR IGNORE INTO installation(singleton,id) VALUES (1,'test-installation');
         INSERT INTO library_connection(id, generation, base_url) VALUES('c1', 1, 'http://kavita.test');
         INSERT INTO library_active_source VALUES(1, 'c1');
         INSERT INTO library_reader(id, connection_id, upstream_id, name, key_ciphertext, active) VALUES('ann','c1',1,'Ann',x'01',1);
         INSERT INTO library_series(id) VALUES('book'), ('twin');",
    )
    .unwrap();
    drop(db);
    let fixture = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures/reading.json");
    let fixture: Value = serde_json::from_str(&std::fs::read_to_string(fixture).unwrap()).unwrap();
    let editions = fixture.get("editions").unwrap();
    Shelf {
        _dir: dir,
        store: Store::open(&path).unwrap(),
        old: sections(editions, "old"),
        new: sections(editions, "new"),
    }
}

fn stored(db: &Connection, id: &str, book: &str, texts: &[(String, String)]) -> String {
    use sha2::Digest as _;
    let hash = |text: &str| wordperch_content::blocks::hex(&sha2::Sha256::digest(text.as_bytes()));
    let sections: Vec<Section> = texts
        .iter()
        .map(|(href, text)| Section {
            href: href.clone(),
            text: text.clone(),
            sha256: hash(text),
        })
        .collect();
    let blocks = reading_blocks(texts.iter().map(|(h, t)| (h.as_str(), t.as_str())));
    let contents = Contents {
        sections: &sections,
        blocks: &blocks,
        metadata: r#"{"title":"The Harbor"}"#,
    };
    prepared::store(db, id, book, &hash(id), "wp-epub-text-1", &contents).unwrap()
}

fn kept(db: &Connection) -> Vec<String> {
    [
        "SELECT json_group_array(json_array(id,book_id,edition_id,href,start_offset,end_offset,quote,placement,updated_at)) FROM reader_note",
        "SELECT json_group_array(json_array(id,book_id,edition_id,href,utf16_offset)) FROM reader_bookmark",
        "SELECT json_group_array(json_array(edition_id,href,utf16_offset,revision,saved_at,section_only)) FROM reading_checkpoint",
        "SELECT json_group_array(json_array(edition_id,href,start_utf16,end_utf16)) FROM confirmed_reading_range",
        "SELECT json_group_array(json_array(book_id,edition_id)) FROM reader_open_edition",
    ]
    .iter()
    .map(|all| db.query_row(all, [], |row| row.get(0)).unwrap())
    .collect()
}

fn open(db: &Connection, book: &str, edition: &str, at: i64) -> Carried {
    let settled = prepared::settled(db, "ann", book, edition).unwrap();
    let before = kept(db);
    prepared::carry_over::<Library>(db, "ann", book, edition, at, true).unwrap();
    let carried = prepared::carry_places::<Library>(db, "ann", book, edition).unwrap();
    if settled {
        assert_eq!((&carried, kept(db)), (&Carried::default(), before));
    }
    carried
}

#[test]
fn only_a_book_opened_as_it_was_left_has_nothing_to_save() {
    check(|db, old, new| {
        let settled = |edition| prepared::settled(db, "ann", "book", edition).unwrap();
        assert!(!settled(old), "never opened");
        open(db, "book", old, NOW);
        assert!(settled(old));
        read_to(db, old, "old-2.xhtml", 12);
        open(db, "book", old, NOW + 1);
        assert!(settled(old));
        note(db, "book", old, "old-2.xhtml", 0, "A");
        assert!(settled(old), "its own note stays where it is");

        assert!(!settled(new), "another edition was open");
        open(db, "book", new, NOW + 2);
        assert!(!settled(old), "going back to the first edition");
    });
}

#[test]
fn the_time_a_book_was_opened_only_moves_forward_and_only_for_the_open_edition() {
    check(|db, old, new| {
        open(db, "book", old, NOW);
        for (edition, at, expected) in [(old, NOW + 5, NOW + 5), (old, NOW, NOW + 5), (new, NOW + 9, NOW + 5)] {
            prepared::opened_again(db, "ann", "book", edition, at).unwrap();
            let opened: i64 = db
                .query_row("SELECT opened_at FROM reader_open_edition", [], |row| row.get(0))
                .unwrap();
            assert_eq!(opened, expected);
        }
    });
}

fn read_to(db: &Connection, edition: &str, href: &str, offset: i32) {
    let known = position::checkpoint(db, "ann", edition)
        .unwrap()
        .map_or(0, |c| c.revision);
    let request = CheckpointRequest {
        href: href.into(),
        offset,
        device: None,
        reading: Reading::default(),
    };
    let operation = format!("operation-{edition}-{href}-{offset}-{known}");
    let saved = position::save(db, "ann", edition, &operation, known, &request).unwrap();
    assert!(matches!(saved, Saved::Saved(_)), "{saved:?}");
}

fn place(db: &Connection, edition: &str) -> Option<(String, i32)> {
    position::checkpoint(db, "ann", edition)
        .unwrap()
        .map(|c| (c.href, c.offset))
}

fn at(href: &str, offset: i32) -> (String, i32) {
    (href.to_owned(), offset)
}

fn note(db: &Connection, book: &str, edition: &str, href: &str, start: i32, quote: &str) -> String {
    let input = Input {
        id: None,
        href: href.into(),
        start,
        end: start + i32::try_from(quote.encode_utf16().count()).unwrap(),
        quote: quote.into(),
        body: "Kept".into(),
        chapter: None,
        author: None,
    };
    notes::insert(db, "ann", book, edition, &input, NOW).unwrap().id
}

fn found(db: &Connection, id: &str) -> Note {
    notes::for_book(db, "ann", "book")
        .unwrap()
        .into_iter()
        .find(|n| n.id == id)
        .unwrap()
}

fn spot(note: &Note) -> (&str, i32, &str, Option<&str>) {
    (&note.href, note.start, &note.quote, note.placement.as_deref())
}

fn check(test: impl FnOnce(&Connection, &str, &str)) {
    let shelf = shelf();
    shelf
        .store
        .write(|db| {
            let old = stored(db, "old", "book", &shelf.old);
            let new = stored(db, "new", "book", &shelf.new);
            test(db, &old, &new);
            Ok::<_, Error>(())
        })
        .unwrap();
}

#[test]
fn a_place_found_word_for_word_opens_there_without_a_message() {
    check(|db, old, new| {
        open(db, "book", old, NOW);
        read_to(db, old, "old-2.xhtml", 12);
        let carried = open(db, "book", new, NOW + 1);
        assert!(!carried.lost_place);
        assert_eq!(place(db, new), Some(at("chapter-2.xhtml", 12)));
    });
}

fn long_ago(db: &Connection, edition: &str) {
    db.execute(
        "UPDATE reading_checkpoint SET saved_at=saved_at-600 WHERE edition_id=?",
        [edition],
    )
    .unwrap();
}

#[test]
fn going_back_to_a_copy_follows_the_newest_place_by_its_passage() {
    check(|db, old, new| {
        open(db, "book", old, NOW);
        read_to(db, old, "old-2.xhtml", 12);
        long_ago(db, old);
        read_to(db, new, "watch.xhtml", 11);
        let carried = open(db, "book", old, NOW + 1);
        assert_eq!((carried.lost_place, carried.elsewhere), (false, None));
        assert_eq!(place(db, old), Some(at("old-4.xhtml", 11)));
        let revision = position::checkpoint(db, "ann", old).unwrap().unwrap().revision;
        open(db, "book", old, NOW + 2);
        assert_eq!(
            position::checkpoint(db, "ann", old).unwrap().unwrap().revision,
            revision,
            "opening it again moves nothing"
        );
    });
}

#[test]
fn an_older_place_in_another_copy_never_moves_the_newest_one() {
    check(|db, old, new| {
        read_to(db, new, "watch.xhtml", 11);
        long_ago(db, new);
        read_to(db, old, "old-2.xhtml", 12);
        let carried = open(db, "book", old, NOW);
        assert_eq!((carried.lost_place, carried.elsewhere), (false, None));
        assert_eq!(place(db, old), Some(at("old-2.xhtml", 12)));
    });
}

#[test]
fn a_newer_place_not_found_is_told_and_moves_nothing_until_the_reader_chooses() {
    check(|db, old, new| {
        read_to(db, new, "watch.xhtml", 11);
        long_ago(db, new);
        read_to(db, old, "old-2.xhtml", 65);
        for again in 0..2 {
            let carried = open(db, "book", new, NOW + again);
            assert!(carried.lost_place);
            let there = carried.elsewhere.unwrap();
            assert_eq!((there.href.as_str(), there.offset), ("chapter-2.xhtml", 0));
            assert_eq!(place(db, new), Some(at("watch.xhtml", 11)));
        }
        read_to(db, new, "watch.xhtml", 12);
        long_ago(db, old);
        let carried = open(db, "book", new, NOW + 9);
        assert_eq!((carried.lost_place, carried.elsewhere), (false, None));
    });
}

#[test]
fn a_changed_passage_opens_its_section_and_says_so_until_the_reader_reads_on() {
    check(|db, old, new| {
        read_to(db, old, "old-2.xhtml", 65);
        for again in 0..3 {
            assert!(open(db, "book", new, NOW + again).lost_place);
            assert_eq!(place(db, new), Some(at("chapter-2.xhtml", 0)));
        }
        read_to(db, new, "chapter-2.xhtml", 12);
        assert!(!open(db, "book", new, NOW + 9).lost_place);
    });
}

#[test]
fn a_place_whose_section_is_gone_opens_at_the_start_and_says_so() {
    check(|db, old, new| {
        read_to(db, old, "old-3.xhtml", 10);
        for again in 0..2 {
            assert!(open(db, "book", new, NOW + again).lost_place);
            assert_eq!(place(db, new), None);
        }
        read_to(db, new, "front.xhtml", 0);
        assert!(!open(db, "book", new, NOW + 9).lost_place);
    });
}

#[test]
fn a_finished_chapter_is_not_taken_for_another_with_the_same_file_name() {
    check(|db, old, new| {
        let end = 80;
        read_to(db, old, "old-4.xhtml", end);
        assert!(!open(db, "book", new, NOW).lost_place);
        assert_eq!(place(db, new), Some(at("watch.xhtml", end)));
    });
}

#[test]
fn starting_over_carries_nothing_and_says_nothing() {
    check(|db, old, new| {
        read_to(db, old, "old-2.xhtml", 65);
        assert!(open(db, "book", new, NOW).lost_place);
        marks::start_over(db, "ann", "book").unwrap();
        assert!(!open(db, "book", new, NOW + 1).lost_place);
        assert_eq!(place(db, new), None);
    });
}

#[test]
fn only_reading_found_at_both_ends_counts_in_the_new_edition() {
    check(|db, old, new| {
        let text = |href: &str| position::section_text(db, old, href).unwrap().unwrap();
        for (href, start, end) in [
            ("old-2.xhtml", 12, 42),
            ("old-2.xhtml", 64, 88),
            ("old-6.xhtml", 12, 89),
        ] {
            let range = wordperch_core::reading::coverage::ReadRange { start, end };
            evidence::save_range(db, "ann", old, href, &text(href), range).unwrap();
        }
        open(db, "book", new, NOW);
        let ranges: Vec<(String, i32, i32)> = db
            .prepare("SELECT href, start_utf16, end_utf16 FROM confirmed_reading_range WHERE edition_id=?")
            .unwrap()
            .query_map([new], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        assert_eq!(ranges, [("chapter-2.xhtml".to_owned(), 12, 42)]);
    });
}

#[test]
fn a_note_not_found_waits_for_a_place_and_the_original_edition_still_shows_it() {
    check(|db, old, new| {
        open(db, "book", old, NOW);
        let kept = note(db, "book", old, "old-2.xhtml", 12, "A ledger lay open on the desk.");
        let lost = note(db, "book", old, "old-2.xhtml", 65, "Its last page was torn.");
        open(db, "book", new, NOW + 1);
        assert_eq!(
            spot(&found(db, &kept)),
            ("chapter-2.xhtml", 12, "A ledger lay open on the desk.", None)
        );
        assert_eq!(
            spot(&found(db, &lost)),
            ("old-2.xhtml", 65, "Its last page was torn.", Some("review"))
        );
        assert_eq!(notes::edition_for(db, "ann", "book").unwrap().as_deref(), Some(new));
        let waiting = notes::reviews(db, "ann", "book", new).unwrap();
        assert_eq!(waiting.iter().map(|r| r.note.id.as_str()).collect::<Vec<_>>(), [&lost]);

        open(db, "book", old, NOW + 2);
        assert_eq!(
            spot(&found(db, &lost)),
            ("old-2.xhtml", 65, "Its last page was torn.", None)
        );

        open(db, "book", new, NOW + 3);
        let chosen = Place {
            href: "chapter-2.xhtml".into(),
            start: 65,
            end: 89,
        };
        let placed = notes::place(db, "ann", &lost, new, &chosen, NOW + 4).unwrap();
        assert_eq!(spot(&placed), ("chapter-2.xhtml", 65, "Its final page was torn.", None));
        open(db, "book", old, NOW + 5);
        assert_eq!(
            spot(&found(db, &lost)),
            ("old-2.xhtml", 65, "Its last page was torn.", None),
            "the original edition shows it where it was"
        );
        open(db, "book", new, NOW + 6);
        assert_eq!(
            spot(&found(db, &lost)),
            ("chapter-2.xhtml", 65, "Its final page was torn.", None),
            "and the new one where the reader put it"
        );
    });
}

#[test]
fn a_note_left_without_a_place_is_left_only_in_that_edition() {
    check(|db, old, new| {
        open(db, "book", old, NOW);
        let lost = note(db, "book", old, "old-2.xhtml", 65, "Its last page was torn.");
        open(db, "book", new, NOW + 1);
        notes::leave(db, "ann", &lost).unwrap();
        open(db, "book", new, NOW + 2);
        assert_eq!(found(db, &lost).placement.as_deref(), Some("left"));
        assert!(notes::reviews(db, "ann", "book", new).unwrap().is_empty());
        open(db, "book", old, NOW + 3);
        assert_eq!(found(db, &lost).placement, None);
        open(db, "book", new, NOW + 4);
        assert_eq!(
            found(db, &lost).placement.as_deref(),
            Some("left"),
            "the reader is not asked again"
        );
    });
}

#[test]
fn a_repeated_passage_returns_to_the_one_the_reader_marked() {
    check(|db, old, new| {
        let shorter: Vec<(String, String)> = vec![(
            "only.xhtml".into(),
            "One chapter\n\nThe bell rang twice. The rest was cut.".into(),
        )];
        let abridged = stored(db, "abridged", "book", &shorter);
        open(db, "book", old, NOW);
        let bell = note(db, "book", old, "old-2.xhtml", 43, "The bell rang twice.");
        open(db, "book", &abridged, NOW + 1);
        assert_eq!(found(db, &bell).href, "only.xhtml");
        open(db, "book", old, NOW + 2);
        assert_eq!(
            spot(&found(db, &bell)),
            ("old-2.xhtml", 43, "The bell rang twice.", None)
        );
        open(db, "book", new, NOW + 3);
        assert_eq!(found(db, &bell).placement.as_deref(), Some("review"));
    });
}

#[test]
fn books_the_owner_grouped_share_places_and_notes() {
    let shelf = shelf();
    shelf
        .store
        .write(|db| {
            let twin = stored(db, "twin-edition", "twin", &shelf.old);
            let new = stored(db, "new", "book", &shelf.new);
            open(db, "twin", &twin, NOW);
            read_to(db, &twin, "old-2.xhtml", 12);
            let kept = note(db, "twin", &twin, "old-2.xhtml", 12, "A ledger lay open on the desk.");
            db.execute("INSERT INTO work_alias(alias, work_id) VALUES('twin', 'book')", [])?;
            assert_eq!(
                notes::edition_for(db, "ann", "book")?.as_deref(),
                Some(twin.as_str()),
                "the edition read under the other book"
            );
            open(db, "book", &new, NOW + 1);
            assert_eq!(place(db, &new), Some(at("chapter-2.xhtml", 12)));
            assert_eq!(found(db, &kept).href, "chapter-2.xhtml");
            marks::start_over(db, "ann", "book")?;
            assert_eq!((place(db, &twin), place(db, &new)), (None, None));
            Ok::<_, Error>(())
        })
        .unwrap();
}

#[test]
fn bookmarks_of_grouped_books_move_to_the_text_they_are_found_in() {
    let shelf = shelf();
    shelf
        .store
        .write(|db| {
            let twin = stored(db, "twin-edition", "twin", &shelf.old);
            let new = stored(db, "new", "book", &shelf.new);
            open(db, "twin", &twin, NOW);
            db.execute(
                "INSERT INTO reader_bookmark VALUES('found','ann','twin',?1,'old-2.xhtml',12,'A ledger',2,1),
                                                   ('gone','ann','twin',?1,'old-3.xhtml',10,'gone',3,1)",
                [&twin],
            )?;
            db.execute("INSERT INTO work_alias(alias, work_id) VALUES('twin', 'book')", [])?;
            open(db, "book", &new, NOW + 1);
            let kept: Vec<(String, String, String, i32)> = db
                .prepare("SELECT id, edition_id, href, utf16_offset FROM reader_bookmark ORDER BY id")?
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
                .collect::<rusqlite::Result<_>>()?;
            let mark =
                |id: &str, edition: &str, href: &str, at| (id.to_owned(), edition.to_owned(), href.to_owned(), at);
            assert_eq!(
                kept,
                [
                    mark("found", &new, "chapter-2.xhtml", 12),
                    mark("gone", &twin, "old-3.xhtml", 10)
                ]
            );
            Ok::<_, Error>(())
        })
        .unwrap();
}

#[test]
fn notes_left_before_editions_were_remembered_stay_left() {
    let dir = tempfile::tempdir().unwrap();
    let db = Connection::open(dir.path().join(DATABASE_FILE)).unwrap();
    for migration in migrations() {
        if migration.version.to_string() == "100" {
            db.execute_batch(
                "INSERT INTO library_connection(id, generation, base_url) VALUES('c1', 1, 'http://kavita.test');
                 INSERT INTO library_series(id) VALUES('book');
                 INSERT INTO reading_edition VALUES('old','book','a','wp-epub-text-1'), ('new','book','b','wp-epub-text-1');",
            )
            .unwrap();
            db.execute(
                "INSERT INTO reader_note(id, principal_id, book_id, edition_id, href, start_offset, end_offset, quote, created_at, updated_at, placement)
                 VALUES('n','ann','book','old','a.xhtml',0,4,'Gone',?1,?1,'left')",
                params![NOW],
            )
            .unwrap();
        }
        db.execute_batch(migration.sql).unwrap();
    }
    let left: Vec<(String, Option<String>)> = db
        .prepare("SELECT edition_id, href FROM reader_note_place WHERE note_id='n'")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    assert_eq!(left, [("new".to_owned(), None)]);
}

fn long_chapter(words: &str) -> Vec<(String, String)> {
    let told: Vec<String> = (0..400).map(|n| format!("{words} number {n}.")).collect();
    vec![("one.xhtml".to_owned(), format!("The Harbor\n{}", told.join("\n")))]
}

#[test]
fn two_places_in_one_chapter_are_asked_about_only_when_a_page_apart() {
    let shelf = shelf();
    shelf
        .store
        .write(|db| {
            let here = stored(db, "here", "book", &long_chapter("The tide came in, count"));
            let there = stored(db, "there", "book", &long_chapter("La marea subio otra vez, cuenta"));
            read_to(db, &here, "one.xhtml", 1000);
            long_ago(db, &here);
            read_to(db, &there, "one.xhtml", 9000);
            let carried = open(db, "book", &here, NOW);
            let asked = carried.elsewhere.unwrap();
            assert_eq!(asked.href, "one.xhtml");
            assert!((6000..9000).contains(&asked.offset), "{}", asked.offset);
            assert_eq!(place(db, &here), Some(at("one.xhtml", 1000)));

            read_to(db, &here, "one.xhtml", asked.offset + 1700);
            long_ago(db, &here);
            let near = open(db, "book", &here, NOW + 1);
            assert_eq!((near.lost_place, near.elsewhere), (true, None));
            assert_eq!(place(db, &here), Some(at("one.xhtml", asked.offset + 1700)));
            Ok::<_, Error>(())
        })
        .unwrap();
}
