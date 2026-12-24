mod catalog;
mod content;

use std::any::Any;
use std::future::Future;

use wordperch_library_provider_api::{ContentSink, LibraryFailure, LibraryProvider, PageRequest};

use crate::expected::Expected;

pub use catalog::{
    an_account_is_identified_by_its_credential, books_come_in_reading_order_with_their_metadata,
    catalog_rows_carry_their_section_name_and_a_revision, covers_are_bounded_images,
    each_account_sees_only_its_own_sections, nothing_outside_the_accounts_view_is_reachable,
    passwords_are_exchanged_only_when_declared, search_finds_a_series_by_title,
    series_list_newest_first_and_narrow_to_an_author_or_a_collection,
    the_catalog_pages_through_every_series_once_in_a_stable_order, the_owners_credential_names_the_installation,
    what_the_library_knows_about_its_writers_is_passed_on,
};
pub use content::{
    an_unknown_credential_is_rejected_everywhere, content_honours_the_limit_and_the_accounts_download_right,
    content_streams_the_exact_bytes_with_their_hash, failures_use_only_the_contracts_codes,
    progress_is_the_accounts_own, progress_is_written_back_only_when_declared, reading_lists_round_trip_when_declared,
    the_change_feed_starts_with_everything_visible,
};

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

fn page(page: u32, size: u32) -> anyhow::Result<PageRequest> {
    PageRequest::new(page, size).expected("a valid page")
}

async fn failure<T: std::fmt::Debug>(
    code: LibraryFailure,
    call: impl Future<Output = Result<T, LibraryFailure>>,
) -> anyhow::Result<()> {
    match call.await {
        Err(failure) => {
            assert_eq!(failure, code);
            Ok(())
        }
        Ok(value) => anyhow::bail!("expected {code}, got {value:?}"),
    }
}

#[derive(Default)]
struct Received {
    bytes: Vec<u8>,
    writes: usize,
}

impl ContentSink for Received {
    fn write<'a>(&'a mut self, bytes: &'a [u8]) -> wordperch_library_provider_api::Call<'a, ()> {
        self.writes += 1;
        self.bytes.extend_from_slice(bytes);
        Box::pin(async { Ok(()) })
    }
}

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
            what_the_library_knows_about_its_writers_is_passed_on,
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
                $crate::library::contract::$case(subject.provider(), $ids).await.unwrap();
            }
        )*
    };
}

pub const CASES: usize = 20;
