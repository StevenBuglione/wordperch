use serde::{Deserialize, Serialize};

use crate::wire::Wire;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ShelfCounts {
    #[wire(minimum = 0)]
    pub all: i64,
    #[wire(minimum = 0)]
    pub reading: i64,
    #[wire(minimum = 0)]
    pub unread: i64,
    #[wire(minimum = 0)]
    pub finished: i64,
    #[wire(description = "Books with a recording. Left out when there are none.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, minimum = 1)]
    pub listening: Option<i64>,
}
