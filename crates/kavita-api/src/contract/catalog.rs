use wordperch_library_provider_api::{LibraryCollection, LibrarySection, Person, ProgressLocator, SeriesRef};

use super::upstream::{Reply, Upstream};
use super::{KEY, client, failed, held, keyed};
use crate::browse::Filter;
use crate::catalog::Series;
use crate::client::Client;
use crate::setup::Found;

const ROWS: &str = r#"[
    {"id":11,"libraryId":1,"name":"(2001) The Lantern","sortName":"lantern","created":"2026-01-01T00:00:00",
     "lastChapterAdded":"2026-01-03T00:00:00","lastFolderScanned":"2026-01-02T00:00:00","wordCount":5000,"pages":20,
     "pagesRead":4},
    {"id":12,"libraryId":2,"name":"Harbour--Lights","created":"2026-01-01T00:00:00"}
]"#;
const PAGING: &str = r#"{"currentPage":1,"itemsPerPage":2,"totalItems":3,"totalPages":2}"#;

fn rows() -> Reply {
    Reply::json(ROWS).header("Pagination", PAGING)
}

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|v| (*v).to_owned()).collect()
}

fn reference(id: &str, section: &str, name: &str) -> SeriesRef {
    SeriesRef {
        id: id.to_owned(),
        section: section.to_owned(),
        name: name.to_owned(),
    }
}

