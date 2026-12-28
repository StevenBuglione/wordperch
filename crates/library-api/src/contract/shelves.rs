use std::collections::HashSet;
use std::fmt::Debug;
use std::path::Path;

use wordperch_core::db::Db;

use super::{BOOK, DAY, NOW, OTHER, READER, SOURCE, TITLE, empty, held, nothing, refused, some, strings};
use crate::offline::{Candidate, Offline};
use crate::shelves::{BooksChange, COLLECTION, Input, JavaDouble, Order, Rules, SMART, Shelves};

const FIRST: &str = "book-one";
const SECOND: &str = "book-two";
const THIRD: &str = "book-three";
const KEPT: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const LATER: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

fn collection(name: &str, shared: bool) -> Input {
    Input {
        kind: COLLECTION.to_owned(),
        name: name.to_owned(),
        description: None,
        rules: None,
        sort: None,
        shared,
        home: false,
    }
}

fn order(ids: &[&str]) -> Order {
    Order { ids: strings(ids) }
}

fn adding(books: &[&str]) -> BooksChange {
    BooksChange {
        add: strings(books),
        remove: Vec::new(),
    }
}

pub fn a_collection_keeps_its_books_in_order_and_is_shared<D, L>(db: &D::Conn) -> Result<(), String>
where
    D: Db,
    D::Error: Debug,
    D::Failure: Debug,
    L: Shelves<D>,
{
    refused(
        "a blank name",
        <L as Shelves<D>>::create(db, READER, &collection("   ", false), NOW),
        "invalid_shelf",
    )?;
    let later = held(
        "create",
        <L as Shelves<D>>::create(db, READER, &collection("  Later  ", false), NOW),
    )?;
    assert_eq!(
        (later.name.as_str(), later.kind.as_str(), later.sort.as_str()),
        ("Later", COLLECTION, "manual")
    );
    assert_eq!((later.books, later.mine, later.shared), (Some(0), true, false));
    let filled = held(
        "add books",
        <L as Shelves<D>>::change_books(db, READER, &later.id, &adding(&[FIRST, SECOND, THIRD, FIRST]), NOW + 1),
    )?;
    assert_eq!((filled.books, filled.updated_at), (Some(3), NOW + 1));
    assert_eq!(
        held("books", <L as Shelves<D>>::books(db, &later.id))?,
        [FIRST, SECOND, THIRD]
    );
    held(
        "order books",
        <L as Shelves<D>>::order_books(db, READER, &later.id, &order(&[THIRD, FIRST, SECOND]), NOW + 2),
    )?;
    assert_eq!(
        held("books in order", <L as Shelves<D>>::books(db, &later.id))?,
        [THIRD, FIRST, SECOND]
    );
    refused(
        "order only some books",
        <L as Shelves<D>>::order_books(db, READER, &later.id, &order(&[THIRD, FIRST]), NOW + 2),
        "invalid_shelf_order",
    )?;
    refused(
        "add books to another reader's shelf",
        <L as Shelves<D>>::change_books(db, OTHER, &later.id, &adding(&[FIRST]), NOW + 2),
        "shelf_not_found",
    )?;
    let shared = held(
        "create shared",
        <L as Shelves<D>>::create(db, READER, &collection("Household", true), NOW + 3),
    )?;
    held(
        "order shelves",
        <L as Shelves<D>>::order(db, READER, &order(&[shared.id.as_str(), later.id.as_str()])),
    )?;
    refused(
        "order only some shelves",
        <L as Shelves<D>>::order(db, READER, &order(&[later.id.as_str()])),
        "invalid_shelf_order",
    )?;
    the_shared_shelf_is_seen_by_the_household::<D, L>(db, &shared.id, &later.id)?;
    refused(
        "remove as another reader",
        <L as Shelves<D>>::remove(db, OTHER, &later.id),
        "shelf_not_found",
    )?;
    held("remove", <L as Shelves<D>>::remove(db, READER, &later.id))?;
    refused(
        "get a removed shelf",
        <L as Shelves<D>>::get(db, READER, SOURCE, &later.id),
        "shelf_not_found",
    )?;
    nothing("books of a removed shelf", <L as Shelves<D>>::books(db, &later.id))?;
    Ok(())
}

