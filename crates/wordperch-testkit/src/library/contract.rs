//! What every library provider must do (Kotlin `LibraryProviderContract`, 19 checks), against the contract's library.
//! A provider's test runs them all with [`crate::library_contract!`], given a [`Subject`] serving that library directly
//! or through a stand-in of its upstream. Optional operations are checked when the provider declares their capability,
//! and must fail with `upstream_unsupported` when it doesn't.

#![allow(clippy::expect_used, reason = "the checks fail a test by panicking")]

use std::any::Any;
use std::collections::BTreeSet;
use std::future::Future;

use sha2::{Digest, Sha256};
use wordperch_library_protocol::{
    Capability, CatalogChange, ContentSink, LibraryFailure, LibraryProvider, PageRequest, ProgressLocator, SeriesFilter,
};

use super::data::{self, ContractIds, OWNER, READER, RESTRICTED, UNKNOWN_SECRET};

/// One provider under test, with whatever it needs kept alive (a stand-in server, a temporary folder).
pub struct Subject {
    provider: Box<dyn LibraryProvider>,
    kept: Vec<Box<dyn Any + Send>>,
}

impl std::fmt::Debug for Subject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Subject")
            .field("provider", &self.provider.kind())
            .finish_non_exhaustive()
    }
}

impl Subject {
    pub fn new(provider: impl LibraryProvider + 'static) -> Self {
        Self {
            provider: Box::new(provider),
            kept: Vec::new(),
        }
    }

    /// Keeps `value` alive as long as the provider.
    #[must_use]
    pub fn keeping(mut self, value: impl Any + Send) -> Self {
        self.kept.push(Box::new(value));
        self
    }

    #[must_use]
    pub fn provider(&self) -> &dyn LibraryProvider {
        &*self.provider
    }
}

fn page(page: u32, size: u32) -> PageRequest {
    PageRequest::new(page, size).expect("a valid page")
}

async fn failure<T: std::fmt::Debug>(code: LibraryFailure, call: impl Future<Output = Result<T, LibraryFailure>>) {
    match call.await {
        Err(failure) => assert_eq!(failure, code),
        Ok(value) => panic!("expected {code}, got {value:?}"),
    }
}

/// A sink that keeps what it is given and counts the writes.
#[derive(Default)]
struct Received {
    bytes: Vec<u8>,
    writes: usize,
}

impl ContentSink for Received {
    fn write<'a>(&'a mut self, bytes: &'a [u8]) -> wordperch_library_protocol::Call<'a, ()> {
        self.writes += 1;
        self.bytes.extend_from_slice(bytes);
        Box::pin(async { Ok(()) })
    }
}

/// An ISO 8601 instant as (seconds part, fraction in nanoseconds), so `…05Z` and `…05.000Z` compare equal, as
/// `Instant.parse` makes them.
fn instant(text: &str) -> (String, u32) {
    let text = text
        .strip_suffix('Z')
        .or_else(|| text.strip_suffix("+00:00"))
        .unwrap_or(text);
    let (seconds, fraction) = text.split_once('.').unwrap_or((text, ""));
    let nanos = format!("{fraction:0<9}")
        .get(..9)
        .and_then(|n| n.parse().ok())
        .unwrap_or(0);
    (seconds.to_owned(), nanos)
}

pub async fn the_owners_credential_names_the_installation(p: &dyn LibraryProvider, _ids: ContractIds) {
    let installation = p.installation(OWNER.secret).await.expect("the owner's installation");
    assert_eq!(installation.install_id.as_deref(), Some(data::INSTALL_ID));
    assert!(installation.administrator);
    assert_eq!(
        installation.version.strip_prefix('v').unwrap_or(&installation.version),
        data::VERSION
    );
    let readers = p.installation(READER.secret).await.expect("the reader's installation");
    assert!(!readers.administrator);
    assert_eq!(
        readers.install_id, None,
        "an account that may not see the installation gets no ID"
    );
}

pub async fn an_account_is_identified_by_its_credential(p: &dyn LibraryProvider, ids: ContractIds) {
    for expected in data::ACCOUNTS {
        let account = p.account(expected.secret).await.expect("the account");
        assert_eq!(account.id, ids.of(expected.id));
        assert_eq!(account.name, expected.name);
        assert_eq!(instant(&account.created_at), instant(expected.created));
        assert_eq!(account.can_download, expected.can_download);
        assert_eq!(account.age_limit.map(|a| a.rating), expected.age_limit);
    }
    failure(LibraryFailure::KEY_REJECTED, p.account(UNKNOWN_SECRET)).await;
}

