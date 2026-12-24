pub mod catalog;
pub mod covers;
pub mod household;
pub mod reading;
pub mod shelves;

use std::fmt::Debug;

const SOURCE: &str = "source";
const READER: &str = "reader";
const OTHER: &str = "other";
const INACTIVE: &str = "inactive";
const BOOK: &str = "book-lantern";
const TITLE: &str = "The Lantern";
const EDITION: &str = "edition";
const HREF: &str = "c1.xhtml";
const SHELF_LIBRARY: &str = "member-shelf";
const ATTIC_LIBRARY: &str = "member-attic";
const NOW: i64 = 1_772_366_400;
const DAY: i64 = 86_400;

fn held<T, E: Debug>(step: &str, result: Result<T, E>) -> Result<T, String> {
    result.map_err(|error| format!("{step}: {error:?}"))
}

fn refused<T: Debug, E: Debug>(step: &str, result: Result<T, E>, code: &str) -> Result<(), String> {
    match result {
        Ok(value) => Err(format!("{step} was accepted: {value:?}")),
        Err(error) => {
            assert!(format!("{error:?}").contains(code), "{step}: {error:?}");
            Ok(())
        }
    }
}

fn some<T>(step: &str, value: Option<T>) -> Result<T, String> {
    value.ok_or_else(|| format!("{step}: nothing came back"))
}

fn empty<T: Debug>(step: &str, items: &[T]) {
    assert!(items.is_empty(), "{step}: {items:?}");
}

fn nothing<T: Debug, E: Debug>(step: &str, result: Result<Vec<T>, E>) -> Result<(), String> {
    empty(step, &held(step, result)?);
    Ok(())
}

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|v| (*v).to_owned()).collect()
}

#[macro_export]
macro_rules! library_contract {
    (@check $db:ty, $library:ty, $fresh:expr, $module:ident :: $name:ident) => {
        #[test]
        fn $name() {
            let db = $fresh;
            $crate::contract::$module::$name::<$db, $library>(&db).unwrap();
        }
    };
    ($db:ty, $library:ty, $covers:ty, $fresh:expr, $folder:expr) => {
        $crate::library_contract!(@check $db, $library, $fresh,
            reading::a_bookmark_is_kept_once_per_spot_until_its_reader_deletes_it);
        $crate::library_contract!(@check $db, $library, $fresh,
            reading::a_note_is_saved_from_its_draft_and_listed_for_its_reader);
        $crate::library_contract!(@check $db, $library, $fresh,
            reading::a_note_edit_keeps_its_history_and_refuses_a_stale_revision);
        $crate::library_contract!(@check $db, $library, $fresh,
            reading::highlights_are_filtered_by_tag_and_exported);
        $crate::library_contract!(@check $db, $library, $fresh,
            reading::an_older_highlight_comes_back_once);
        $crate::library_contract!(@check $db, $library, $fresh,
            shelves::a_collection_keeps_its_books_in_order_and_is_shared);
        $crate::library_contract!(@check $db, $library, $fresh,
            shelves::a_smart_shelf_keeps_its_rules_and_refuses_books);
        $crate::library_contract!(@check $db, $library, $fresh,
            shelves::an_offline_grant_lasts_until_revoked_or_stale);
        $crate::library_contract!(@check $db, $library, $fresh,
            catalog::a_catalog_book_is_found_by_id_and_listed_in_its_view);
        $crate::library_contract!(@check $db, $library, $fresh,
            catalog::a_catalog_sync_starts_stops_and_finishes);
        $crate::library_contract!(@check $db, $library, $fresh,
            catalog::a_synced_catalog_is_searched_by_writer_and_spelling);
        $crate::library_contract!(@check $db, $library, $fresh,
            covers::a_cover_is_checked_once_until_its_file_changes);
        $crate::library_contract!(@check $db, $library, $fresh,
            covers::a_replaced_cover_is_brought_back_for_one_reader);
        $crate::library_contract!(@check $db, $library, $fresh,
            covers::a_work_keeps_the_year_the_best_place_gives);
        $crate::library_contract!(@check $db, $library, $fresh,
            household::a_loan_is_renewed_once_and_ends_its_offline_grant);
        $crate::library_contract!(@check $db, $library, $fresh,
            household::member_libraries_are_ordered_disabled_and_removed);
        $crate::library_contract!(@check $db, $library, $fresh,
            household::an_inbox_item_is_posted_once_per_source_and_seen);

        #[test]
        fn a_cover_wall_keeps_one_slot_per_book() {
            let folder = $folder;
            $crate::contract::household::a_cover_wall_keeps_one_slot_per_book::<$covers>(folder.as_ref()).unwrap();
        }
    };
}
