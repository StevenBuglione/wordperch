use serde::{Deserialize, Serialize};

use crate::wire::Wire;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReaderCapabilities {
    pub can_browse: bool,
    pub can_read: bool,
    #[wire(schema = r#"{"type": ["string", "null"], "enum": ["no_library_grants", "download_denied", null]}"#)]
    pub reason: serde_json::Value,
}
