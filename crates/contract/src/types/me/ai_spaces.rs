use serde::{Deserialize, Serialize};

use crate::types::{AiMovedChats, AiThread};
use crate::wire::Wire;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(
    description = "Everything the reader has around one book, as of their current place (#323). Chats, items and notes past it are left out and only counted."
)]
pub struct AiBookSpace {
    pub book: String,
    pub title: String,
    #[wire(description = "false when AI is off for this book or reader; chats and known are then empty.")]
    pub ai: bool,
    #[wire(description = "Up to 50 chats, pinned first, then the most recently used. Archived chats aren't here.")]
    pub chats: Vec<AiThread>,
    #[wire(description = "Every chat the list is taken from: up to the reader's place and not archived.")]
    pub chat_count: i64,
    #[wire(description = "Chats that wait until the reader gets further.")]
    pub later_chats: i64,
    pub archived_chats: i64,
    #[wire(description = "What the chats have settled about the reader's reading, newest first.")]
    pub known: Vec<AiKnown>,
    #[wire(description = "Items that wait until the reader gets further.")]
    pub later_known: i64,
    pub notes: AiSpaceNotes,
    pub highlights: AiSpaceNotes,
    #[wire(description = "Study cards of this book due now.")]
    pub cards_due: i64,
    #[wire(description = "The reader saved a recap of this book.")]
    pub has_recap: bool,
    #[wire(description = "The reader has started a quiz on this book.")]
    pub has_quiz: bool,
    #[wire(description = "The projects some of this book's chats are in now, so they can be found from here.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub moved: Option<Vec<AiMovedChats>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(description = "One plain sentence the reader's chats about a book share.")]
pub struct AiKnown {
    pub id: String,
    pub text: String,
    #[wire(description = "interest, view, question or settled.")]
    pub kind: String,
    #[wire(description = "The reader corrected it: these are their own words, and no chat changes them.")]
    pub by_reader: bool,
    #[wire(format = "int64")]
    pub created_at: i64,
    #[wire(format = "int64")]
    pub updated_at: i64,
    pub sources: Vec<AiKnownSource>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(description = "The chat and the reader's message an item was learned from.")]
pub struct AiKnownSource {
    pub thread: String,
    pub message: String,
    #[wire(description = "The chat's title.")]
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AiKnownChange {
    #[wire(description = "The reader's own sentence, up to 200 characters on one line.")]
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AiSpaceNotes {
    #[wire(description = "Those up to the reader's place.")]
    pub count: i64,
    #[wire(description = "The three most recently changed.")]
    pub newest: Vec<AiSpaceNote>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AiSpaceNote {
    pub id: String,
    #[wire(description = "Up to 300 characters.")]
    pub quote: String,
    #[wire(description = "What the reader wrote, up to 300 characters; empty for a highlight.")]
    pub text: String,
    #[wire(description = "The number the book prints for this chapter. Left out where it prints none.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub chapter: Option<i64>,
    pub href: String,
    pub start: i64,
    pub end: i64,
    #[wire(format = "int64")]
    pub updated_at: i64,
}
