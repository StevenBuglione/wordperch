use std::collections::BTreeSet;

use wordperch_library::Library;
use wordperch_library::catalog::sync;
use wordperch_library_api::works::Works as _;
use wordperch_store::Store;

use super::{book, series, store};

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
            let found = Library::matches(db, &[], "")?.suggestions.into_iter();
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
    assert_eq!(
        suggested(&store),
        [],
        "nobody is asked about books that are one already"
    );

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

fn joined(store: &Store, a: &str, b: &str) -> bool {
    store.write(|tx| Library::confirm(tx, a, b, 3_000)).is_ok()
}

#[test]
fn a_book_joined_with_one_copy_is_asked_about_the_next_one_once_and_can_be_joined() {
    let (_dir, store) = store();
    let (book, _) = listed_by(&store, "c1", "10", "");
    let (second, _) = listed_by(&store, "c2", "20", "");
    let (third, _) = listed_by(&store, "c3", "30", "");
    assert_eq!(suggested(&store).len(), 3);
    assert!(joined(&store, &book, &second));
    assert_eq!(
        suggested(&store),
        [([book.clone(), third.clone()].into(), "title_and_author")]
    );
    assert!(joined(&store, &book, &third));
    assert_eq!(suggested(&store), []);
}

#[test]
fn a_question_that_would_be_refused_is_not_asked() {
    let (_dir, store) = store();
    let (oldest, _) = listed_by(&store, "c1", "10", "");
    let (second, _) = listed_by(&store, "c2", "20", "");
    let (third, _) = listed_by(&store, "c3", "30", "");
    assert!(joined(&store, &second, &third));
    assert_eq!(suggested(&store), []);
    assert!(!joined(&store, &oldest, &second));
}
