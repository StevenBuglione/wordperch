use serde::{Deserialize, Serialize};

use crate::wire::Wire;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ServerRelease {
    #[wire(description = "The release version, such as 0.1.0, or dev")]
    #[wire(min_length = 1)]
    pub version: String,
    #[wire(description = "The household build number; one build covers the server and every app built with it")]
    #[wire(minimum = 0)]
    pub build: i64,
    #[wire(
        description = "True when the server was installed from a bundle nobody signed. Left out for every other server"
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub local_build: Option<bool>,
}
