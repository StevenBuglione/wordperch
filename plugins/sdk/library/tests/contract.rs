use std::collections::BTreeMap;

use serde_json::{Value, json};
use wordperch_plugin_library::contract::{self, Checked, Finding, Scenario};
use wordperch_plugin_library::service::{at, encode};
use wordperch_plugin_library::test_host::{Asked, LibraryHost, Reply};
use wordperch_plugin_library::{
    BookListing, Capability, CatalogPage, ContentReceipt, CoverImage, Failure, Library, LibraryCollection,
    LibraryInstallation, LibrarySection, LinkedAccount, Page, Person, ProgressLocator, SeriesDescription, SeriesFilter,
    SeriesListing, SeriesPage, SeriesRef,
};

const MANIFEST: &str = r#"{"id":"small","name":"Small","version":"1.0.0","api":2,"apiMinor":1,
    "permissions":["library:provide"],"provides":[{"contract":"library","version":1}],"reads":["find"]}"#;

const SAME_ACCOUNT: u8 = 1;
const SWALLOWS_REFUSALS: u8 = 2;
const EVERYONE_RUNS_IT: u8 = 3;
const NEVER_ENDS: u8 = 4;
const NO_REVISION: u8 = 5;
const NOT_EPUB: u8 = 6;
const SHOWS_HIDDEN: u8 = 7;
const FINDS_NOTHING: u8 = 8;
const TEXT_COVER: u8 = 9;
const WRONG_RECEIPT: u8 = 10;
const OTHER_BOOK: u8 = 11;
const GUESSES: u8 = 12;
const OFFERS_TOO_MUCH: u8 = 13;
const UNLISTED_QUERY: u8 = 14;
const NO_LIMIT: u8 = 15;

fn seen(key: &str) -> Option<&'static [&'static str]> {
    BTreeMap::from([("owner", &["tides", "vault"][..]), ("reader", &["tides"][..])])
        .get(key)
        .copied()
}

fn service(asked: &Asked) -> Reply {
    let Some(seen) = seen(&asked.key) else {
        return Reply::status(401);
    };
    let parts = asked.parts();
    let parts: Vec<&str> = parts.iter().map(String::as_str).collect();
    let visible = |id: &str| seen.contains(&id);
    match parts.as_slice() {
        ["me"] => Reply::json(&json!({ "id": asked.key, "admin": asked.key == "owner" })),
        ["list"] => Reply::json(&json!({ "series": seen })),
        ["find"] => {
            let words = asked
                .body
                .as_ref()
                .and_then(|body| body.get("words"))
                .and_then(Value::as_str);
            let found: Vec<_> = seen
                .iter()
                .filter(|id| words.is_some_and(|words| id.contains(words)))
                .collect();
            Reply::json(&json!({ "series": found }))
        }
        ["series", id] if visible(id) => Reply::json(&json!({ "id": id })),
        ["cover", id] if visible(id) => Reply::file("image/png", b"png"),
        ["file", id] if visible(id) => Reply::file("application/epub+zip", b"an epub"),
        ["place", _] => Reply::json(&Value::Null),
        _ => Reply::status(404),
    }
}

#[derive(Default)]
struct Small<const FAULT: u8>;

fn ids(answer: &Value) -> Result<Vec<String>, Failure> {
    let rows = answer
        .get("series")
        .and_then(Value::as_array)
        .ok_or(Failure::Contract)?;
    Ok(rows.iter().filter_map(Value::as_str).map(str::to_owned).collect())
}

fn series(id: String) -> SeriesRef {
    SeriesRef {
        section: "books".into(),
        name: id.clone(),
        id,
    }
}

impl<const FAULT: u8> Small<FAULT> {
    fn listed() -> Result<Vec<String>, Failure> {
        let answer = at("list").get::<Value>();
        if FAULT == GUESSES {
            return Ok(ids(&answer?).unwrap_or_default());
        }
        let mut listed = ids(&answer?)?;
        if FAULT == SHOWS_HIDDEN && !listed.iter().any(|id| id == "vault") {
            listed.push("vault".into());
        }
        Ok(listed)
    }

    fn row(id: String) -> SeriesListing {
        SeriesListing {
            section: "books".into(),
            name: id.clone(),
            id,
            sort_name: None,
            created_at: "2026-01-01T00:00:00Z".into(),
            revision: if FAULT == NO_REVISION {
                String::new()
            } else {
                "1".into()
            },
            word_count: 0,
            pages: 0,
            pages_read: 0,
            last_read_at: None,
        }
    }
}