pub async fn passwords_are_exchanged_only_when_declared(p: &dyn LibraryProvider, _ids: ContractIds) {
    let (username, password) = OWNER.password.expect("the owner has a password");
    if p.capabilities().contains(&Capability::PasswordExchange) {
        assert_eq!(p.exchange(username, password).await.as_deref(), Ok(OWNER.secret));
        failure(
            LibraryFailure::CREDENTIALS_REJECTED,
            p.exchange(username, "not-the-password"),
        )
        .await;
    } else {
        failure(LibraryFailure::UNSUPPORTED, p.exchange(username, password)).await;
    }
}

pub async fn each_account_sees_only_its_own_sections(p: &dyn LibraryProvider, ids: ContractIds) {
    for account in data::ACCOUNTS {
        let sections: BTreeSet<String> = p
            .libraries(account.secret)
            .await
            .expect("sections")
            .into_iter()
            .map(|s| s.id)
            .collect();
        let expected: BTreeSet<String> = account.sections.iter().map(|s| ids.of(*s)).collect();
        assert_eq!(sections, expected, "{}", account.name);
    }
}

pub async fn the_catalog_pages_through_every_series_once_in_a_stable_order(p: &dyn LibraryProvider, ids: ContractIds) {
    for account in data::ACCOUNTS {
        let mut seen = Vec::new();
        let mut number = 1;
        loop {
            let answer = p.catalog(account.secret, page(number, 2)).await.expect("a page");
            assert!(answer.rows.len() <= 2);
            seen.extend(answer.rows.into_iter().map(|r| r.id));
            if !answer.has_more {
                break;
            }
            number += 1;
            assert!(number < 10, "the catalog never ended");
        }
        let mut expected: Vec<String> = data::visible(&account).iter().map(|s| ids.of(s.id)).collect();
        let mut sorted = seen.clone();
        expected.sort();
        sorted.sort();
        assert_eq!(sorted, expected, "{}", account.name);
        let mut distinct = sorted.clone();
        distinct.dedup();
        assert_eq!(distinct, sorted, "a series appeared on two pages");
        let mut again = Vec::new();
        for n in 1..=number {
            again.extend(
                p.catalog(account.secret, page(n, 2))
                    .await
                    .expect("a page")
                    .rows
                    .into_iter()
                    .map(|r| r.id),
            );
        }
        assert_eq!(again, seen, "the order changed");
    }
}

pub async fn catalog_rows_carry_their_section_name_and_a_revision(p: &dyn LibraryProvider, ids: ContractIds) {
    let rows = p.catalog(OWNER.secret, page(1, 50)).await.expect("the catalog").rows;
    for series in data::series() {
        let row = rows.iter().find(|r| r.id == ids.of(series.id)).expect("every series");
        assert_eq!(row.section, ids.of(series.section));
        assert_eq!(row.name, series.name);
        assert_ne!(row.revision, "");
    }
    // The same series answers with the same revision until it changes.
    let again = p.catalog(OWNER.secret, page(1, 50)).await.expect("the catalog").rows;
    let revisions = |rows: &[wordperch_library_protocol::SeriesListing]| -> Vec<(String, String)> {
        let mut r: Vec<_> = rows.iter().map(|r| (r.id.clone(), r.revision.clone())).collect();
        r.sort();
        r
    };
    assert_eq!(revisions(&rows), revisions(&again));
}

pub async fn books_come_in_reading_order_with_their_metadata(p: &dyn LibraryProvider, ids: ContractIds) {
    let lantern = data::series().into_iter().find(|s| s.id == 10).expect("The Lantern");
    let books = p.books(READER.secret, &ids.of(10)).await.expect("its books");
    let listed: Vec<String> = books.iter().map(|b| b.id.clone()).collect();
    assert_eq!(listed, lantern.books.iter().map(|b| ids.of(b.id)).collect::<Vec<_>>());
    assert_eq!(
        books.iter().map(|b| b.number).collect::<Vec<_>>(),
        [Some(1.0), Some(2.0)]
    );
    assert_eq!(
        books.iter().map(|b| b.isbn.clone()).collect::<Vec<_>>(),
        lantern.books.iter().map(|b| b.isbn.clone()).collect::<Vec<_>>()
    );
    assert!(books.iter().all(|b| {
        b.formats.iter().any(|f| f == ".epub") && b.writers.iter().any(|w| w.name.as_deref() == Some("Mara Quill"))
    }));
    let order: Vec<String> = p
        .reading_order(READER.secret, &ids.of(10))
        .await
        .expect("its order")
        .into_iter()
        .map(|b| b.id)
        .collect();
    assert_eq!(order, listed);
}

