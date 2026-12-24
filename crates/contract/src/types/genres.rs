use serde::{Deserialize, Serialize};

use super::CoverBook;
use crate::wire::Wire;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct Genre {
    pub name: String,
    #[wire(minimum = 1)]
    pub books: i64,
    #[wire(
        description = "Up to three books, when asked for with covers: the one being read, then the next, then the rest in order."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub covers: Option<Vec<CoverBook>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct Genres {
    pub genres: Vec<Genre>,
}