impl<const FAULT: u8> Library for Small<FAULT> {
    fn capabilities(&self) -> Vec<Capability> {
        if FAULT == OFFERS_TOO_MUCH {
            vec![Capability::Changes]
        } else {
            Vec::new()
        }
    }

    fn installation(&self) -> Result<LibraryInstallation, Failure> {
        let me: Value = at("me").get()?;
        let runs_it = me.get("admin") == Some(&Value::Bool(true)) || FAULT == EVERYONE_RUNS_IT;
        Ok(LibraryInstallation {
            install_id: runs_it.then(|| "home".into()),
            version: "1".into(),
            administrator: runs_it,
        })
    }

    fn account(&self) -> Result<LinkedAccount, Failure> {
        let me: Value = at("me").get()?;
        let id = me.get("id").and_then(Value::as_str).ok_or(Failure::Contract)?;
        Ok(LinkedAccount {
            id: if FAULT == SAME_ACCOUNT { "someone" } else { id }.into(),
            name: id.into(),
            created_at: "2026-01-01T00:00:00Z".into(),
            can_download: true,
            age_limit: None,
        })
    }

    fn libraries(&self) -> Result<Vec<LibrarySection>, Failure> {
        let listed = Self::listed().map(|_| ());
        if FAULT != SWALLOWS_REFUSALS {
            listed?;
        }
        Ok(vec![LibrarySection {
            id: "books".into(),
            name: "Books".into(),
        }])
    }

    fn catalog(&self, page: Page) -> Result<CatalogPage, Failure> {
        let size = usize::try_from(page.size).unwrap_or_default();
        let before = usize::try_from(page.number - 1).unwrap_or_default() * size;
        let listed = Self::listed()?;
        Ok(CatalogPage {
            has_more: listed.len() > before + size || FAULT == NEVER_ENDS,
            rows: listed.into_iter().skip(before).take(size).map(Self::row).collect(),
        })
    }

    fn books(&self, id: &str) -> Result<Vec<BookListing>, Failure> {
        let found = self.series_detail(id)?;
        Ok(vec![BookListing {
            id: found.id,
            number: Some(1.0),
            volume_name: None,
            title: Some(found.name),
            title_name: None,
            range: None,
            special: false,
            pages: 0,
            pages_read: 0,
            last_read_at: None,
            summary: None,
            writers: Vec::new(),
            genres: Vec::new(),
            age_rating: 0,
            release_date: None,
            language: None,
            isbn: None,
            word_count: 0,
            formats: vec![if FAULT == NOT_EPUB { "epub" } else { ".epub" }.into()],
            created_at: None,
            tags: Vec::new(),
        }])
    }

    fn series(&self, _page: Page, _filter: Option<&SeriesFilter>) -> Result<SeriesPage, Failure> {
        Ok(SeriesPage {
            rows: Self::listed()?.into_iter().map(series).collect(),
            has_more: false,
            total: None,
        })
    }

    fn series_detail(&self, id: &str) -> Result<SeriesRef, Failure> {
        at(format!("series/{}", encode(id))).get::<Value>()?;
        Ok(series(id.into()))
    }

    fn series_metadata(&self, _id: &str) -> Result<SeriesDescription, Failure> {
        Ok(SeriesDescription {
            summary: None,
            genres: Vec::new(),
            release_year: None,
            writers: Vec::new(),
            total_count: None,
        })
    }

    fn search(&self, query: &str) -> Result<Vec<SeriesRef>, Failure> {
        let path = if FAULT == UNLISTED_QUERY { "seek" } else { "find" };
        let found = ids(&at(path).query(&json!({ "words": query }))?)?;
        let none = FAULT == FINDS_NOTHING;
        Ok(found.into_iter().filter(|_| !none).map(series).collect())
    }

    fn authors(&self) -> Result<Vec<Person>, Failure> {
        Ok(Vec::new())
    }

    fn collections(&self) -> Result<Vec<LibraryCollection>, Failure> {
        Ok(Vec::new())
    }

    fn cover(&self, id: &str, _book: Option<&str>) -> Result<CoverImage, Failure> {
        let mut image = at(format!("cover/{}", encode(id))).image()?;
        if FAULT == TEXT_COVER {
            image.type_ = "text/html".into();
        }
        Ok(image)
    }

    fn content(&self, book: &str, limit: i64) -> Result<ContentReceipt, Failure> {
        let limit = if FAULT == NO_LIMIT { i64::MAX } else { limit };
        let mut receipt = at(format!("file/{}", encode(book))).download(book, limit)?;
        if FAULT == WRONG_RECEIPT {
            receipt.sha256.clear();
        }
        Ok(receipt)
    }

