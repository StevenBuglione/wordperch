//! Wire types first used by the `showcase` routes.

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
pub struct Showcase {
    #[wire(
        schema = r#"{"type": "array", "maxItems": 24, "items": {"type": "string", "pattern": "^showcase/[0-9]{1,2}$"}}"#
    )]
    pub covers: Vec<String>,
    /// What the owner named this server
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, min_length = 1, max_length = 60, default = r#""Home Library""#)]
    pub name: Option<String>,
}
