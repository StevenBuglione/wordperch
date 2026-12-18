//! The rules behind the reader's no-model Intelligence screens (Kotlin `assistant/`): their scope in a book
//! (`askScope`), the names in it (`NameIndex`), X-Ray's index, the chapter debrief, the recap's scopes and the
//! patterns of the assistant's rule-based turns.
//!
//! Text is UTF-16 code units, as the JVM indexes it, and Java's regular expressions are matched by hand, with the
//! backtracking that changes what they find. The vectors in `tests/fixtures/assistant/vectors.json` are Kotlin's
//! answers for the same scopes.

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
