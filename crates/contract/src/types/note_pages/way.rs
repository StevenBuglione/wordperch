use serde::{Deserialize, Serialize};

use super::{NoteAuthor, NoteBlock, NotePage};
use crate::wire::Wire;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(description = "How the reader likes their notes kept: one layout for every page, and rules in their own words.")]
pub struct NotebookWay {
    #[wire(
        description = "plain, questions or cards. The same notes are drawn differently; nothing in them changes. Show one you don't know as plain."
    )]
    pub layout: String,
    #[wire(description = "Oldest first. Empty until the reader adds one.")]
    pub rules: Vec<NoteRule>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "One of the reader's own pages to show a layout or a rule on. Absent when no page has two notes on it yet."
    )]
    pub page: Option<NotePage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, description = "The title of that page's book.")]
    pub book_title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "What that page would become. Nothing changes until the reader keeps it."
    )]
    pub trial: Option<NoteTrial>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "true when this server can show a rule on that page with the reader's model."
    )]
    pub can_try: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct NoteRule {
    pub id: String,
    #[wire(description = "One plain sentence.")]
    pub words: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, description = "The only book it is about; absent for every book.")]
    pub book: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub book_title: Option<String>,
    #[wire(description = "Who wrote it down. The agent does so only when the reader asks.")]
    pub author: NoteAuthor,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "A newer rule that says otherwise, and is followed instead of this one."
    )]
    pub set_aside_by: Option<NewerNoteRule>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct NewerNoteRule {
    pub rule: String,
    pub words: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "The title of the only book where it is followed instead; absent for every book."
    )]
    pub only_in: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct NoteTrial {
    pub id: String,
    #[wire(description = "The page it is about.")]
    pub page: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, description = "The rule it follows; absent when it is about a layout.")]
    pub rule: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, description = "The layout every page gets when it is kept.")]
    pub layout: Option<String>,
    #[wire(description = "The page's blocks as they would be.")]
    pub blocks: Vec<NoteBlock>,
    #[wire(description = "false when the page already is that way, so there is nothing to keep.")]
    pub changes: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NotebookLayoutInput {
    #[wire(pattern = "^[a-z][a-z0-9-]{0,31}$", description = "plain, questions or cards.")]
    pub layout: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NoteRuleInput {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        pattern = "^[A-Za-z0-9_-]{8,64}$",
        description = "A new rule's id, when the app chooses it. Sending the same one again adds nothing."
    )]
    pub id: Option<String>,
    #[wire(max_length = 240)]
    pub words: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        max_length = 64,
        description = "The only book it is about; leave it out for every book."
    )]
    pub book: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[wire(description = "Either a rule or a layout, never both.")]
pub struct NoteTrialRequest {
    #[wire(description = "A new UUID, used as the task's id. Sending it twice gives the same task.")]
    pub operation_id: String,
    #[wire(max_length = 64)]
    pub page: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, max_length = 64)]
    pub rule: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, pattern = "^[a-z][a-z0-9-]{0,31}$")]
    pub layout: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct NoteTrialKept {
    pub way: NotebookWay,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "The change made to the page, to undo it. Absent when only the layout changed."
    )]
    pub change: Option<String>,
}
