#![expect(
    clippy::unwrap_used,
    reason = "the shared helpers fail the test the way a test would"
)]

use std::collections::BTreeSet;

use rusqlite::Connection;
use wordperch_library::Library;
use wordperch_library::catalog::sync;
use wordperch_library::members;
use wordperch_library_api::works::Works as _;
use wordperch_library_provider_api::{BookListing, Person, SeriesListing};
use wordperch_store::{DATABASE_FILE, Store, migrations};

const fn finished(libraries: &[String]) -> sync::Finish<'_> {
    sync::Finish {
        principal: "ann",
        connection: "c1",
        generation: 1_000,
        restricted: false,
        libraries,
    }
}

fn store() -> (tempfile::TempDir, Store) {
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
         INSERT INTO library_reader(id, connection_id, upstream_id, name, key_ciphertext, active) VALUES('ann','c1',1,'Ann',x'01',1);",
    )
    .unwrap();
    drop(db);
    (dir, Store::open(&path).unwrap())
}

fn series(id: &str, name: &str, revision: &str) -> SeriesListing {
    SeriesListing {
        id: id.into(),
        section: "1".into(),
        name: name.into(),
        sort_name: None,
        created_at: "2024-01-01T00:00:00".into(),
        revision: revision.into(),
        word_count: 10,
        pages: 5,
        pages_read: 2,
        last_read_at: Some("2024-02-01T00:00:00".into()),
    }
}

fn book(id: &str, number: Option<f64>, writer: &str) -> BookListing {
    BookListing {
        id: id.into(),
        number,
        volume_name: None,
        title: None,
        title_name: None,
        range: None,
        special: false,
        pages: 5,
        pages_read: 1,
        last_read_at: None,
        summary: Some("<p>Summary: ".to_owned() + &"A long and winding tale. ".repeat(4) + "</p>"),
        writers: vec![Person {
            id: "7".into(),
            name: Some(writer.into()),
        }],
        genres: vec!["fantasy".into(), "Fantasy".into(), "#tag".into()],
        age_rating: 0,
        release_date: Some("1999-05-01".into()),
        language: Some(" en ".into()),
        isbn: Some("9780306406157".into()),
        word_count: 3,
        formats: vec![".epub".into()],
        created_at: None,
        tags: vec![],
    }
}

