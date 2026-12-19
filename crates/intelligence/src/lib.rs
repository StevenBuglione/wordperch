use workspace_hack as _;

pub mod agent_tokens;
pub mod assistant;
pub mod catalog;
pub mod consents;
pub mod gate;
pub mod generation;
pub mod openrouter;
pub mod preferences;
pub mod providers;
pub mod rules;
pub mod settings;
pub mod study;
pub mod tasks;
pub mod threads;
pub mod usage;
pub mod voice;

pub trait Config: wordperch_intelligence_api::config::Config<wordperch_store::Sqlite> {}

impl<T: wordperch_intelligence_api::config::Config<wordperch_store::Sqlite>> Config for T {}
