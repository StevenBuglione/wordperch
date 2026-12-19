use crate::preferences::Preferences;
use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Change {
    pub revision: i64,
    pub settings: Preferences,
}