fn rows(db: &Connection, sql: &str) -> Vec<String> {
    db.prepare(sql)
        .unwrap()
        .query_map([], |r| r.get::<_, String>(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

fn counted(store: &Store) -> Option<i64> {
    store
        .read(|db| -> wordperch_store::Result<_> { Ok(members::libraries(db, true)?.books()) })
        .unwrap()
}

fn synced(store: &Store, listed: &[SeriesListing], at: i64) {
    store
        .write(|tx| -> wordperch_store::Result<()> {
            sync::begin(tx, "ann", "c1", at)?;
            for listing in sync::store_listed(tx, "ann", "c1", listed, at)? {
                let changed = listed.iter().find(|one| one.id == listing).unwrap();
                sync::store_books(
                    tx,
                    "ann",
                    "c1",
                    changed,
                    &[book(&format!("{listing}0"), None, "Frank")],
                    at,
                )?;
            }
            Ok(())
        })
        .unwrap();
}

fn ended(store: &Store, at: i64) {
    store
        .write(|tx| -> wordperch_store::Result<()> {
            let libraries = ["1".to_owned()];
            sync::finish(
                tx,
                sync::Finish {
                    generation: at,
                    ..finished(&libraries)
                },
                at + 1,
            )?;
            Ok(())
        })
        .unwrap();
}

#[test]
fn the_books_are_counted_once_the_first_sync_ends_though_nobody_opened_the_library() {
    let (_dir, store) = store();
    synced(
        &store,
        &[
            series("1", "Dune", "2024-03-01"),
            series("2", "The Hobbit", "2024-03-02"),
        ],
        1_000,
    );
    assert_eq!(counted(&store), None);
    ended(&store, 1_000);
    assert_eq!(counted(&store), Some(2));
}

#[test]
fn the_first_books_of_an_empty_library_are_ready_only_when_all_of_them_are_stored() {
    let (_dir, store) = store();
    let ready = || {
        store
            .read(|db| -> wordperch_store::Result<_> { Ok(sync::ready(db, "ann", "c1")?) })
            .unwrap()
    };
    let begins = |at: i64, total: usize| {
        store
            .write(|tx| -> wordperch_store::Result<()> {
                sync::begin(tx, "ann", "c1", at)?;
                Ok(sync::totals(tx, "ann", "c1", total, 0)?)
            })
            .unwrap();
    };
    let ends = |at: i64| {
        store
            .write(|tx| -> wordperch_store::Result<()> { Ok(sync::finish(tx, finished(&["1".to_owned()]), at)?) })
            .unwrap();
    };
    begins(100, 0);
    ends(101);
    assert!(!ready(), "there is nothing to show");
    begins(200, 2);
    assert!(!ready(), "the books are not stored yet");
    let state = store
        .read(|db| -> wordperch_store::Result<_> { Ok(sync::state(db, "ann", "c1")?) })
        .unwrap()
        .unwrap();
    assert_eq!((state.finished_at, state.series_total), (None, 2));
    ends(201);
    assert!(ready());
    begins(300, 3);
    assert!(ready(), "the books of before are still there to show");
}

#[test]
fn books_added_or_taken_away_later_change_the_count() {
    let (_dir, store) = store();
    let mut listed = vec![
        series("1", "Dune", "2024-03-01"),
        series("2", "The Hobbit", "2024-03-02"),
    ];
    synced(&store, &listed, 1_000);
    ended(&store, 1_000);
    listed.push(series("3", "Emma", "2024-04-01"));
    synced(&store, &listed, 2_000);
    ended(&store, 2_000);
    assert_eq!(counted(&store), Some(3));
    listed.truncate(1);
    synced(&store, &listed, 3_000);
    ended(&store, 3_000);
    assert_eq!(counted(&store), Some(1));
}

#[test]
fn a_sync_stores_series_books_and_its_end() {
    let (_dir, store) = store();
    let listed = vec![
        series("1", "(1999) Dune--The Heir", "2024-03-01"),
        series("2", "The Hobbit", "2024-03-02"),
    ];
    store
        .write(|tx| -> wordperch_store::Result<()> {
            sync::begin(tx, "ann", "c1", 100)?;
            let stale = sync::store_listed(tx, "ann", "c1", &listed, 1_000)?;
            assert_eq!(stale, vec!["1".to_owned(), "2".to_owned()]);
            sync::totals(tx, "ann", "c1", 2, 0)?;
            sync::store_books(
                tx,
                "ann",
                "c1",
                &listed[0],
                &[book("10", Some(1.0), "Frank"), book("11", None, "Frank")],
                101,
            )?;
            sync::store_books(tx, "ann", "c1", &listed[1], &[book("20", Some(1.0), "Tolkien")], 101)?;
            sync::done(tx, "ann", "c1", 2)?;
            sync::finish(tx, finished(&["1".to_owned()]), 102)?;
            Ok(())
        })
        .unwrap();
    store
        .read(|db| -> wordperch_store::Result<()> {
            assert_eq!(
                rows(db, "SELECT name || '|' || sort_name || '|' || detail_changed_at || '|' || author FROM catalog_series ORDER BY upstream_id"),
                ["Dune: The Heir|dune: the heir|7:2024-03-01|Frank", "The Hobbit|hobbit|7:2024-03-02|Tolkien"]
            );
            assert_eq!(
                rows(db, "SELECT upstream_chapter || '|' || title || '|' || genres || '|' || release_year || '|' || language || '|' || format || '|' || substr(summary,1,10) FROM catalog_book ORDER BY upstream_series, position"),
                [
                    "10|Dune: The Heir 1|[\"Fantasy\"]|1999|en|epub|A long and",
                    "11|Dune: The Heir 2|[\"Fantasy\"]|1999|en|epub|A long and",
                    "0|The Hobbit|[\"Fantasy\"]|1999|en|epub|A long and",
                ]
            );
            assert_eq!(
                rows(db, "SELECT upstream_series || '/' || upstream_chapter || '|' || pages_read FROM catalog_progress ORDER BY 1"),
                ["1/0|2", "1/10|1", "1/11|1", "2/0|2"]
            );
            let state = sync::state(db, "ann", "c1")?.unwrap();
            assert_eq!((state.finished_at, state.series_total, state.series_done), (Some(102), 2, 2));
            assert_eq!(rows(db, "SELECT count(DISTINCT book_id) || '' FROM catalog_book"), ["3"]);
            Ok(())
        })
        .unwrap();
    store
        .write(|tx| -> wordperch_store::Result<()> {
            sync::begin(tx, "ann", "c1", 200)?;
            let mut moved = listed.clone();
            moved[1].pages_read = 3;
            assert_eq!(
                sync::store_listed(tx, "ann", "c1", &moved, 2_000)?,
                Vec::<String>::new()
            );
            Ok(())
        })
        .unwrap();
}

fn written(id: &str, number: Option<f64>, writers: &[(&str, &str)]) -> BookListing {
    BookListing {
        writers: writers
            .iter()
            .map(|(id, name)| Person {
                id: (*id).into(),
                name: Some((*name).into()),
            })
            .collect(),
        ..book(id, number, "")
    }
}

#[test]
fn a_search_finds_writers_by_their_own_names_and_offers_a_spelling() {
    use wordperch_library::catalog::query::View;
    use wordperch_library::catalog::search::nearest_spelling;

    let (_dir, store) = store();
    let listed = vec![
        series("1", "Harbour Lights", "2024-03-01"),
        series("2", "Quiet Water", "2024-03-02"),
    ];
    store
        .write(|tx| -> wordperch_store::Result<()> {
            sync::begin(tx, "ann", "c1", 100)?;
            sync::store_listed(tx, "ann", "c1", &listed, 1_000)?;
            let harbour = [
                written("10", Some(1.0), &[("7", "Élodie Marchand")]),
                written("11", Some(2.0), &[("8", "Ana Ruiz"), ("7", "Élodie Marchand")]),
            ];
            sync::store_books(tx, "ann", "c1", &listed[0], &harbour, 101)?;
            sync::store_books(
                tx,
                "ann",
                "c1",
                &listed[1],
                &[written("20", None, &[("9", "chen wei")])],
                101,
            )?;
            sync::done(tx, "ann", "c1", 2)?;
            sync::finish(tx, finished(&[]), 102)?;
            Ok(())
        })
        .unwrap();
    let view = View {
        sources: vec![wordperch_library_api::catalog::query::Scope {
            connection: "c1".into(),
            sections: vec!["1".into()],
            age: None,
            listed: None,
        }],
        by_key: false,
    };
    store
        .read(|db| -> wordperch_store::Result<()> {
            let names = |text: &str| -> Vec<(String, i64)> {
                wordperch_library::catalog::search::view_authors_matching(&view, db, text)
                    .unwrap()
                    .into_iter()
                    .map(|a| (a.name, a.books))
                    .collect()
            };
            let elodie = vec![("Élodie Marchand".to_owned(), 2)];
            assert_eq!(names("elodie"), elodie);
            assert_eq!(names("march ÉLO"), elodie);
            assert_eq!(names("ana"), [("Ana Ruiz".to_owned(), 1)]);
            assert_eq!(names("ana marchand"), []);
            assert_eq!(names("wei chen"), [("chen wei".to_owned(), 1)]);
            assert_eq!(names("&&"), []);
            let all = wordperch_library::catalog::search::view_names(&view, db)?;
            assert_eq!(
                all,
                [
                    "Ana Ruiz",
                    "Harbour Lights",
                    "Harbour Lights 1",
                    "Harbour Lights 2",
                    "Quiet Water",
                    "chen wei",
                    "Élodie Marchand"
                ]
            );
            assert_eq!(nearest_spelling("harbor", &all).as_deref(), Some("Harbour"));
            assert_eq!(
                nearest_spelling("Harbur Lights 2", &all).as_deref(),
                Some("Harbour Lights 2")
            );
            Ok(())
        })
        .unwrap();
}

#[test]
fn entries_stored_before_isbn13_are_filled_once_for_their_library() {
    let (_dir, store) = store();
    store
        .write(|tx| {
            tx.execute_batch("INSERT INTO library_connection(id, generation, base_url) VALUES('c2', NULL, 'https://other.test');")?;
            let books = [
                ("c1", "1", Some("0-306-40615-2"), None),
                ("c1", "2", Some("978-0-306-40615-7"), None),
                ("c1", "3", Some("0-306-40615-3"), None),
                ("c1", "4", None, None),
                ("c1", "5", Some("0306406152"), Some("9781234567897")),
                ("c2", "6", Some("0306406152"), None),
            ];
            for (connection, n, isbn, isbn13) in books {
                let copy = format!("copy-{n}");
                tx.execute("INSERT INTO library_series(id) VALUES(?)", [&copy])?;
                tx.execute(
                    "INSERT INTO library_copy VALUES(?, ?, ?, ?, '1', 'origin', 0, NULL)",
                    rusqlite::params![copy, copy, connection, n],
                )?;
                tx.execute(
                    "INSERT INTO catalog_series(connection_id, upstream_id, library_id, name, sort_name, added_at, changed_at, seen)
                     VALUES(?, ?, '90', 'T', 'T', '', '', 0)",
                    rusqlite::params![connection, n],
                )?;
                tx.execute(
                    "INSERT INTO catalog_book(connection_id, upstream_series, upstream_chapter, copy_id, book_id, position, title,
                     sort_title, isbn, added_at, isbn13) VALUES(?, ?, '1', ?, ?, 0, 'T', 'T', ?, '', ?)",
                    rusqlite::params![connection, n, copy, copy, isbn, isbn13],
                )?;
            }
            Ok::<_, wordperch_store::Error>(())
        })
        .unwrap();
    let filled = store
        .write(|tx| sync::fill_isbn13(tx, "c1").map_err(wordperch_store::StoreError::from))
        .unwrap();
    assert_eq!(filled, 2);
    let isbn13 = store
        .read(|db| {
            Ok::<_, wordperch_store::StoreError>(rows(
                db,
                "SELECT upstream_series || '=' || coalesce(isbn13, '-') FROM catalog_book ORDER BY upstream_series",
            ))
        })
        .unwrap();
    assert_eq!(
        isbn13,
        [
            "1=9780306406157",
            "2=9780306406157",
            "3=-",
            "4=-",
            "5=9781234567897",
            "6=-"
        ]
    );
    let again = store
        .write(|tx| sync::fill_isbn13(tx, "c1").map_err(wordperch_store::StoreError::from))
        .unwrap();
    assert_eq!(again, 0);
}

#[test]
fn an_older_refresh_that_ends_first_takes_no_book_from_the_newer_one() {
    let (_dir, store) = store();
    let all = vec![
        series("1", "Dune", "2024-03-01"),
        series("2", "The Hobbit", "2024-03-02"),
    ];
    let shared = &all[..1];
    store
        .write(|tx| -> wordperch_store::Result<()> {
            tx.execute(
                "INSERT INTO library_reader(id, connection_id, upstream_id, name, key_ciphertext, active) VALUES('ben','c1',2,'Ben',x'01',1)",
                [],
            )?;
            sync::begin(tx, "ben", "c1", 100)?;
            sync::begin(tx, "ann", "c1", 100)?;
            sync::store_listed(tx, "ann", "c1", &all, 1_000)?;
            sync::store_listed(tx, "ben", "c1", shared, 999)?;
            for (at, listing) in all.iter().enumerate() {
                sync::store_books(tx, "ann", "c1", listing, &[book(&format!("{at}0"), None, "Frank")], 101)?;
            }
            let libraries = ["1".to_owned()];
            sync::finish(
                tx,
                sync::Finish {
                    principal: "ben",
                    generation: 999,
                    restricted: true,
                    ..finished(&libraries)
                },
                102,
            )?;
            sync::finish(tx, finished(&libraries), 103)?;
            Ok(())
        })
        .unwrap();
    store
        .read(|db| -> wordperch_store::Result<()> {
            assert_eq!(
                rows(db, "SELECT name FROM catalog_series ORDER BY upstream_id"),
                ["Dune", "The Hobbit"]
            );
            assert_eq!(
                rows(db, "SELECT title FROM catalog_book ORDER BY upstream_series"),
                ["Dune", "The Hobbit"]
            );
            Ok(())
        })
        .unwrap();
}

fn listed_by(store: &Store, connection: &str, id: &str, isbn: &str) -> (String, String) {
    store
        .write(|tx| -> wordperch_store::Result<_> {
            tx.execute(
                "INSERT OR IGNORE INTO library_connection(id, generation, base_url) VALUES(?1, NULL, 'http://'||?1||'.test')",
                [connection],
            )?;
            let one = series(id, "The Iron Gate", "r1");
            let mut only = book(&format!("{id}0"), None, "Mara Ellison");
            only.isbn = Some(isbn.to_owned());
            sync::begin(tx, "ann", connection, 1_000)?;
            sync::store_listed(tx, "ann", connection, std::slice::from_ref(&one), 1_000)?;
            sync::store_books(tx, "ann", connection, &one, &[only], 1_000)?;
            Ok(tx.query_row(
                "SELECT b.book_id, c.link FROM catalog_book b JOIN library_copy c ON c.id=b.copy_id
                 WHERE b.connection_id=? AND b.upstream_series=?",
                [connection, id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?)
        })
        .unwrap()
}

#[test]
fn a_copy_with_the_isbn_of_one_work_in_another_library_joins_it() {
    for (first, second) in [
        ("0-306-40615-2", "9780306406157"),
        ("978-0-306-40615-7", "0306406152"),
        ("9780306406157", "978-0-306-40615-7"),
    ] {
        let (_dir, store) = store();
        let (work, link) = listed_by(&store, "c1", "10", first);
        assert_eq!(link, "origin");
        assert_eq!(
            listed_by(&store, "c2", "20", second),
            (work, "identifier".to_owned()),
            "{first} and {second}"
        );
    }
}

#[test]
fn an_isbn_with_a_wrong_check_digit_or_of_two_works_links_nothing() {
    let (_dir, store) = store();
    let (one, _) = listed_by(&store, "c1", "10", "9780306406157");
    let (wrong, link) = listed_by(&store, "c2", "20", "0-306-40615-3");
    assert_ne!(wrong, one);
    assert_eq!(link, "origin");
    let (same_library, link) = listed_by(&store, "c1", "11", "9780306406157");
    assert_ne!(same_library, one);
    assert_eq!(link, "origin");
    let (third, link) = listed_by(&store, "c3", "30", "9780306406157");
    assert!(third != one && third != same_library, "two works share the number");
    assert_eq!(link, "origin");
}

fn opened(store: &Store, copy: &str, file: &str) -> (String, String) {
    store
        .write(|tx| -> wordperch_store::Result<_> {
            let work = Library::identify(tx, copy, file, 2_000).unwrap();
            tx.execute(
                "INSERT OR IGNORE INTO reading_edition(id, series_id, source_sha256, text_version) VALUES(?1||?2, ?1, ?2, 'v1')",
                [&work, file],
            )?;
            let link = tx.query_row("SELECT link FROM library_copy WHERE id=?", [copy], |r| r.get(0))?;
            Ok((work, link))
        })
        .unwrap()
}

fn suggested(store: &Store) -> Vec<(BTreeSet<String>, &'static str)> {
    store
        .read(|db| -> wordperch_store::Result<_> {
            let found = Library::matches(db, &[])?.suggestions.into_iter();
            Ok(found.map(|s| ([s.a.work, s.b.work].into(), s.reason)).collect())
        })
        .unwrap()
}

#[test]
fn a_new_copy_of_the_very_same_file_joins_its_book_until_the_owner_splits_it() {
    let (_dir, store) = store();
    let (book, _) = listed_by(&store, "c1", "10", "");
    let (copy, _) = listed_by(&store, "c2", "20", "");
    assert_ne!(copy, book, "nothing but the file says that they are one book");
    assert_eq!(opened(&store, &book, "one"), (book.clone(), "origin".to_owned()));
    assert_eq!(opened(&store, &copy, "one"), (book.clone(), "hash".to_owned()));
    let old = store
        .read(|db| -> wordperch_store::Result<_> { Ok(Library::canonical(db, &copy)?) })
        .unwrap();
    assert_eq!(old, book, "the copy's own address still leads to the book");

    let split = store
        .write(|tx| -> wordperch_store::Result<_> { Ok(Library::split(tx, &book, &copy, 3_000).unwrap()) })
        .unwrap();
    assert_eq!(split, copy);
    assert_eq!(opened(&store, &copy, "one"), (copy, "origin".to_owned()));
    assert_eq!(suggested(&store), [], "the owner has decided");
}

#[test]
fn the_same_file_is_only_suggested_for_a_used_copy_and_never_chooses_between_two_books() {
    let (_dir, store) = store();
    let (book, _) = listed_by(&store, "c1", "10", "");
    let (used, _) = listed_by(&store, "c2", "20", "");
    opened(&store, &book, "one");
    store
        .write(|tx| -> wordperch_store::Result<_> {
            tx.execute(
                "INSERT INTO reader_book_mark(principal_id, book_id, mark, at) VALUES('ann', ?, 'next', 1)",
                [&used],
            )?;
            Ok(())
        })
        .unwrap();
    assert_eq!(opened(&store, &used, "one"), (used.clone(), "origin".to_owned()));
    assert_eq!(suggested(&store), [([book, used].into(), "file")]);

    let (third, _) = listed_by(&store, "c3", "30", "");
    assert_eq!(opened(&store, &third, "one"), (third, "origin".to_owned()));
}
