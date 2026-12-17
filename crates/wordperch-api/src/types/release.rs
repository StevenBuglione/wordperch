//! Wire types first used by the `release` routes.

#![allow(
    unused_imports,
    clippy::wildcard_imports,
    reason = "each area uses the types of the others"
)]

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::*;
use crate::wire::Wire;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ServerRelease {
    /// The release version, such as 0.1.0, or dev
    #[wire(min_length = 1)]
    pub version: String,
    /// The household build number; one build covers the server and every app built with it
    #[wire(minimum = 0)]
    pub build: i64,
}