    fn progress(&self, book: &str) -> Result<Option<ProgressLocator>, Failure> {
        at(format!("place/{}", encode(book))).get::<Option<Value>>()?;
        Ok((FAULT == OTHER_BOOK).then(|| ProgressLocator {
            book: "another".into(),
            section: None,
            anchor: None,
            fraction: None,
            locator: None,
            updated_at: None,
        }))
    }
}

fn small<const FAULT: u8>() -> Scenario<Small<FAULT>> {
    Scenario {
        host: LibraryHost::new(MANIFEST, service),
        owner: "owner",
        reader: "reader",
        series: "tides",
        book: "tides",
        search: "tid",
        hidden_series: "vault",
        hidden_book: "vault",
    }
}

fn sound() -> Scenario<Small<0>> {
    small()
}

wordperch_plugin_library::library_contract!(sound);

type Check<const FAULT: u8> = fn(&Scenario<Small<FAULT>>) -> Checked;

fn first<const FAULT: u8>() -> Option<Finding> {
    let checks: [Check<FAULT>; 15] = [
        contract::the_manifest_declares_it,
        contract::each_key_is_its_own_account,
        contract::an_unknown_key_is_rejected,
        contract::only_an_administrator_learns_which_library_this_is,
        contract::the_catalog_lists_every_series_once,
        contract::books_are_listed_in_reading_order,
        contract::what_a_reader_cannot_see_is_not_found,
        contract::series_can_be_searched_and_narrowed,
        contract::covers_are_images,
        contract::a_book_arrives_whole,
        contract::a_book_that_cannot_be_sent_says_why,
        contract::a_saved_place_names_its_book,
        contract::a_library_that_is_down_is_unavailable,
        contract::an_answer_it_cannot_read_is_a_failure,
        contract::optional_parts_match_what_is_offered,
    ];
    checks.into_iter().find_map(|check| contract::run(small, check).err())
}

fn explained(found: Option<Finding>, problem: &str, fix: &str) {
    let Some(found) = found else {
        assert_eq!("no finding", problem);
        return;
    };
    assert!(found.problem.contains(problem), "{found}");
    assert!(found.fix.contains(fix), "{found}");
    assert_eq!(found.contract, "library");
}

#[test]
fn every_way_to_break_a_library_is_explained() {
    explained(
        first::<SAME_ACCOUNT>(),
        "two different keys are the same account",
        "on every call",
    );
    explained(
        first::<SWALLOWS_REFUSALS>(),
        "libraries() with an unknown key succeeded",
        "pass its failure on",
    );
    explained(
        first::<EVERYONE_RUNS_IT>(),
        "the administrator's view",
        "administrator: false",
    );
    explained(
        first::<NEVER_ENDS>(),
        "always says there is another page",
        "has_more to false",
    );
    explained(first::<NO_REVISION>(), "'tides' has no revision", "changes whenever");
    explained(first::<NOT_EPUB>(), "isn't offered as .epub", "with its dot");
    explained(
        first::<SHOWS_HIDDEN>(),
        "a series they can't see",
        "the reader's own key",
    );
    explained(
        first::<FINDS_NOTHING>(),
        "search() for 'tid' doesn't find",
        "service::encode",
    );
    explained(first::<TEXT_COVER>(), "'text/html'", "JPEG, PNG, WebP or GIF");
    explained(first::<WRONG_RECEIPT>(), "a receipt that doesn't match", "as it is");
    explained(first::<NO_LIMIT>(), "over the limit succeeded", "download(book, limit)");
    explained(
        first::<OTHER_BOOK>(),
        "returned a place in 'another'",
        "Set book to the id",
    );
    explained(first::<GUESSES>(), "when the service answers {}, succeeded", "required");
    explained(
        first::<OFFERS_TOO_MUCH>(),
        "offers Capability::Changes",
        "take it out of capabilities()",
    );
    explained(
        first::<UNLISTED_QUERY>(),
        "failed with upstream_access_denied",
        r#"List "seek" under "reads""#,
    );
}

#[test]
fn a_library_that_never_asks_its_service_is_told_so() {
    fn nobody() -> Scenario<Small<0>> {
        Scenario {
            host: LibraryHost::new(MANIFEST, |_| Reply::status(404)),
            ..small()
        }
    }
    let found = contract::run(nobody, contract::each_key_is_its_own_account).err();
    explained(
        found,
        "account() failed with upstream_not_found",
        "the stand-in service answers it",
    );
}
