mod check;
mod json;
mod kept;
mod needs;
mod plain;
mod read;
mod run;
mod walk;

use std::collections::BTreeMap;

use workspace_hack as _;

use wordperch_creations_api::format::{Creation, Place};
use wordperch_creations_api::library::{Assistant, Library, Value};
use wordperch_creations_api::run::{Around, Asked, Before, Change, Kept, Language, Plain, Ran, Shown, Stopped, Turn};
use wordperch_creations_api::{Need, Problem};

#[derive(Debug, Clone, Copy, Default)]
pub struct Creations;

impl wordperch_creations_api::Creations for Creations {
    #[inline]
    fn read(text: &str) -> Result<Creation, Vec<Problem>> {
        read::read(text)
    }

    #[inline]
    fn needs(creation: &Creation) -> Vec<Need> {
        needs::needs(creation)
    }

    #[inline]
    fn plain(creation: &Creation, chosen: &BTreeMap<String, String>, language: Language) -> Plain {
        plain::plain(creation, chosen, language)
    }

    #[inline]
    fn around(around: Around<'_>, language: Language) -> String {
        plain::around(around, language)
    }

    #[inline]
    fn starts(creation: &Creation) -> BTreeMap<String, Value> {
        run::starts(creation)
    }

    #[inline]
    fn chosen_words(
        creation: &Creation,
        chosen: &BTreeMap<String, Value>,
        lost: &[String],
        language: Language,
    ) -> BTreeMap<String, String> {
        plain::chosen_words(creation, chosen, lost, language)
    }

    #[inline]
    fn turn(file: &str, chosen: &BTreeMap<String, Value>, place: &str, language: Language) -> Option<Turn> {
        plain::turn_of(file, chosen, place, language)
    }

    #[inline]
    fn turned(file: &str, chosen: &mut BTreeMap<String, Value>, place: &str, value: &str) -> Result<String, Problem> {
        plain::turned(file, chosen, place, value)
    }

    #[inline]
    fn run<L: Library, A: Assistant>(
        creation: &Creation,
        rule: &str,
        asked: &Asked<'_>,
        library: &L,
        assistant: Option<&A>,
    ) -> Result<Ran, Stopped> {
        run::run(creation, rule, asked, library, assistant)
    }

    #[inline]
    fn keep(creation: &Creation, kept: &mut Kept, changes: &[Change]) -> Before {
        kept::keep(creation, kept, changes)
    }

    #[inline]
    fn undo(kept: &mut Kept, before: Before) -> Vec<String> {
        kept::undo(kept, before)
    }

    #[inline]
    fn show<L: Library>(creation: &Creation, at: Place, asked: &Asked<'_>, library: &L) -> Result<Vec<Shown>, Stopped> {
        run::show(creation, at, asked, library)
    }
}