fn the_shared_shelf_is_seen_by_the_household<D, L>(db: &D::Conn, shared: &str, private: &str) -> Result<(), String>
where
    D: Db,
    D::Error: Debug,
    D::Failure: Debug,
    L: Shelves<D>,
{
    let mine = held("list", <L as Shelves<D>>::list(db, READER, SOURCE, Some(FIRST)))?;
    assert_eq!(
        mine.mine.iter().map(|s| (s.id.as_str(), s.holds)).collect::<Vec<_>>(),
        [(shared, Some(false)), (private, Some(true))]
    );
    empty("shared with oneself", &mine.shared);
    let theirs = held(
        "list as another reader",
        <L as Shelves<D>>::list(db, OTHER, SOURCE, None),
    )?;
    empty("shelves of another reader", &theirs.mine);
    assert_eq!(
        theirs
            .shared
            .iter()
            .map(|s| (s.id.as_str(), s.owner.as_deref(), s.mine))
            .collect::<Vec<_>>(),
        [(shared, Some("Ada"), false)]
    );
    let seen = held("get shared", <L as Shelves<D>>::get(db, OTHER, SOURCE, shared))?;
    assert_eq!(seen.owner.as_deref(), Some("Ada"));
    refused(
        "get a private shelf as another reader",
        <L as Shelves<D>>::get(db, OTHER, SOURCE, private),
        "shelf_not_found",
    )?;
    Ok(())
}

pub fn a_smart_shelf_keeps_its_rules_and_refuses_books<D, L>(db: &D::Conn) -> Result<(), String>
where
    D: Db,
    D::Error: Debug,
    D::Failure: Debug,
    L: Shelves<D>,
{
    let backwards = Rules {
        min_hours: Some(JavaDouble(3.0)),
        max_hours: Some(JavaDouble(2.0)),
        ..Rules::default()
    };
    assert!(!<L as Shelves<D>>::rules_valid(&backwards));
    let rules = Rules {
        genres: strings(&["Fantasy"]),
        formats: strings(&["epub"]),
        ..Rules::default()
    };
    assert!(<L as Shelves<D>>::rules_valid(&rules));
    let smart = Input {
        kind: SMART.to_owned(),
        rules: Some(rules.clone()),
        ..collection("Fantasy", false)
    };
    assert!(<L as Shelves<D>>::input_valid(&smart));
    let ruleless = Input {
        rules: None,
        ..smart.clone()
    };
    assert!(!<L as Shelves<D>>::input_valid(&ruleless));
    refused(
        "a smart shelf without rules",
        <L as Shelves<D>>::create(db, READER, &ruleless, NOW),
        "invalid_shelf",
    )?;
    refused(
        "a shared smart shelf",
        <L as Shelves<D>>::create(
            db,
            READER,
            &Input {
                shared: true,
                ..smart.clone()
            },
            NOW,
        ),
        "invalid_shelf",
    )?;
    let shelf = held("create", <L as Shelves<D>>::create(db, READER, &smart, NOW))?;
    assert!(shelf.smart());
    assert_eq!((shelf.sort.as_str(), shelf.books), ("added", None));
    assert_eq!(shelf.rules.as_ref(), Some(&rules));
    refused(
        "add books to a smart shelf",
        <L as Shelves<D>>::change_books(db, READER, &shelf.id, &adding(&[FIRST]), NOW + 1),
        "invalid_shelf",
    )?;
    refused(
        "turn a smart shelf into a collection",
        <L as Shelves<D>>::update(db, READER, &shelf.id, &collection("Fantasy", false), NOW + 1),
        "invalid_shelf",
    )?;
    let renamed = Input {
        name: "Dragons".to_owned(),
        sort: Some("title".to_owned()),
        ..smart
    };
    let updated = held(
        "update",
        <L as Shelves<D>>::update(db, READER, &shelf.id, &renamed, NOW + 2),
    )?;
    assert_eq!(
        (updated.name.as_str(), updated.sort.as_str(), updated.updated_at),
        ("Dragons", "title", NOW + 2)
    );
    let read = held("get", <L as Shelves<D>>::get(db, READER, SOURCE, &shelf.id))?;
    assert_eq!(read.rules, Some(rules));
    refused(
        "update another reader's shelf",
        <L as Shelves<D>>::update(db, OTHER, &shelf.id, &renamed, NOW + 3),
        "shelf_not_found",
    )?;
    Ok(())
}

