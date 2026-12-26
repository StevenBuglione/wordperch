use crate::wire::Wire;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct PrintedStart {
    #[wire(max_length = 200)]
    pub title: String,
    #[wire(description = "The number the book prints. Absent where it prints none, or none that can be trusted.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, minimum = 1)]
    pub number: Option<i64>,
    #[wire(description = "The section the chapter begins in.")]
    pub href: String,
    #[wire(
        description = "Where the chapter begins in the section's text, in UTF-16 units.",
        minimum = 0
    )]
    pub offset: i64,
    #[wire(description = "Whether a list of chapters shows it. A cover or a part's own page isn't shown.")]
    pub listed: bool,
}
