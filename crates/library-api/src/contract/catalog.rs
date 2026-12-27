use std::fmt::Debug;

use wordperch_core::db::Db;
use wordperch_library_provider_api::{AgeLimit, BookListing, Person, SeriesListing};

use super::{BOOK, NOW, READER, SOURCE, TITLE, empty, held, refused, some, strings};
use crate::catalog::Catalog;
use crate::catalog::query::{Brief, Group, Grouping, Query, QueryCalls, View};
use crate::catalog::search::Search;
use crate::catalog::sync::{Finish, Sync};

const GENERATION: i64 = 1_000;

const fn finish(libraries: &[String]) -> Finish<'_> {
    Finish {
        principal: READER,
        connection: SOURCE,
        generation: GENERATION,
        restricted: false,
        libraries,
    }
}
const SEEDED: &str = "90";
const SYNCED: &str = "1";

fn view(section: &str, age: Option<AgeLimit>) -> View {
    View {
        sources: vec![crate::catalog::query::Scope {
            connection: SOURCE.to_owned(),
            sections: strings(&[section]),
            age,
            listed: None,
        }],
        by_key: false,
    }
}

fn series(id: &str, name: &str) -> SeriesListing {
    SeriesListing {
        id: id.to_owned(),
        section: SYNCED.to_owned(),
        name: name.to_owned(),
        sort_name: None,
        created_at: "2024-01-01T00:00:00".to_owned(),
        revision: "2024-03-01".to_owned(),
        word_count: 10,
        pages: 5,
        pages_read: 2,
        last_read_at: Some("2024-02-01T00:00:00".to_owned()),
    }
}

fn written(id: &str, number: Option<f64>, writers: &[(&str, &str)]) -> BookListing {
    BookListing {
        id: id.to_owned(),
        number,
        volume_name: None,
        title: None,
        title_name: None,
        range: None,
        special: false,
        pages: 5,
        pages_read: 1,
        last_read_at: None,
        summary: Some("<p>A long and winding tale by the water.</p>".to_owned()),
        writers: writers
            .iter()
            .map(|(id, name)| Person {
                id: (*id).to_owned(),
                name: Some((*name).to_owned()),
            })
            .collect(),
        genres: strings(&["fantasy"]),
        age_rating: 0,
        release_date: Some("1999-05-01".to_owned()),
        language: Some("en".to_owned()),
        isbn: None,
        word_count: 3,
        formats: strings(&[".epub"]),
        created_at: None,
        tags: Vec::new(),
    }
}

fn listed() -> [SeriesListing; 2] {
    [series("1", "Harbour Lights"), series("2", "Quiet Water")]
}

fn sync_books<D, L>(db: &D::Conn, listed: &[SeriesListing; 2], now: i64) -> Result<(), String>
where
    D: Db,
    D::Failure: Debug,
    L: Sync<D>,
{
    let [harbour, quiet] = listed;
    let harbour_books = [
        written("10", Some(1.0), &[("7", "Élodie Marchand")]),
        written("11", Some(2.0), &[("8", "Ana Ruiz"), ("7", "Élodie Marchand")]),
    ];
    held(
        "store harbour",
        <L as Sync<D>>::store_books(db, READER, SOURCE, harbour, &harbour_books, now),
    )?;
    let quiet_books = [written("20", None, &[("9", "chen wei")])];
    held(
        "store quiet",
        <L as Sync<D>>::store_books(db, READER, SOURCE, quiet, &quiet_books, now),
    )?;
    Ok(())
}

