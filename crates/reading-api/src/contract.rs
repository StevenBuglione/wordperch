pub mod account;
pub mod archive;
pub mod evidence;
pub mod music;
pub mod position;

use std::fmt::Debug;

use wordperch_core::reading::checkpoint::{CheckpointRequest, Reading};

const READER: &str = "reader";
const OTHER: &str = "other";
const PREVIOUS: &str = "previous";
const BOOK: &str = "lantern";
const SECOND_BOOK: &str = "harbour";
const EDITION: &str = "edition";
const PRIOR_EDITION: &str = "prior";
const DIGEST: &str = "sha-lantern";
const FIRST: &str = "c1.xhtml";
const SECOND: &str = "c2.xhtml";
const MISSING: &str = "missing.xhtml";
const FIRST_LENGTH: i32 = 31;
const SECOND_LENGTH: i32 = 40;
const SESSION: &[u8] = &[0xaa];
const NOW: i64 = 1_772_625_600;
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

fn place(href: &str, offset: i32, device: Option<&str>) -> CheckpointRequest {
    CheckpointRequest {
        href: href.to_owned(),
        offset,
        device: device.map(str::to_owned),
        reading: Reading::default(),
    }
}

#[macro_export]
macro_rules! reading_contract {
    (@check $db:ty, $reading:ty, $fresh:expr, $module:ident :: $name:ident) => {
        #[test]
        fn $name() {
            let db = $fresh;
            $crate::contract::$module::$name::<$db, $reading>(&db).unwrap();
        }
    };
    ($db:ty, $reading:ty, $fresh:expr) => {
        $crate::reading_contract!(@check $db, $reading, $fresh,
            position::a_saved_place_reads_back_and_replays_for_its_operation);
        $crate::reading_contract!(@check $db, $reading, $fresh,
            position::a_tv_place_yields_to_a_newer_save_and_clamps_its_own);
        $crate::reading_contract!(@check $db, $reading, $fresh,
            position::a_recovery_code_carries_a_place_to_a_new_server);
        $crate::reading_contract!(@check $db, $reading, $fresh,
            evidence::counting_to_the_place_confirms_the_reach);
        $crate::reading_contract!(@check $db, $reading, $fresh,
            evidence::a_writer_acknowledges_its_batches_in_order);
        $crate::reading_contract!(@check $db, $reading, $fresh,
            evidence::a_chapter_completes_only_once_it_is_read);
        $crate::reading_contract!(@check $db, $reading, $fresh,
            account::preferences_change_only_to_allowed_values);
        $crate::reading_contract!(@check $db, $reading, $fresh,
            account::marks_queue_rate_and_finish_a_book);
        $crate::reading_contract!(@check $db, $reading, $fresh,
            account::verdicts_are_the_readers_own_and_carry_the_last_finish);
        $crate::reading_contract!(@check $db, $reading, $fresh,
            account::goals_change_only_from_the_revision_seen);
        $crate::reading_contract!(@check $db, $reading, $fresh,
            account::the_inbox_shows_only_what_the_reader_may_see);
        $crate::reading_contract!(@check $db, $reading, $fresh,
            archive::an_export_restores_into_another_reader_once);
        $crate::reading_contract!(@check $db, $reading, $fresh,
            archive::forgetting_a_book_keeps_the_rest_of_the_account);
        $crate::reading_contract!(@check $db, $reading, $fresh,
            music::silence_is_a_choice_and_nothing_chosen_is_not);
        $crate::reading_contract!(@check $db, $reading, $fresh,
            music::chapter_music_follows_a_changed_edition);
        $crate::reading_contract!(@check $db, $reading, $fresh,
            music::chosen_music_is_exported_restored_and_forgotten);
    };
}
