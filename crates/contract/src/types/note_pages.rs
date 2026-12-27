use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::wire::{Value, Wire};

mod changes;
mod journal;
mod operations;
mod way;

pub use changes::{
    NotePageChange, NotePageChangeOrigin, NotePageChanged, NotePageConflict, NotePageHistory, NotePageKept,
    NotePageTouched, NotePageUndone,
};
pub use journal::{
    BookJournal, NoteQuestion, NoteScrap, NoteUnnumbered, NotebookBook, NotebookHome, NotebookInsight, OnePageRequest,
};
pub use operations::{
    NoteChangeBlock, NoteInsertBlock, NoteMoveBlock, NoteOperation, NotePageEdit, NoteRemoveBlock, NoteSetKind,
    NoteSetLayout, NoteSetTitle,
};
pub use way::{
    NewerNoteRule, NoteRule, NoteRuleInput, NoteTrial, NoteTrialKept, NoteTrialRequest, NotebookLayoutInput,
    NotebookWay,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[serde(rename_all = "lowercase")]
pub enum NoteAuthor {
    Reader,
    Agent,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(description = "A page of the reader's notebook without its blocks. Times are in milliseconds.")]
pub struct NotePageCard {
    pub id: String,
    pub title: String,
    #[wire(description = "page, idea, person, question, story or book. Show a kind you don't know as a page.")]
    pub kind: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[wire(
        optional,
        description = "The kind operation can change its kind. Absent for a book's own page, and from a server that doesn't know the operation."
    )]
    pub kind_can_change: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, description = "The book it belongs to; absent for a page of its own.")]
    pub book: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "The earliest chapter its blocks were made from, numbered as in NoteScrap. Absent when no block has one."
    )]
    pub chapter: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "That chapter's name in the book's own table of contents. A page made only from chapters without a number has the name of the first one that has any."
    )]
    pub chapter_title: Option<String>,
    #[wire(description = "How the app lays the page out: plain unless the reader or the agent chose another.")]
    pub layout: String,
    #[wire(description = "Who made the page.")]
    pub author: NoteAuthor,
    #[wire(description = "Goes up with every change. Send it with the operations made from this copy.")]
    pub revision: i64,
    #[wire(description = "Its first words, up to 200 characters.")]
    pub preview: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "The line the searched words were found in; absent when only the title matched."
    )]
    pub found: Option<String>,
    #[wire(format = "int64")]
    pub created_at: i64,
    #[wire(format = "int64")]
    pub updated_at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct NotePages {
    pub pages: Vec<NotePageCard>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "Send it back as before for older pages; absent on the last one."
    )]
    pub next: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct NotePage {
    pub page: NotePageCard,
    #[wire(description = "In the order they are read.")]
    pub blocks: Vec<NoteBlock>,
    #[wire(description = "The pages this one links to, with their titles as they are now.")]
    pub links: Vec<NotePageLink>,
    #[wire(description = "The blocks of other pages that link here, up to 100, the most recently changed page first.")]
    pub linked_from: Vec<NotePageLink>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "The layout the reader chose for every page, when this one has none of its own: questions or cards. Absent for plain."
    )]
    pub shown_as: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[wire(
        optional,
        description = "The names of the chapters the blocks were made from, in the book's own table of contents. A block whose chapter has none is left out."
    )]
    pub chapter_titles: Vec<NoteBlockChapter>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[wire(
        optional,
        description = "Lines on this page that belong with a line in the notes on another book, the newest first. Never one that tells what the reader hasn't reached in either book."
    )]
    pub pairs: Vec<NotePair>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct NotePair {
    pub id: String,
    #[wire(description = "One sentence that says why the two belong together.")]
    pub why: String,
    #[wire(description = "The side on the page that was asked for.")]
    pub here: NotePairSide,
    pub there: NotePairSide,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct NotePairSide {
    pub page: String,
    pub block: String,
    pub book: String,
    pub book_title: String,
    #[wire(description = "The book's own words.")]
    pub quote: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub chapter: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct NoteBlockChapter {
    pub block: String,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct NotePageLink {
    pub page: String,
    pub title: String,
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub book: Option<String>,
    #[wire(description = "The block that holds the link.")]
    pub block: String,
    #[wire(description = "That block's words, up to 200 characters.")]
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[wire(description = "Words up to end, counted in UTF-16 units from the start of the text, and how they look.")]
pub struct NoteSpan {
    #[wire(minimum = 0)]
    pub end: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "bold, italic, underline, strikethrough and code are true; href is a web address, or wordperch:page/ and a page's id."
    )]
    pub marks: Option<BTreeMap<String, Value>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[wire(description = "What a block was made from: a highlight or note, a question asked in a chat, or a passage.")]
pub struct NoteSource {
    #[wire(description = "note, message or passage.")]
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, max_length = 64, description = "The highlight, note or message.")]
    pub id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, max_length = 64, description = "With message: its chat.")]
    pub thread: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, max_length = 64)]
    pub book: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, max_length = 64)]
    pub edition: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, max_length = 2048)]
    pub href: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, minimum = 0)]
    pub start: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, minimum = 0)]
    pub end: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        minimum = 0,
        description = "The number the book prints for this chapter. Left out where it prints none."
    )]
    pub chapter: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(
    description = "One block of a page. kind is paragraph, heading, list, ordered, checklist, callout, divider, passage, link, character, table, research, prompt or picture. Show the text of a kind you don't know and keep the block as it is."
)]
pub struct NoteBlock {
    pub id: String,
    pub kind: String,
    #[wire(description = "Every block has its words here, whatever its kind.")]
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "How far it is nested under the blocks before it, from 1; absent at the outer level."
    )]
    pub depth: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "heading: level. checklist: checked. passage: chapter. link and character: id, the page linked to. table: cells, rows of text. prompt: answer. picture: what draws it. A paragraph may have cue, the question it answers, and name, a few words for it."
    )]
    pub fields: Option<BTreeMap<String, Value>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub spans: Option<Vec<NoteSpan>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub sources: Option<Vec<NoteSource>>,
    #[wire(description = "reader once the reader has written or changed it. Tidying never touches those.")]
    pub author: NoteAuthor,
    #[wire(description = "The page's revision when it last changed.")]
    pub revision: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NoteBlockInput {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        pattern = "^[A-Za-z0-9_-]{1,64}$",
        description = "Chosen by the app so it can refer to the block at once. The server makes one when it is absent."
    )]
    pub id: Option<String>,
    #[wire(pattern = "^[a-z][a-z0-9_]{0,31}$")]
    pub kind: String,
    #[serde(default)]
    #[wire(optional, max_length = 20000, default = "\"\"")]
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, minimum = 0, maximum = 8)]
    pub depth: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub fields: Option<BTreeMap<String, Value>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub spans: Option<Vec<NoteSpan>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub sources: Option<Vec<NoteSource>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NotePageInput {
    #[wire(
        pattern = "^[A-Za-z0-9_-]{8,64}$",
        description = "Sending the same one again answers with the page already made."
    )]
    pub operation_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        pattern = "^[A-Za-z0-9_-]{8,64}$",
        description = "The new page's id, when the app chooses it."
    )]
    pub id: Option<String>,
    #[wire(max_length = 200)]
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, default = "\"page\"")]
    pub kind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, max_length = 64)]
    pub book: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, pattern = "^[a-z][a-z0-9-]{0,31}$", default = "\"plain\"")]
    pub layout: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, description = "Up to 500 to start with.")]
    pub blocks: Option<Vec<NoteBlockInput>>,
}

pub(super) fn register(registry: &mut crate::wire::Registry) {
    registry.include::<BookJournal>();
    registry.include::<NotebookHome>();
    registry.include::<NotePageConflict>();
    registry.include::<NotebookWay>();
}
