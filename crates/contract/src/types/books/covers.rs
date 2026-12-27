use serde::{Deserialize, Serialize};

use super::ShelfBookStatus;
use crate::wire::Wire;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct BookOwnCover {
    #[wire(
        description = "Names the chosen picture and changes with it, so that a kept one can be fetched again. Absent while the library's own or a drawn cover shows."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub version: Option<String>,
    #[wire(
        optional,
        description = "Someone chose the cover the app draws, although there is a picture. Left out otherwise."
    )]
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub drawn: bool,
    #[wire(
        optional,
        description = "This reader chose the picture or the drawn cover. Left out for anyone else's."
    )]
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub you: bool,
    #[wire(description = "This reader may choose another cover, or take the chosen one back.")]
    pub editable: bool,
    #[wire(description = "The cover the book has without the chosen one.")]
    pub found: BookFoundCover,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct BookFoundCover {
    pub kind: BookFoundCoverKind,
    #[wire(
        optional,
        description = "What the library is called here. Only for a cover from a connected library."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[serde(rename_all = "snake_case")]
pub enum BookFoundCoverKind {
    File,
    Library,
    Source,
    None,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(description = "A book that stands for its author, series, shelf or genre: enough to draw its cover.")]
pub struct CoverBook {
    #[wire(format = "uuid")]
    pub id: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub author: Option<String>,
    pub status: ShelfBookStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, minimum = 1, maximum = 100)]
    pub progress_percent: Option<i64>,
    #[wire(
        description = "Left out while the library's cover is fine or unchecked. none: there is no cover file. replaced: the file is a printed page, a blank sheet or a picture shared by unrelated books, so a cover is drawn instead. original: it would be replaced, but this reader chose the file."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub cover_state: Option<CoverState>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CoverChoice {
    #[wire(description = "Whether this reader sees the library's own cover although the check would replace it")]
    pub original: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum CoverState {
    #[serde(rename = "none")]
    None,
    #[serde(rename = "replaced")]
    Replaced,
    #[serde(rename = "original")]
    Original,
}
