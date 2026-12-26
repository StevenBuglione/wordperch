use serde::{Deserialize, Serialize};

use crate::wire::Wire;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct HighlightBookCount {
    pub id: String,
    pub title: String,
    pub count: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct HighlightEntry {
    pub id: String,
    pub book_id: String,
    pub book_title: String,
    #[wire(description = "The number the book prints for this chapter. Left out where it prints none.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub chapter: Option<i64>,
    #[wire(
        description = "The name of the place's chapter in the book's own table of contents: the last entry at or before it."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, max_length = 200)]
    pub chapter_title: Option<String>,
    #[wire(description = "resource#offset of the passage; absent while it waits for its passage in a changed file.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub href: Option<String>,
    pub quote: String,
    #[wire(description = "The reader's own words on it; empty for a plain highlight.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub note: Option<String>,
    #[wire(description = "The note's #tags, lower-cased.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub tags: Option<Vec<String>>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct HighlightExportRequest {
    pub format: HighlightExportRequestFormat,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub filter: Option<HighlightFilter>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum HighlightExportRequestFormat {
    #[serde(rename = "markdown")]
    Markdown,
    #[serde(rename = "csv")]
    Csv,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct HighlightFilter {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub q: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub book: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub tag: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub from: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub to: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct HighlightPage {
    pub highlights: Vec<HighlightEntry>,
    #[wire(description = "Pass back as cursor for the next page; absent on the last.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub next: Option<String>,
    #[wire(description = "Every highlight the filter matches, on all pages.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub total: Option<i64>,
    #[wire(description = "First page only.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub books: Option<Vec<HighlightBookCount>>,
    #[wire(description = "First page only, most used first.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub tags: Option<Vec<String>>,
}

pub(super) fn register(registry: &mut crate::wire::Registry) {
    registry.include::<HighlightBookCount>();
    registry.include::<HighlightEntry>();
    registry.include::<HighlightExportRequest>();
    registry.include::<HighlightFilter>();
    registry.include::<HighlightPage>();
}