pub async fn nothing_outside_the_accounts_view_is_reachable(p: &dyn LibraryProvider, ids: ContractIds) {
    // Old Ledger is in a section the reader can't see; Riverside Tales is above the restricted account's age limit.
    failure(LibraryFailure::NOT_FOUND, p.series_detail(READER.secret, &ids.of(12))).await;
    failure(LibraryFailure::NOT_FOUND, p.books(READER.secret, &ids.of(12))).await;
    failure(
        LibraryFailure::NOT_FOUND,
        p.series_detail(RESTRICTED.secret, &ids.of(11)),
    )
    .await;
    assert_eq!(p.search(READER.secret, "Ledger").await.expect("a search"), []);
    let mut sink = Received::default();
    failure(
        LibraryFailure::BOOK_NOT_FOUND,
        p.content(READER.secret, &ids.of(121), u64::MAX, &mut sink),
    )
    .await;
    failure(LibraryFailure::NOT_FOUND, p.series_detail(OWNER.secret, &ids.of(999))).await;
}

pub async fn series_list_newest_first_and_narrow_to_an_author_or_a_collection(
    p: &dyn LibraryProvider,
    ids: ContractIds,
) {
    let all = p.series(OWNER.secret, page(1, 10), None).await.expect("every series");
    assert_eq!(
        all.rows.iter().map(|r| r.id.clone()).collect::<Vec<_>>(),
        [ids.of(12), ids.of(11), ids.of(10)]
    );
    assert!(!all.has_more);
    let first = p.series(OWNER.secret, page(1, 2), None).await.expect("the first page");
    assert_eq!(
        first.rows.iter().map(|r| r.id.clone()).collect::<Vec<_>>(),
        [ids.of(12), ids.of(11)]
    );
    assert!(first.has_more);
    let authors = p.authors(OWNER.secret).await.expect("the authors");
    let mara = authors
        .iter()
        .find(|a| a.name.as_deref() == Some("Mara Quill"))
        .expect("Mara Quill");
    let by_mara = SeriesFilter::Author(mara.id.clone());
    let hers: BTreeSet<String> = p
        .series(OWNER.secret, page(1, 10), Some(&by_mara))
        .await
        .expect("her series")
        .rows
        .into_iter()
        .map(|r| r.id)
        .collect();
    assert_eq!(hers, BTreeSet::from([ids.of(10), ids.of(12)]));
    let collections = p.collections(OWNER.secret).await.expect("the collections");
    let favourites = collections
        .iter()
        .find(|c| c.title.as_deref() == Some("Favourites"))
        .expect("Favourites");
    let in_it = SeriesFilter::Collection(favourites.id.clone());
    let listed = p
        .series(OWNER.secret, page(1, 10), Some(&in_it))
        .await
        .expect("the collection's series");
    assert_eq!(listed.rows.into_iter().map(|r| r.id).collect::<Vec<_>>(), [ids.of(10)]);
}

pub async fn search_finds_a_series_by_title(p: &dyn LibraryProvider, ids: ContractIds) {
    let found = p.search(READER.secret, "Lantern").await.expect("a search");
    assert_eq!(found.into_iter().map(|r| r.id).collect::<Vec<_>>(), [ids.of(10)]);
    assert_eq!(
        p.series_detail(READER.secret, &ids.of(10))
            .await
            .expect("its detail")
            .name,
        "The Lantern"
    );
    let metadata = p
        .series_metadata(READER.secret, &ids.of(10))
        .await
        .expect("its metadata");
    assert_eq!(metadata.writers, ["Mara Quill"]);
    assert!(metadata.genres.iter().any(|g| g == "Fantasy"));
}

pub async fn covers_are_bounded_images(p: &dyn LibraryProvider, ids: ContractIds) {
    for series in [ids.of(10), ids.of(11)] {
        let cover = p.cover(READER.secret, &series, None).await.expect("a cover");
        assert!(["image/jpeg", "image/png", "image/webp", "image/gif"].contains(&cover.content_type.as_str()));
        assert!(!cover.bytes.is_empty() && cover.bytes.len() <= 2 * 1024 * 1024);
    }
    let book = ids.of(102);
    assert_ne!(
        p.cover(READER.secret, &ids.of(10), Some(&book))
            .await
            .expect("a book's cover")
            .bytes,
        b""
    );
}

