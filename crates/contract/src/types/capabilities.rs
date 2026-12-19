use serde::{Deserialize, Serialize};

use crate::wire::Wire;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct Features {
    #[wire(constant = 2)]
    pub api_major: i64,
    pub library_configured: bool,
    pub display_major: i64,
}
