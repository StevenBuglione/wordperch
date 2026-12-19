pub mod cache;
pub mod model;
pub mod operations;
pub mod settings;
pub mod store;

pub use wordperch_intelligence_api::study::wire;

pub fn compose(blocks: &[&str], questions: &[&str]) -> Option<(Vec<usize>, Vec<usize>)> {
    wordperch_openui::compose(blocks, questions)
        .ok()
        .map(|c| (c.blocks, c.questions))
}