pub async fn libraries_and_catalog_pages_come_with_their_paging<K: Client>() -> Result<(), String> {
    let upstream = Upstream::start(&[
        (
            "Library/libraries",
            Reply::json(r#"[{"id":1,"name":"Shelf"},{"id":2,"name":"Attic"}]"#),
        ),
        ("Series/v2", rows()),
    ])?;
    let kavita: K = client(&upstream)?;
    let sections = held("libraries", kavita.libraries(KEY).await)?;
    let shelf = LibrarySection {
        id: "1".to_owned(),
        name: "Shelf".to_owned(),
    };
    let attic = LibrarySection {
        id: "2".to_owned(),
        name: "Attic".to_owned(),
    };
    assert_eq!(sections, [shelf, attic]);
    assert_eq!(
        held("library names", kavita.library_names(KEY).await)?,
        ["Shelf", "Attic"]
    );
    let first = held("the first page", kavita.catalog_page(KEY, 1, 2).await)?;
    assert!(first.more, "a page before the last has more");
    let ids: Vec<&str> = first.rows.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(ids, ["11", "12"]);
    let row = held("the first row", first.rows.first().ok_or("no rows"))?;
    assert_eq!((row.section.as_str(), row.sort_name.as_deref()), ("1", Some("lantern")));
    assert_eq!(
        row.revision, "2026-01-03T00:00:00",
        "the newer of the chapter and the scan"
    );
    assert_eq!((row.word_count, row.pages, row.pages_read), (5000, 20, 4));
    let last = held("the last page", kavita.catalog_page(KEY, 2, 2).await)?;
    assert!(!last.more, "the last page has no more");
    let found = held("found", kavita.found(KEY).await)?;
    let expected = Found {
        libraries: strings(&["Shelf", "Attic"]),
        books: 3,
        titles: strings(&["The Lantern", "Harbour: Lights"]),
    };
    assert_eq!(found, expected);
    keyed(&upstream);
    let targets: Vec<String> = upstream
        .seen()
        .into_iter()
        .map(|r| format!("{} {}", r.method, r.target))
        .collect();
    assert!(
        targets.contains(&"POST /api/Series/v2?PageNumber=2&PageSize=2".to_owned()),
        "{targets:?}"
    );
    Ok(())
}

pub async fn browsing_finds_newest_series_writers_collections_and_searches<K: Client>() -> Result<(), String> {
    let upstream = Upstream::start(&[
        ("Series/v2", rows()),
        (
            "Metadata/people-by-role",
            Reply::json(r#"[{"id":5,"name":"Mara Quill"},{"id":6}]"#),
        ),
        (
            "Collection",
            Reply::json(r#"[{"id":3,"title":"Favourites","itemCount":2}]"#),
        ),
        (
            "Search/search",
            Reply::json(r#"{"series":[{"seriesId":11,"libraryId":1,"name":"(2001) The Lantern"}]}"#),
        ),
    ])?;
    let kavita: K = client(&upstream)?;
    let page = held("newest", kavita.newest_series(KEY, 1, 2, None).await)?;
    let rows = [
        reference("11", "1", "The Lantern"),
        reference("12", "2", "Harbour: Lights"),
    ];
    assert_eq!(page.rows, rows);
    assert_eq!((page.more, page.total), (true, Some(3)));
    held(
        "by a writer",
        kavita.newest_series(KEY, 1, 2, Some(Filter::Writer(5))).await,
    )?;
    held(
        "in a collection",
        kavita.newest_series(KEY, 1, 2, Some(Filter::Collection(3))).await,
    )?;
    let writers = held("writers", kavita.writers(KEY).await)?;
    let mara = Person {
        id: "5".to_owned(),
        name: Some("Mara Quill".to_owned()),
    };
    let unnamed = Person {
        id: "6".to_owned(),
        name: None,
    };
    assert_eq!(writers, [mara, unnamed]);
    let collections = held("collections", kavita.collections(KEY).await)?;
    let favourites = LibraryCollection {
        id: "3".to_owned(),
        title: Some("Favourites".to_owned()),
        item_count: Some(2),
    };
    assert_eq!(collections, [favourites]);
    let found = held("search", kavita.search(KEY, "lantern & co").await)?;
    assert_eq!(found, [reference("11", "1", "The Lantern")]);
    keyed(&upstream);
    let seen = upstream.seen();
    let bodies: Vec<&str> = seen.iter().map(|r| r.body.as_str()).collect();
    assert!(
        bodies.iter().any(|b| b.contains(r#""field":17,"value":"5""#)),
        "{bodies:?}"
    );
    assert!(
        bodies.iter().any(|b| b.contains(r#""field":7,"value":"3""#)),
        "{bodies:?}"
    );
    let search = seen.iter().find(|r| r.target.starts_with("/api/Search/search?"));
    let search = held("the search request", search.ok_or("no search"))?;
    assert!(search.target.contains("queryString=lantern+%26+co"), "{search:?}");
    Ok(())
}

const DETAIL: &str = r#"{"volumes":[
    {"name":"Volume 2","minNumber":2,"chapters":[{"id":102,"titleName":"Second","pages":30}]},
    {"name":"Volume 1","minNumber":1,"chapters":[{"id":101,"titleName":"First","pages":20,
        "writers":[{"id":5,"name":"Mara Quill"}],"genres":[{"title":"Fantasy"}],"files":[{"extension":".epub"}]}]}],
    "chapters":[],"specials":[{"id":103,"titleName":"Extra"}]}"#;
const VOLUMES: &str = r#"[{"name":"Volume 2","minNumber":2,"chapters":[{"id":102,"titleName":"Second"}]},
    {"name":"Volume 1","minNumber":1,"chapters":[{"id":101,"titleName":"First"}]},
    {"chapters":[{"id":103,"title":"103"}]}]"#;
const METADATA: &str = r#"{"summary":"A quiet harbour.","genres":[{"title":"Fantasy"}],"releaseYear":2001,
    "writers":[{"name":"Mara Quill"}],"totalCount":3}"#;
const PROGRESS: &str = r#"{"chapterId":101,"pageNum":4,"bookScrollId":"p-3","lastModifiedUtc":"2026-02-01T00:00:00"}"#;

async fn books_come_in_reading_order<K: Client>(kavita: &K) -> Result<(), String> {
    let series = Series {
        id: "42".to_owned(),
        library_id: "1".to_owned(),
        name: "The Lantern".to_owned(),
    };
    assert_eq!(held("series", kavita.series(KEY, "42").await)?, series);
    let books = held("books", kavita.books(KEY, "42").await)?;
    let order: Vec<(&str, Option<f64>, Option<&str>)> = books
        .iter()
        .map(|b| (b.id.as_str(), b.number, b.volume_name.as_deref()))
        .collect();
    let wanted = [
        ("101", Some(1.0), Some("Volume 1")),
        ("102", Some(2.0), Some("Volume 2")),
        ("103", None, None),
    ];
    assert_eq!(order, wanted);
    let first = held("the first book", books.first().ok_or("no books"))?;
    assert_eq!((first.title_name.as_deref(), first.pages), (Some("First"), 20));
    let mara = Person {
        id: "5".to_owned(),
        name: Some("Mara Quill".to_owned()),
    };
    assert_eq!(first.writers, [mara]);
    assert_eq!(first.genres, ["Fantasy"]);
    assert_eq!(first.formats, [".epub"]);
    let order = held("reading order", kavita.reading_order(KEY, "42").await)?;
    assert_eq!(order, ["101", "102", "103"]);
    let files = held("files", kavita.files(KEY, "42").await)?;
    let named = [
        ("101".to_owned(), Some("First".to_owned())),
        ("102".to_owned(), Some("Second".to_owned())),
        ("103".to_owned(), None),
    ];
    assert_eq!(files, named);
    Ok(())
}

async fn metadata_and_progress_are_read<K: Client>(kavita: &K) -> Result<(), String> {
    assert_eq!(held("series total", kavita.series_total(KEY, "42").await)?, Some(3));
    let metadata = held("metadata", kavita.metadata(KEY, "42").await)?;
    assert_eq!(metadata.summary.as_deref(), Some("A quiet harbour."));
    assert_eq!((metadata.release_year, metadata.total_count), (Some(2001), Some(3)));
    assert_eq!(metadata.genres, ["Fantasy"]);
    assert_eq!(metadata.writers, ["Mara Quill"]);
    let progress = held("progress", kavita.progress(KEY, "101").await)?;
    let expected = ProgressLocator {
        book: "101".to_owned(),
        section: Some(4),
        anchor: Some("p-3".to_owned()),
        updated_at: Some("2026-02-01T00:00:00".to_owned()),
        ..ProgressLocator::default()
    };
    assert_eq!(progress, Some(expected));
    let other = held("another chapter's progress", kavita.progress(KEY, "102").await)?;
    assert_eq!(other, None);
    let reader = kavita.reader_progress(KEY, "101").await;
    let reader = reader.map(|p| (p.section, p.anchor));
    assert_eq!(reader, Some((Some(4), Some("p-3".to_owned()))));
    Ok(())
}

pub async fn a_series_lists_its_books_reading_order_files_and_progress<K: Client>() -> Result<(), String> {
    let upstream = Upstream::start(&[
        (
            "Series/42",
            Reply::json(r#"{"id":42,"libraryId":1,"name":"(2001) The Lantern"}"#),
        ),
        ("Series/series-detail", Reply::json(DETAIL)),
        ("Series/volumes", Reply::json(VOLUMES)),
        ("Series/metadata", Reply::json(METADATA)),
        ("Reader/get-progress", Reply::json(PROGRESS)),
    ])?;
    let kavita: K = client(&upstream)?;
    books_come_in_reading_order(&kavita).await?;
    metadata_and_progress_are_read(&kavita).await?;
    keyed(&upstream);
    let asked = upstream.seen().len();
    let books = kavita.books(KEY, "x").await;
    failed("a series Kavita cannot have", books, "upstream_not_found")?;
    let series = kavita.series(KEY, "0").await;
    failed("a series Kavita cannot have", series, "upstream_not_found")?;
    assert_eq!(kavita.reader_progress(KEY, "-1").await, None);
    assert_eq!(upstream.seen().len(), asked, "an impossible id is never asked for");
    Ok(())
}

fn list_writes(upstream: &Upstream) {
    let sent: Vec<(String, String)> = upstream
        .seen()
        .into_iter()
        .filter(|r| r.method == "POST" && !r.target.starts_with("/api/ReadingList/lists"))
        .map(|r| (r.target, r.body))
        .collect();
    let wanted = [
        ("/api/ReadingList/create", r#"{"title":"Winter"}"#),
        (
            "/api/ReadingList/update-by-chapter",
            r#"{"readingListId":10,"seriesId":42,"chapterId":101}"#,
        ),
        (
            "/api/ReadingList/update-by-series",
            r#"{"readingListId":10,"seriesId":42}"#,
        ),
        (
            "/api/ReadingList/delete-item",
            r#"{"readingListId":10,"readingListItemId":2001}"#,
        ),
    ];
    let wanted: Vec<(String, String)> = wanted.iter().map(|(t, b)| ((*t).to_owned(), (*b).to_owned())).collect();
    assert_eq!(sent, wanted);
}

pub async fn reading_lists_are_created_filled_and_emptied<K: Client>() -> Result<(), String> {
    let updated = || Reply::bytes("text/plain", b"Updated".to_vec());
    let upstream = Upstream::start(&[
        (
            "ReadingList/lists",
            Reply::json(r#"[{"id":9,"title":"Summer","itemCount":2,"promoted":true,"ownerUserName":"Ada"}]"#),
        ),
        ("ReadingList/create", Reply::json(r#"{"id":10,"title":"Winter"}"#)),
        ("ReadingList/update-by-chapter", updated()),
        ("ReadingList/update-by-series", updated()),
        ("ReadingList/delete-item", updated()),
        (
            "ReadingList/items",
            Reply::json(r#"[{"id":2001,"order":0,"chapterId":101,"seriesId":42}]"#),
        ),
    ])?;
    let kavita: K = client(&upstream)?;
    let lists = held("reading lists", kavita.reading_lists(KEY).await)?;
    let summary: Vec<(i32, &str, i32, bool, Option<&str>)> = lists
        .iter()
        .map(|l| {
            (
                l.id,
                l.title.as_str(),
                l.item_count,
                l.promoted,
                l.owner_user_name.as_deref(),
            )
        })
        .collect();
    assert_eq!(summary, [(9, "Summer", 2, true, Some("Ada"))]);
    let created = held("create", kavita.create_reading_list(KEY, "Winter").await)?;
    assert_eq!(
        (created.id, created.title.as_str(), created.item_count),
        (10, "Winter", 0)
    );
    held(
        "add a book",
        kavita.add_to_reading_list(KEY, "10", "42", Some("101")).await,
    )?;
    held("add a series", kavita.add_to_reading_list(KEY, "10", "42", None).await)?;
    let items = held("items", kavita.reading_list_items(KEY, "10").await)?;
    let items: Vec<(i32, i32, i32, i32)> = items
        .iter()
        .map(|i| (i.id, i.order, i.chapter_id, i.series_id))
        .collect();
    assert_eq!(items, [(2001, 0, 101, 42)]);
    held("remove", kavita.remove_from_reading_list(KEY, "10", "2001").await)?;
    keyed(&upstream);
    list_writes(&upstream);
    let asked = upstream.seen().len();
    let result = kavita.add_to_reading_list(KEY, "x", "42", None).await;
    failed("a list Kavita cannot have", result, "upstream_not_found")?;
    let result = kavita.remove_from_reading_list(KEY, "10", "0").await;
    failed("an item Kavita cannot have", result, "upstream_not_found")?;
    let result = kavita.reading_list_items(KEY, "").await;
    failed("a list Kavita cannot have", result, "upstream_not_found")?;
    assert_eq!(upstream.seen().len(), asked, "an impossible id is never asked for");
    Ok(())
}
