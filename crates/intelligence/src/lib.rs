use workspace_hack as _;

pub mod agent_tokens;
pub mod assistant;
pub mod catalog;
pub mod consents;
pub mod gate;
pub mod harness;
mod ports;
pub use wordperch_intelligence_api::generation;
pub use wordperch_intelligence_api::openrouter;
pub mod preferences;
pub mod providers;
pub use wordperch_intelligence_api::rules;
pub mod settings;
pub mod spaces;
pub mod study;
pub mod tasks;
pub mod threads;
pub mod usage;
pub mod voice;
pub mod wiring;

pub trait Config: wordperch_intelligence_api::config::Config<wordperch_store::Sqlite> {}

impl<T: wordperch_intelligence_api::config::Config<wordperch_store::Sqlite>> Config for T {}

#[derive(Debug, Clone, Copy, Default)]
pub struct Intelligence;
