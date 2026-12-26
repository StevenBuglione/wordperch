use workspace_hack as _;

#[cfg(feature = "contract")]
pub mod contract;
pub mod format;
pub mod library;
pub mod needs;
pub mod run;

use std::collections::BTreeMap;

pub use format::Creation;
pub use needs::Need;

pub mod limits {
    pub const FILE: usize = 32 * 1024;
    pub const NAME: usize = 40;
    pub const WORDS: usize = 300;
    pub const TEXT: usize = 2_000;
    pub const CHOICES: usize = 8;
    pub const LISTS: usize = 5;
    pub const FIELDS: usize = 20;
    pub const KEPT: usize = 1_000;
    pub const RULES: usize = 8;
    pub const SHOWS: usize = 5;
    pub const LOOKS: usize = 8;
    pub const WORKS: usize = 16;
    pub const THENS: usize = 8;
    pub const PARTS: usize = 40;
    pub const ASKS: usize = 1;
    pub const ASKED_ROWS: usize = 20;
    pub const SHOWN: usize = 200;
    pub const LOOKED: usize = 20_000;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub at: String,
    pub says: String,
}

pub trait Creations {
    fn read(text: &str) -> Result<Creation, Vec<Problem>>;

    fn needs(creation: &Creation) -> Vec<Need>;

    fn plain(creation: &Creation, chosen: &BTreeMap<String, String>, language: run::Language) -> run::Plain;

    fn run<L: library::Library, A: library::Assistant>(
        creation: &Creation,
        rule: &str,
        asked: &run::Asked<'_>,
        library: &L,
        assistant: Option<&A>,
    ) -> Result<run::Ran, run::Stopped>;

    fn keep(creation: &Creation, kept: &mut run::Kept, changes: &[run::Change]) -> run::Before;

    fn undo(kept: &mut run::Kept, before: run::Before) -> Vec<String>;

    fn show<L: library::Library>(
        creation: &Creation,
        at: format::Place,
        asked: &run::Asked<'_>,
        library: &L,
    ) -> Result<Vec<run::Shown>, run::Stopped>;
}
