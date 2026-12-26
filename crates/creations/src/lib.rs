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
use wordperch_creations_api::run::{Asked, Before, Change, Kept, Language, Plain, Ran, Shown, Stopped};
use wordperch_creations_api::{Need, Problem};

#[derive(Debug, Clone, Copy, Default)]
pub struct Creations;

impl Creations {
    #[inline]
    pub fn starts(creation: &Creation) -> BTreeMap<String, Value> {
        run::starts(creation)
    }
}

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