pub async fn content_streams_the_exact_bytes_with_their_hash(p: &dyn LibraryProvider, ids: ContractIds) {
    let (_, book) = data::book_of(102).expect("book 102");
    let mut received = Received::default();
    let receipt = p
        .content(READER.secret, &ids.of(102), 32 * 1024 * 1024, &mut received)
        .await
        .expect("the book");
    assert!(received.bytes == book.content, "the bytes differ");
    assert_eq!(receipt.sha256, book.sha256());
    let hashed = data::hex(&Sha256::digest(&received.bytes));
    assert_eq!(receipt.sha256, hashed);
    assert_eq!(receipt.bytes, book.content.len() as u64);
    assert!(received.writes > 1, "a book larger than one buffer arrives in parts");
}

pub async fn content_honours_the_limit_and_the_accounts_download_right(p: &dyn LibraryProvider, ids: ContractIds) {
    let mut sink = Received::default();
    failure(
        LibraryFailure::TOO_LARGE,
        p.content(READER.secret, &ids.of(101), 1024, &mut sink),
    )
    .await;
    failure(
        LibraryFailure::DOWNLOAD_DENIED,
        p.content(RESTRICTED.secret, &ids.of(101), u64::MAX, &mut sink),
    )
    .await;
    failure(
        LibraryFailure::BOOK_NOT_FOUND,
        p.content(READER.secret, &ids.of(999), u64::MAX, &mut sink),
    )
    .await;
}

pub async fn progress_is_the_accounts_own(p: &dyn LibraryProvider, ids: ContractIds) {
    let saved = p
        .progress(READER.secret, &ids.of(101))
        .await
        .expect("a progress")
        .expect("a saved place");
    assert_eq!(saved.book, ids.of(101));
    assert_eq!(saved.section, Some(data::PROGRESS[0].section));
    assert_eq!(saved.anchor.as_deref(), data::PROGRESS[0].anchor);
    assert_eq!(p.progress(READER.secret, &ids.of(102)).await, Ok(None));
    assert_eq!(
        p.progress(OWNER.secret, &ids.of(101)).await,
        Ok(None),
        "another account's place is not this one's"
    );
}

pub async fn progress_is_written_back_only_when_declared(p: &dyn LibraryProvider, ids: ContractIds) {
    let position = ProgressLocator {
        book: ids.of(102),
        section: Some(4),
        anchor: Some("p9".into()),
        fraction: Some(0.5),
        updated_at: Some("2026-06-01T00:00:00Z".into()),
        ..ProgressLocator::default()
    };
    if p.capabilities().contains(&Capability::ProgressWrite) {
        p.write_progress(READER.secret, &ids.of(102), &position)
            .await
            .expect("written");
        let read = p
            .progress(READER.secret, &ids.of(102))
            .await
            .expect("a progress")
            .expect("the written place");
        assert_eq!(read.section, Some(4));
        assert_eq!(read.anchor.as_deref(), Some("p9"));
    } else {
        failure(
            LibraryFailure::UNSUPPORTED,
            p.write_progress(READER.secret, &ids.of(102), &position),
        )
        .await;
    }
}

pub async fn the_change_feed_starts_with_everything_visible(p: &dyn LibraryProvider, ids: ContractIds) {
    if p.capabilities().contains(&Capability::ChangeFeed) {
        let first = p.changes(READER.secret, None).await.expect("the first changes");
        assert_ne!(first.cursor, "");
        let changed: BTreeSet<String> = first
            .changes
            .into_iter()
            .filter_map(|c| match c {
                CatalogChange::Changed(series) => Some(series.id),
                CatalogChange::Removed(_) => None,
            })
            .collect();
        let expected: BTreeSet<String> = data::visible(&READER).iter().map(|s| ids.of(s.id)).collect();
        assert_eq!(changed, expected);
    } else {
        failure(LibraryFailure::UNSUPPORTED, p.changes(READER.secret, None)).await;
    }
}