pub fn a_catalog_book_is_found_by_id_and_listed_in_its_view<D, L>(db: &D::Conn) -> Result<(), String>
where
    D: Db,
    D::Error: Debug,
    D::Failure: Debug,
    L: Catalog<D> + QueryCalls<D>,
{
    assert_eq!(held("title", <L as Catalog<D>>::title(db, BOOK))?, TITLE);
    assert_eq!(
        held("title of a missing book", <L as Catalog<D>>::title(db, "missing"))?,
        "A book no longer on the server"
    );
    assert_eq!(<L as QueryCalls<D>>::qualify("7"), "7");
    assert_eq!(<L as QueryCalls<D>>::qualify("@7"), "@/@7");
    assert_eq!(<L as QueryCalls<D>>::parse("@/7"), Some("7"));
    assert_eq!(<L as QueryCalls<D>>::parse("@/"), None);
    let book = some("book", held("book", <L as QueryCalls<D>>::book(db, SOURCE, BOOK))?)?;
    assert_eq!(
        (book.id.as_str(), book.title.as_str(), book.year),
        (BOOK, TITLE, Some(1999))
    );
    assert_eq!(book.author(), Some("Mara Quill"));
    assert_eq!(book.genres, ["Fantasy"]);
    assert_eq!(book.library_id, SEEDED);
    assert!(held("missing book", <L as QueryCalls<D>>::book(db, SOURCE, "missing"))?.is_none());
    assert!(held("book by copy", <L as QueryCalls<D>>::book_by_copy(db, BOOK, BOOK))?.is_some());
    assert!(
        held(
            "book by another copy",
            <L as QueryCalls<D>>::book_by_copy(db, BOOK, "elsewhere")
        )?
        .is_none()
    );
    assert!(<L as QueryCalls<D>>::view_permits(&view(SEEDED, None), &book));
    assert!(!<L as QueryCalls<D>>::view_permits(&view(SYNCED, None), &book));
    let rated = |include_unrated| {
        view(
            SEEDED,
            Some(AgeLimit {
                rating: 12,
                include_unrated,
            }),
        )
    };
    assert!(!<L as QueryCalls<D>>::view_permits(&rated(false), &book));
    assert!(<L as QueryCalls<D>>::view_permits(&rated(true), &book));
    the_view_lists_and_finds_the_book::<D, L>(db, &view(SEEDED, None))?;
    assert_eq!(
        held(
            "series of",
            <L as QueryCalls<D>>::series_of(&view(SEEDED, None), db, SOURCE, &strings(&[BOOK]))
        )?,
        [(BOOK.to_owned(), "900".to_owned())]
    );
    let writers = held(
        "writers of",
        <L as QueryCalls<D>>::writers_of(&view(SEEDED, None), db, &strings(&[BOOK])),
    )?;
    assert_eq!(writers.get(BOOK).map(Vec::as_slice), Some(strings(&["7"]).as_slice()));
    Ok(())
}

fn the_view_lists_and_finds_the_book<D, L>(db: &D::Conn, shelf: &View) -> Result<(), String>
where
    D: Db,
    D::Error: Debug,
    L: QueryCalls<D>,
{
    let counted = Query {
        counted: true,
        ..Query::default()
    };
    let page = held("view books", <L as QueryCalls<D>>::view_books(shelf, db, &counted))?;
    assert_eq!(page.total, Some(1));
    assert_eq!(page.rows.iter().map(|b| b.id.as_str()).collect::<Vec<_>>(), [BOOK]);
    let elsewhere = held(
        "view books elsewhere",
        <L as QueryCalls<D>>::view_books(&view(SYNCED, None), db, &counted),
    )?;
    assert_eq!((elsewhere.total, elsewhere.rows.len()), (Some(0), 0));
    let found = |text: &str| -> Result<usize, String> {
        let query = Query {
            text: Some(text.to_owned()),
            ..Query::default()
        };
        Ok(
            held("search books", <L as QueryCalls<D>>::view_books(shelf, db, &query))?
                .rows
                .len(),
        )
    };
    assert_eq!((found("lantern")?, found("quill")?, found("harbour")?), (1, 1, 0));
    let nothing = Query {
        only: Some(Vec::new()),
        ..Query::default()
    };
    empty(
        "only nothing",
        &held("only nothing", <L as QueryCalls<D>>::view_books(shelf, db, &nothing))?.rows,
    );
    assert_eq!(
        held(
            "visible books",
            <L as QueryCalls<D>>::view_visible_books(shelf, db, &strings(&[BOOK, "missing", BOOK]))
        )?,
        [BOOK]
    );
    let authors = held("authors", <L as QueryCalls<D>>::view_authors(shelf, db))?;
    assert_eq!(
        authors.iter().map(|a| (a.name.as_str(), a.books)).collect::<Vec<_>>(),
        [("Mara Quill", 1)]
    );
    Ok(())
}

