//! The rules behind the reader's no-model Intelligence screens: their scope in a book
//! (`askScope`), the names in it (`NameIndex`), X-Ray's index, the chapter debrief, the recap's scopes and the
//! patterns of the assistant's rule-based turns.
//!
//! Text is indexed in UTF-16 code units, and the patterns are matched by hand with Java regular-expression semantics,
//! including the backtracking that changes what they find. The vectors in `tests/fixtures/assistant/vectors.json` are
//! the recorded answers for fixed scopes.

pub mod ask;
pub mod debrief;
pub mod names;
mod pattern;
mod random;
pub mod recap;
pub mod scope;
pub mod study;
mod text;
pub mod turns;
pub mod words;
pub mod xray;
