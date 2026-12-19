use serde::Deserialize;
use wordperch_library_provider_api::SeriesListing;

#[derive(Debug, Clone)]
pub struct Page {
    pub rows: Vec<SeriesListing>,
    pub more: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadingList {
    pub id: i32,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub item_count: i32,
    #[serde(default)]
    pub promoted: bool,
    #[serde(default)]
    pub owner_user_name: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadingListItem {
    pub id: i32,
    #[serde(default)]
    pub order: i32,
    pub chapter_id: i32,
    pub series_id: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Series {
    pub id: String,
    pub library_id: String,
    pub name: String,
}