pub fn a_catalog_sync_starts_stops_and_finishes<D, L>(db: &D::Conn) -> Result<(), String>
where
    D: Db,
    D::Error: Debug,
    D::Failure: Debug,
    L: Sync<D>,
{
    assert!(held("no state", <L as Sync<D>>::state(db, READER, SOURCE))?.is_none());
    assert!(!held("not ready", <L as Sync<D>>::ready(db, READER, SOURCE))?);
    held("begin", <L as Sync<D>>::begin(db, READER, SOURCE, NOW))?;
    let started = some("started", held("state", <L as Sync<D>>::state(db, READER, SOURCE))?)?;
    assert_eq!(
        (started.started_at, started.finished_at, started.failure.as_deref()),
        (NOW, None, None)
    );
    assert!(started.running());
    let unnamed = [series("", "Nameless")];
    refused(
        "a listing without an id",
        <L as Sync<D>>::store_listed(db, READER, SOURCE, &unnamed, GENERATION),
        "upstream_contract",
    )?;
    let listed = listed();
    let stale = held(
        "store listed",
        <L as Sync<D>>::store_listed(db, READER, SOURCE, &listed, GENERATION),
    )?;
    assert_eq!(stale, ["1", "2"]);
    held("totals", <L as Sync<D>>::totals(db, READER, SOURCE, 2, 0))?;
    held(
        "stopped",
        <L as Sync<D>>::stopped(db, READER, SOURCE, "upstream_unavailable"),
    )?;
    let failed = some(
        "failed",
        held("failed state", <L as Sync<D>>::state(db, READER, SOURCE))?,
    )?;
    assert_eq!(failed.failure.as_deref(), Some("upstream_unavailable"));
    assert!(!failed.running());
    assert!(!held(
        "not ready after a failure",
        <L as Sync<D>>::ready(db, READER, SOURCE)
    )?);
    held("begin again", <L as Sync<D>>::begin(db, READER, SOURCE, NOW + 10))?;
    let again = some("again", held("state again", <L as Sync<D>>::state(db, READER, SOURCE))?)?;
    assert_eq!(
        (
            again.started_at,
            again.series_total,
            again.series_done,
            again.failure.as_deref()
        ),
        (NOW + 10, 2, 0, None)
    );
    sync_books::<D, L>(db, &listed, NOW + 11)?;
    held("done", <L as Sync<D>>::done(db, READER, SOURCE, 1))?;
    assert_eq!(
        some("halfway", held("halfway", <L as Sync<D>>::state(db, READER, SOURCE))?)?.series_done,
        1
    );
    held(
        "finish",
        <L as Sync<D>>::finish(db, finish(&strings(&[SYNCED])), NOW + 20),
    )?;
    let finished = some(
        "finished",
        held("finished state", <L as Sync<D>>::state(db, READER, SOURCE))?,
    )?;
    assert_eq!((finished.finished_at, finished.series_done), (Some(NOW + 20), 2));
    assert!(!finished.running());
    assert!(held("ready", <L as Sync<D>>::ready(db, READER, SOURCE))?);
    held(
        "stopped after the end",
        <L as Sync<D>>::stopped(db, READER, SOURCE, "upstream_unavailable"),
    )?;
    assert!(
        some("kept", held("kept state", <L as Sync<D>>::state(db, READER, SOURCE))?)?
            .failure
            .is_none()
    );
    assert!(!held("outdated", <L as Sync<D>>::outdated(db, SOURCE))?);
    let unchanged = held(
        "store the same listing",
        <L as Sync<D>>::store_listed(db, READER, SOURCE, &listed, GENERATION + 1),
    )?;
    empty("store the same listing", &unchanged);
    Ok(())
}

