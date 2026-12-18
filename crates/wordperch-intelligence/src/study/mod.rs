//! Study (M8 slice 7b, Kotlin `Library.planStudy`, `StudyOperations.kt`, `StudyHistory.kt` and `StudySaves.kt`): a
//! recap, an explanation or a quiz of what the reader has read, the quiz's record in `reader_study`, the short-lived
//! tickets a prepared request runs on, and a paragraph kept as a note.

pub mod cache;
pub mod model;
pub mod operations;
pub mod settings;
pub mod store;
pub mod wire;

/// The page's layout as OpenUI composes it (`OpenUi.compose`): which blocks and questions it keeps, in order, or
/// `None` when it refuses them.
pub fn compose(blocks: &[&str], questions: &[&str]) -> Option<(Vec<usize>, Vec<usize>)> {
    wordperch_openui::compose(blocks, questions)
        .ok()
        .map(|c| (c.blocks, c.questions))
}
