use serde_json::Value;
use wordperch_voice_api::LiveTools;

use super::session::Ahead;
use crate::rules::scope::Scope;

#[derive(Debug, Clone)]
pub struct Loaded {
    pub scope: Scope,
    pub title: String,
    pub ahead: Ahead,
}

pub type Loads = Box<dyn Fn() -> Option<Loaded> + Send + Sync>;

pub trait Sketches: LiveTools {
    fn pictures(&self) -> Vec<Value>;
}