fn the_books_of_each_group<D, L>(db: &D::Conn, synced: &View) -> Result<(), String>
where
    D: Db,
    D::Error: Debug,
    L: QueryCalls<D>,
{
    let groups = |by, only: Option<&[String]>| -> Result<Vec<(String, Vec<String>)>, String> {
        let found = held("groups", <L as QueryCalls<D>>::view_groups(synced, db, by, only))?;
        let books = |group: Group| group.books.into_iter().map(|book| book.id).collect::<Vec<_>>();
        Ok(found
            .into_iter()
            .map(|group| (group.id.clone(), books(group)))
            .collect())
    };
    let titled = |sort: &str| Query {
        sort: sort.to_owned(),
        ..Query::default()
    };
    let ids = held("ids", <L as QueryCalls<D>>::view_ids(synced, db, &titled("title")))?;
    let [first, second, quiet] = ids.as_slice() else {
        return Err(format!("three books, not {ids:?}"));
    };
    let harbour = vec![first.clone(), second.clone()];
    assert_eq!(groups(Grouping::Series, None)?, [("1".to_owned(), harbour.clone())]);
    let authors = [
        ("7".to_owned(), harbour),
        ("8".to_owned(), vec![second.clone()]),
        ("9".to_owned(), vec![quiet.clone()]),
    ];
    assert_eq!(groups(Grouping::Author, None)?, authors);
    assert_eq!(
        groups(Grouping::Author, Some(&strings(&["8", "x"])))?,
        authors.get(1..2).unwrap_or_default()
    );
    empty("no groups", &groups(Grouping::Author, Some(&[]))?);
    let of = |genres: Vec<String>, least_words, most_words| Query {
        genres: Some(genres),
        least_words,
        most_words,
        sort: "length".to_owned(),
        ..Query::default()
    };
    let spellings = held("spellings", <L as QueryCalls<D>>::genre_spellings(db, "no such genre"))?;
    empty("an unknown genre", &spellings);
    empty(
        "books of an unknown genre",
        &held(
            "ids",
            <L as QueryCalls<D>>::view_ids(synced, db, &of(spellings.clone(), None, None)),
        )?,
    );
    for genre in held("genres", <L as QueryCalls<D>>::view_genres(synced, db))? {
        let spellings = held(
            "spellings",
            <L as QueryCalls<D>>::genre_spellings(db, &genre.name.to_uppercase()),
        )?;
        let mut books = held(
            "ids",
            <L as QueryCalls<D>>::view_ids(synced, db, &of(spellings, None, None)),
        )?;
        let mut counted = genre.books.clone();
        books.sort();
        counted.sort();
        assert_eq!(books, counted, "{}", genre.name);
    }
    let briefs = held("briefs", <L as QueryCalls<D>>::view_briefs(synced, db, &[second, BOOK]))?;
    let brief = Brief {
        series: "1".to_owned(),
        title: "Harbour Lights 2".to_owned(),
        author: Some("Ana Ruiz".to_owned()),
        words: 3,
    };
    assert_eq!(briefs.into_iter().collect::<Vec<_>>(), [(second.clone(), brief)]);
    Ok(())
}

pub fn a_synced_catalog_is_searched_by_writer_and_spelling<D, L>(db: &D::Conn) -> Result<(), String>
where
    D: Db,
    D::Error: Debug,
    D::Failure: Debug,
    L: Sync<D> + Search<D> + QueryCalls<D>,
{
    let listed = listed();
    held("begin", <L as Sync<D>>::begin(db, READER, SOURCE, NOW))?;
    held(
        "store listed",
        <L as Sync<D>>::store_listed(db, READER, SOURCE, &listed, GENERATION),
    )?;
    sync_books::<D, L>(db, &listed, NOW + 1)?;
    held("finish", <L as Sync<D>>::finish(db, finish(&[]), NOW + 2))?;
    let synced = view(SYNCED, None);
    let names = |text: &str| -> Result<Vec<_>, String> {
        Ok(held(
            "authors matching",
            <L as Search<D>>::view_authors_matching(&synced, db, text),
        )?
        .into_iter()
        .map(|a| (a.name, a.books))
        .collect())
    };
    let elodie = [("Élodie Marchand".to_owned(), 2)];
    assert_eq!(names("elodie")?, elodie);
    assert_eq!(names("march ÉLO")?, elodie);
    assert_eq!(names("wei chen")?, [("chen wei".to_owned(), 1)]);
    empty("ana marchand", &names("ana marchand")?);
    empty("&&", &names("&&")?);
    let all = held("names", <L as Search<D>>::view_names(&synced, db))?;
    assert_eq!(
        all,
        [
            "Ana Ruiz",
            "Harbour Lights",
            "Harbour Lights 1",
            "Harbour Lights 2",
            "Quiet Water",
            "chen wei",
            "Élodie Marchand",
        ]
    );
    assert!(!all.iter().any(|name| name == TITLE));
    the_books_of_each_group::<D, L>(db, &synced)?;
    assert_eq!(
        <L as Search<D>>::nearest_spelling("harbor", &all).as_deref(),
        Some("Harbour")
    );
    assert_eq!(
        <L as Search<D>>::nearest_spelling("Harbur Lights 2", &all).as_deref(),
        Some("Harbour Lights 2")
    );
    assert_eq!(<L as Search<D>>::nearest_spelling("zz", &all), None);
    let harbour = Query {
        text: Some("harbour".to_owned()),
        sort: "title".to_owned(),
        ..Query::default()
    };
    let page = held("search books", <L as QueryCalls<D>>::view_books(&synced, db, &harbour))?;
    assert_eq!(
        page.rows.iter().map(|b| b.title.as_str()).collect::<Vec<_>>(),
        ["Harbour Lights 1", "Harbour Lights 2"]
    );
    let series = held("series", <L as QueryCalls<D>>::view_series(&synced, db, None))?;
    assert_eq!(
        series.iter().map(|s| (s.name.as_str(), s.books)).collect::<Vec<_>>(),
        [("Harbour Lights", 2)]
    );
    Ok(())
}
