pub mod catalog;
pub mod content;
pub mod failures;
pub mod setup;
mod upstream;

use std::fmt::Debug;

use crate::Failure;
use crate::client::Client;
use upstream::Upstream;

const KEY: &str = "synthetic-key-0001";
const CREATED: &str = "2026-01-02T03:04:05Z";

#[expect(clippy::panic, reason = "a contract check fails the test that runs it")]
fn held<T, E: Debug>(step: &str, result: Result<T, E>) -> T {
    match result {
        Ok(value) => value,
        Err(error) => panic!("{step}: {error:?}"),
    }
}

#[expect(clippy::panic, reason = "a contract check fails the test that runs it")]
fn failed<T: Debug>(step: &str, result: Result<T, Failure>, code: &str) {
    match result {
        Ok(value) => panic!("{step} was accepted: {value:?}"),
        Err(failure) => assert_eq!(failure.0, code, "{step}"),
    }
}

fn client<K: Client>(upstream: &Upstream) -> K {
    held("a client", K::new(&upstream.base(), None))
}

fn keyed(upstream: &Upstream) {
    let seen = upstream.seen();
    assert!(!seen.is_empty(), "nothing reached the stand-in");
    for request in seen {
        assert_eq!(request.key.as_deref(), Some(KEY), "{request:?}");
    }
}

#[macro_export]
macro_rules! kavita_contract {
    (@plain $client:ty, $module:ident :: $name:ident) => {
        #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
        async fn $name() {
            $crate::contract::$module::$name::<$client>().await;
        }
    };
    (@folder $client:ty, $folder:expr, $module:ident :: $name:ident) => {
        #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
        async fn $name() {
            let folder = $folder;
            $crate::contract::$module::$name::<$client>(::std::convert::AsRef::as_ref(&folder)).await;
        }
    };
    (@trust $client:ty, $folder:expr, $module:ident :: $name:ident) => {
        #[test]
        fn $name() {
            let folder = $folder;
            $crate::contract::$module::$name::<$client>(::std::convert::AsRef::as_ref(&folder));
        }
    };
    ($client:ty, $folder:expr) => {
        $crate::kavita_contract!(@trust $client, $folder,
            setup::a_client_refuses_a_certificate_bundle_it_cannot_trust);
        $crate::kavita_contract!(@plain $client,
            setup::an_account_is_read_with_its_key_and_checked_for_its_version);
        $crate::kavita_contract!(@plain $client,
            setup::a_login_trades_a_password_for_a_key);
        $crate::kavita_contract!(@plain $client,
            catalog::libraries_and_catalog_pages_come_with_their_paging);
        $crate::kavita_contract!(@plain $client,
            catalog::browsing_finds_newest_series_writers_collections_and_searches);
        $crate::kavita_contract!(@plain $client,
            catalog::a_series_lists_its_books_reading_order_files_and_progress);
        $crate::kavita_contract!(@plain $client,
            catalog::reading_lists_are_created_filled_and_emptied);
        $crate::kavita_contract!(@plain $client,
            content::a_cover_is_a_bounded_image);
        $crate::kavita_contract!(@folder $client, $folder,
            content::a_download_writes_the_exact_bytes_within_its_limit);
        $crate::kavita_contract!(@plain $client,
            failures::upstream_statuses_map_to_the_contracts_codes);
    };
}
