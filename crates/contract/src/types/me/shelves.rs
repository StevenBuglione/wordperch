use serde::{Deserialize, Serialize};

use crate::types::{CoverBook, ProviderId, ShelfBook};
use crate::wire::Wire;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReaderShelf {
    pub id: String,
    pub kind: ReaderShelfKind,
    pub name: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub description: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub rules: Option<ShelfRules>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub sort: Option<ReaderShelfSort>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub shared: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub home: Option<bool>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub books: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub mine: Option<bool>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub owner: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub holds: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, format = "int64")]
    pub updated_at: Option<i64>,
    #[wire(
        description = "Up to three books, when asked for with covers: the one being read, then the next, then the rest in order."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub covers: Option<Vec<CoverBook>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum ReaderShelfKind {
    #[serde(rename = "collection")]
    Collection,
    #[serde(rename = "smart")]
    Smart,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum ReaderShelfSort {
    #[serde(rename = "added")]
    Added,
    #[serde(rename = "title")]
    Title,
    #[serde(rename = "author")]
    Author,
    #[serde(rename = "manual")]
    Manual,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReaderShelves {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub mine: Option<Vec<ReaderShelf>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub shared: Option<Vec<ReaderShelf>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub max_shelves: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub max_books: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub libraries: Option<Vec<ShelfLibrary>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReadingListAdd {
    #[serde(default)]
    #[wire(optional, nullable)]
    pub list_id: Option<ProviderId>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub title: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReadingListDetail {
    pub id: ProviderId,
    pub title: String,
    pub books: Vec<ShelfBook>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReadingListSummary {
    pub id: ProviderId,
    pub title: String,
    pub count: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub promoted: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub has: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReadingLists {
    pub lists: Vec<ReadingListSummary>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ShelfBooksChange {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub add: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub remove: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ShelfInput {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub kind: Option<ShelfInputKind>,
    #[wire(min_length = 1, max_length = 80)]
    pub name: String,
    #[serde(default)]
    #[wire(optional, nullable, max_length = 500)]
    pub description: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub rules: Option<ShelfRules>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub sort: Option<ShelfInputSort>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub shared: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub home: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum ShelfInputKind {
    #[serde(rename = "collection")]
    Collection,
    #[serde(rename = "smart")]
    Smart,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum ShelfInputSort {
    #[serde(rename = "added")]
    Added,
    #[serde(rename = "title")]
    Title,
    #[serde(rename = "author")]
    Author,
    #[serde(rename = "manual")]
    Manual,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ShelfLibrary {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ShelfOrder {
    pub ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ShelfPreview {
    pub books: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub sample: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(description = "Every rule given must match; a list matches any of its values.")]
pub struct ShelfRules {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, max_items = 50)]
    pub authors: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, max_items = 50)]
    pub series: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, max_items = 50)]
    pub genres: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub formats: Option<Vec<ShelfRulesFormatsItem>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub states: Option<Vec<ShelfRulesStatesItem>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub ratings: Option<Vec<ShelfRulesRatingsItem>>,
    #[serde(default)]
    #[wire(optional, nullable, minimum = 1, maximum = 36500)]
    pub added_within_days: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable, minimum = 0)]
    pub min_hours: Option<f64>,
    #[serde(default)]
    #[wire(optional, nullable, minimum = 0)]
    pub max_hours: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, max_items = 50)]
    pub libraries: Option<Vec<String>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum ShelfRulesFormatsItem {
    #[serde(rename = "epub")]
    Epub,
    #[serde(rename = "pdf")]
    Pdf,
    #[serde(rename = "comic")]
    Comic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum ShelfRulesRatingsItem {
    #[serde(rename = "loved")]
    Loved,
    #[serde(rename = "liked")]
    Liked,
    #[serde(rename = "not")]
    Not,
    #[serde(rename = "unrated")]
    Unrated,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum ShelfRulesStatesItem {
    #[serde(rename = "unread")]
    Unread,
    #[serde(rename = "reading")]
    Reading,
    #[serde(rename = "finished")]
    Finished,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct UpNextOrder {
    pub books: Vec<String>,
}
