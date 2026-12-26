use serde::{Deserialize, Serialize};

use crate::wire::Wire;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct BookHistory {
    pub book_id: String,
    pub title: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub started: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub finishes: Option<Vec<i64>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub minutes: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub rating: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub last_read: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub started_day: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub finish_days: Option<Vec<i64>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct BookMarks {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub finished: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub hidden: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub next: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        schema = r#"{"type": ["string", "null"], "enum": ["loved", "liked", "not", null]}"#
    )]
    pub rating: Option<serde_json::Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct BookMarksChange {
    #[serde(default)]
    #[wire(optional, nullable)]
    pub finished: Option<bool>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub hidden: Option<bool>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub next: Option<bool>,
    #[wire(description = "loved, liked or not; an empty string clears it.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub rating: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct BookPrivacy {
    pub revision: i64,
    pub private: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[wire(description = "What an export holds (F-14). An empty request body exports everything, as zip.")]
pub struct ExportOptions {
    #[wire(
        description = "zip is everything, with notes, reading and ask chosen; markdown is one file per note with its id and revision in frontmatter, under folder; json is wordperch.json alone, which any WordPerch server can import."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = r#""zip""#)]
    pub format: Option<ExportOptionsFormat>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "true")]
    pub notes: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "true")]
    pub reading: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "true")]
    pub ask: Option<bool>,
    #[wire(
        description = "The folder a markdown export's notes go under. Characters a file name can't hold become spaces, and it is cut to 60 characters; an empty name is WordPerch."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = r#""WordPerch""#)]
    pub folder: Option<String>,
    #[wire(description = "Narrows the export to one book.")]
    #[serde(default)]
    #[wire(optional, nullable, min_length = 1, max_length = 64)]
    pub book: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum ExportOptionsFormat {
    #[serde(rename = "zip")]
    Zip,
    #[serde(rename = "markdown")]
    Markdown,
    #[serde(rename = "json")]
    Json,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct FinishChange {
    pub book_id: String,
    #[wire(description = "The finish to move or remove, in epoch seconds")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub at: Option<i64>,
    #[wire(description = "Its new time, or a finish to add")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub to: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct FinishDates {
    pub finishes: Vec<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct GoalsChange {
    #[serde(default)]
    #[wire(optional, nullable, minimum = 1, maximum = 1000)]
    pub books_per_year: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable, minimum = 1, maximum = 1440)]
    pub minutes_per_day: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub revision: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ImportReport {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub notes: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub bookmarks: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub places: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub marks: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub ratings: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub chapters: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub reading_time: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub finishes: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub goals: Option<i64>,
    #[wire(description = "Collections and smart shelves put back.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub shelves: Option<i64>,
    #[wire(description = "Books, recordings and chapters whose chosen music was put back.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub music: Option<i64>,
    #[wire(description = "Notebook pages that were put back.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub pages: Option<i64>,
    #[wire(description = "Helpers that were put back.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub helpers: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub already_here: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub missing_books: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub unplaced: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReadingDay {
    pub day: i64,
    pub minutes: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub chapters: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub finished: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReadingGoals {
    #[serde(default)]
    #[wire(optional, nullable, minimum = 1, maximum = 1000)]
    pub books_per_year: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable, minimum = 1, maximum = 1440)]
    pub minutes_per_day: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub revision: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReadingStats {
    pub zone: String,
    #[wire(description = "Days since 1970-01-01 in zone")]
    pub today: i64,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub counting_since: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub counting_since_day: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub week: Option<StatsPeriod>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub month: Option<StatsPeriod>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub year: Option<StatsPeriod>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub streak: Option<ReadingStreak>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub words_per_minute: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub days: Option<Vec<ReadingDay>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub books: Option<Vec<BookHistory>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub goals: Option<ReadingGoals>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub minutes_today: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReadingStreak {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub days: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub longest: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub read_today: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct StatsPeriod {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub minutes: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub words: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub books_finished: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub active_days: Option<i64>,
}