pub fn an_offline_grant_lasts_until_revoked_or_stale<D, L>(db: &D::Conn) -> Result<(), String>
where
    D: Db,
    D::Error: Debug,
    D::Failure: Debug,
    L: Offline<D>,
{
    assert!(held("no grant", <L as Offline<D>>::title(db, READER, BOOK, NOW))?.is_none());
    held(
        "confirm",
        <L as Offline<D>>::confirm(db, READER, BOOK, "Old title", NOW),
    )?;
    held(
        "confirm again",
        <L as Offline<D>>::confirm(db, READER, BOOK, TITLE, NOW + 1),
    )?;
    assert_eq!(
        held("title", <L as Offline<D>>::title(db, READER, BOOK, NOW + 1))?.as_deref(),
        Some(TITLE)
    );
    assert!(
        held(
            "title for another reader",
            <L as Offline<D>>::title(db, OTHER, BOOK, NOW + 1)
        )?
        .is_none()
    );
    assert!(
        held(
            "title after the grace",
            <L as Offline<D>>::title(db, READER, BOOK, NOW + 31 * DAY)
        )?
        .is_none()
    );
    assert_eq!(
        held("books", <L as Offline<D>>::books(db, READER, NOW + 1))?,
        [(BOOK.to_owned(), TITLE.to_owned())]
    );
    held("revoke", <L as Offline<D>>::revoke(db, READER, BOOK))?;
    assert!(
        held(
            "title after the revoke",
            <L as Offline<D>>::title(db, READER, BOOK, NOW + 1)
        )?
        .is_none()
    );
    nothing("books after the revoke", <L as Offline<D>>::books(db, READER, NOW + 1))?;
    assert!(<L as Offline<D>>::is_digest(KEPT));
    assert!(!<L as Offline<D>>::is_digest("ABC"));
    let originals = Path::new("originals");
    assert_eq!(
        <L as Offline<D>>::original(originals, KEPT),
        originals.join(format!("{KEPT}.epub"))
    );
    held("keep", <L as Offline<D>>::kept(db, KEPT, 10, NOW))?;
    held("keep later", <L as Offline<D>>::kept(db, LATER, 5, NOW + 100))?;
    assert_eq!(held("used", <L as Offline<D>>::used(db))?, 15);
    let none = HashSet::new();
    let all = held("candidates", <L as Offline<D>>::candidates(db, &none))?;
    assert_eq!(all.iter().map(|c| c.sha256.as_str()).collect::<Vec<_>>(), [KEPT, LATER]);
    let protected: HashSet<String> = HashSet::from([KEPT.to_owned()]);
    let open = held("unprotected candidates", <L as Offline<D>>::candidates(db, &protected))?;
    assert_eq!(open.iter().map(|c| c.sha256.as_str()).collect::<Vec<_>>(), [LATER]);
    held("read", <L as Offline<D>>::read(db, KEPT, NOW + 1_000))?;
    let moved = held("candidates after a read", <L as Offline<D>>::candidates(db, &none))?;
    assert_eq!(
        moved
            .iter()
            .map(|c| (c.sha256.as_str(), c.last_read_at))
            .collect::<Vec<_>>(),
        [(LATER, NOW + 100), (KEPT, NOW + 1_000)]
    );
    let oldest = &opened_after_it_was_chosen::<D, L>(db, some("oldest", moved.first())?)?;
    assert!(held("evict", <L as Offline<D>>::evict(db, oldest, NOW + 2_000))?);
    held(
        "open again after the eviction",
        <L as Offline<D>>::opened_again(db, LATER, NOW + 3_000),
    )?;
    assert!(!held("held after the eviction", <L as Offline<D>>::held(db, LATER))?);
    assert!(!held("evict again", <L as Offline<D>>::evict(db, oldest, NOW + 2_001))?);
    assert_eq!(held("used after the eviction", <L as Offline<D>>::used(db))?, 10);
    Ok(())
}

fn opened_after_it_was_chosen<D, L>(db: &D::Conn, chosen: &Candidate) -> Result<Candidate, String>
where
    D: Db,
    D::Error: Debug,
    L: Offline<D>,
{
    assert!(held("held", L::held(db, LATER))?);
    held("open again", L::opened_again(db, LATER, NOW + 101))?;
    assert!(
        !held("evict what was opened since", L::evict(db, chosen, NOW + 2_000))?,
        "a file opened after it was chosen stays"
    );
    held("open again earlier", L::opened_again(db, LATER, NOW))?;
    let mut now = held("candidates after opening", L::candidates(db, &HashSet::new()))?.into_iter();
    let oldest = some("oldest", now.next())?;
    assert_eq!((oldest.sha256.as_str(), oldest.last_read_at), (LATER, NOW + 101));
    Ok(oldest)
}