pub async fn reading_lists_round_trip_when_declared(p: &dyn LibraryProvider, ids: ContractIds) {
    if !p.capabilities().contains(&Capability::ReadingLists) {
        failure(LibraryFailure::UNSUPPORTED, p.reading_lists(OWNER.secret)).await;
        failure(
            LibraryFailure::UNSUPPORTED,
            p.create_reading_list(OWNER.secret, "Winter"),
        )
        .await;
        return;
    }
    let lists = p.reading_lists(OWNER.secret).await.expect("the lists");
    let summer = lists.iter().find(|l| l.title == "Summer").expect("Summer");
    let items = p.reading_list_items(OWNER.secret, &summer.id).await.expect("its items");
    assert_eq!(items.into_iter().map(|i| i.book).collect::<Vec<_>>(), [ids.of(101)]);
    let winter = p.create_reading_list(OWNER.secret, "Winter").await.expect("a new list");
    let book = ids.of(102);
    p.add_to_reading_list(OWNER.secret, &winter.id, &ids.of(10), Some(&book))
        .await
        .expect("added");
    let items = p.reading_list_items(OWNER.secret, &winter.id).await.expect("its items");
    assert_eq!(
        items
            .iter()
            .map(|i| (i.series.clone(), i.book.clone()))
            .collect::<Vec<_>>(),
        [(ids.of(10), ids.of(102))]
    );
    p.remove_from_reading_list(OWNER.secret, &winter.id, &items[0].id)
        .await
        .expect("removed");
    assert_eq!(
        p.reading_list_items(OWNER.secret, &winter.id).await.expect("its items"),
        []
    );
}

pub async fn an_unknown_credential_is_rejected_everywhere(p: &dyn LibraryProvider, _ids: ContractIds) {
    failure(LibraryFailure::KEY_REJECTED, p.libraries(UNKNOWN_SECRET)).await;
    failure(LibraryFailure::KEY_REJECTED, p.catalog(UNKNOWN_SECRET, page(1, 10))).await;
    failure(LibraryFailure::KEY_REJECTED, p.search(UNKNOWN_SECRET, "Lantern")).await;
}

pub async fn failures_use_only_the_contracts_codes(p: &dyn LibraryProvider, ids: ContractIds) {
    let mut sink = Received::default();
    let codes = [
        p.account(UNKNOWN_SECRET).await.err(),
        p.series_detail(READER.secret, &ids.of(12)).await.err(),
        p.content(READER.secret, &ids.of(101), 10, &mut sink).await.err(),
        p.content(RESTRICTED.secret, &ids.of(101), u64::MAX, &mut sink)
            .await
            .err(),
        p.cover(READER.secret, &ids.of(12), None).await.err(),
    ];
    assert!(
        codes
            .iter()
            .all(|c| c.is_some_and(|c| LibraryFailure::CODES.contains(&c))),
        "unexpected codes {codes:?}"
    );
}

/// Runs the 19 checks, each as its own `#[tokio::test]`, against `$subject`: an expression (it may `.await`) that
/// gives a [`Subject`], made fresh for each check. `$ids` is how that provider spells the library's IDs.
///
/// ```ignore
/// wordperch_testkit::library_contract!(ContractIds::Numbers, async {
///     Subject::new(InMemoryLibraryProvider::new(&ALL, ContractIds::Numbers))
/// });
/// ```
#[macro_export]
macro_rules! library_contract {
    ($ids:expr, $subject:expr) => {
        $crate::library_contract!(@cases $ids, $subject;
            the_owners_credential_names_the_installation,
            an_account_is_identified_by_its_credential,
            passwords_are_exchanged_only_when_declared,
            each_account_sees_only_its_own_sections,
            the_catalog_pages_through_every_series_once_in_a_stable_order,
            catalog_rows_carry_their_section_name_and_a_revision,
            books_come_in_reading_order_with_their_metadata,
            nothing_outside_the_accounts_view_is_reachable,
            series_list_newest_first_and_narrow_to_an_author_or_a_collection,
            search_finds_a_series_by_title,
            covers_are_bounded_images,
            content_streams_the_exact_bytes_with_their_hash,
            content_honours_the_limit_and_the_accounts_download_right,
            progress_is_the_accounts_own,
            progress_is_written_back_only_when_declared,
            the_change_feed_starts_with_everything_visible,
            reading_lists_round_trip_when_declared,
            an_unknown_credential_is_rejected_everywhere,
            failures_use_only_the_contracts_codes,
        );
    };
    (@cases $ids:expr, $subject:expr; $($case:ident),* $(,)?) => {
        $(
            #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
            async fn $case() {
                let subject: $crate::library::Subject = $subject.await;
                $crate::library::contract::$case(subject.provider(), $ids).await;
            }
        )*
    };
}

/// The number of checks [`crate::library_contract!`] runs.
pub const CASES: usize = 19;
