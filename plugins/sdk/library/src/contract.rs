mod browsing;
mod reading;

use std::fmt::Debug;

pub use wordperch_plugin::contract::{Checked, Finding};

pub use browsing::{
    an_unknown_key_is_rejected, books_are_listed_in_reading_order, each_key_is_its_own_account,
    only_an_administrator_learns_which_library_this_is, series_can_be_searched_and_narrowed,
    the_catalog_lists_every_series_once, the_manifest_declares_it, what_a_reader_cannot_see_is_not_found,
};
pub use reading::{
    a_book_arrives_whole, a_book_that_cannot_be_sent_says_why, a_library_that_is_down_is_unavailable,
    a_saved_place_names_its_book, an_answer_it_cannot_read_is_a_failure, covers_are_images,
    optional_parts_match_what_is_offered,
};

use crate::manifest::declared::LIBRARY;
use crate::test_host::LibraryHost;
use crate::{Failure, Library};

pub const UNKNOWN_KEY: &str = "a-key-nobody-has";

#[derive(Debug)]
pub struct Scenario<L> {
    pub host: LibraryHost<L>,
    pub owner: &'static str,
    pub reader: &'static str,
    pub series: &'static str,
    pub book: &'static str,
    pub search: &'static str,
    pub hidden_series: &'static str,
    pub hidden_book: &'static str,
}

fn finding(problem: &str, fix: &str) -> Finding {
    Finding::new(LIBRARY, problem, fix)
}

fn wrong<T>(problem: &str, fix: &str) -> Result<T, Finding> {
    Err(finding(problem, fix))
}

fn answered<T>(what: &str, answer: Result<T, Failure>) -> Result<T, Finding> {
    answer.map_err(|failure| {
        let fix = if failure == Failure::Contract {
            "The answer isn't the shape the plugin expects. Compare the plugin's types with what the service sends."
        } else if matches!(failure, Failure::NotFound | Failure::BookNotFound) {
            "Check the path the plugin asks for, and that the stand-in service answers it."
        } else {
            "Make the call succeed for an account that may see it."
        };
        finding(&format!("{what} failed with {failure}"), fix)
    })
}

fn fails<T: Debug>(what: &str, expected: Failure, answer: &Result<T, Failure>, fix: &str) -> Checked {
    match answer {
        Err(failure) if *failure == expected => Ok(()),
        Err(failure) => wrong(&format!("{what} failed with {failure} instead of {expected}"), fix),
        Ok(_) => wrong(&format!("{what} succeeded instead of failing with {expected}"), fix),
    }
}

pub fn run<L: Library + Default>(
    scenario: fn() -> Scenario<L>,
    check: impl FnOnce(&Scenario<L>) -> Checked,
) -> Checked {
    wordperch_plugin::contract::run(LIBRARY, || {
        let scenario = scenario();
        check(&scenario).map_err(|found| match scenario.host.refused().first() {
            Some(refused) => Finding::new(LIBRARY, &found.problem, refused),
            None => found,
        })
    })
}

#[doc(hidden)]
pub fn hold<L: Library + Default>(scenario: fn() -> Scenario<L>, check: impl FnOnce(&Scenario<L>) -> Checked) {
    if let Err(finding) = run(scenario, check) {
        crate::test_host::fail(format!("\n{finding}\n"));
    }
}

#[macro_export]
macro_rules! library_contract {
    ($scenario:ident) => {
        $crate::library_contract! { @checks $scenario;
            the_manifest_declares_it,
            each_key_is_its_own_account,
            an_unknown_key_is_rejected,
            only_an_administrator_learns_which_library_this_is,
            the_catalog_lists_every_series_once,
            books_are_listed_in_reading_order,
            what_a_reader_cannot_see_is_not_found,
            series_can_be_searched_and_narrowed,
            covers_are_images,
            a_book_arrives_whole,
            a_book_that_cannot_be_sent_says_why,
            a_saved_place_names_its_book,
            a_library_that_is_down_is_unavailable,
            an_answer_it_cannot_read_is_a_failure,
            optional_parts_match_what_is_offered,
        }
    };
    (@checks $scenario:ident; $($case:ident,)*) => {
        mod library_contract {
            use super::$scenario as scenario;

            $(
                #[test]
                fn $case() {
                    $crate::contract::hold(scenario, |scenario| $crate::contract::$case(scenario));
                }
            )*
        }
    };
}
