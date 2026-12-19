use serde::{Deserialize, Serialize};

use super::NoteDraft;
use crate::wire::Wire;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct NoteDrafts {
    pub drafts: Vec<NoteDraft>,
}
