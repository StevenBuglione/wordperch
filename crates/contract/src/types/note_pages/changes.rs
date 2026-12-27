use serde::{Deserialize, Serialize};

use super::{NoteBlock, NotePageCard};
use crate::wire::Wire;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[serde(rename_all = "lowercase")]
#[wire(description = "reader by hand, talk aloud, chat when asked in one, tidy by itself.")]
pub enum NotePageChangeOrigin {
    Reader,
    Talk,
    Chat,
    Tidy,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct NotePageTouched {
    pub page: String,
    pub title: String,
    #[wire(description = "The page's revision right after the change.")]
    pub revision: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(description = "One change, which can be undone as a whole, and what it did across every page it touched.")]
pub struct NotePageChange {
    pub id: String,
    pub origin: NotePageChangeOrigin,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "One line from whoever made it. Absent for the reader's own: say it from the counts."
    )]
    pub summary: Option<String>,
    pub added: i64,
    pub changed: i64,
    pub moved: i64,
    pub removed: i64,
    pub pages_added: i64,
    pub pages_removed: i64,
    #[wire(description = "It renamed a page or changed its layout.")]
    pub restyled: bool,
    #[wire(description = "Up to 20, the page asked about first.")]
    pub pages: Vec<NotePageTouched>,
    #[wire(format = "int64")]
    pub created_at: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, format = "int64")]
    pub undone_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct NotePageChanged {
    #[wire(description = "The page as it is now, with its new revision.")]
    pub page: NotePageCard,
    pub change: NotePageChange,
    #[wire(description = "The blocks this change added, changed or moved, as they are now, in the page's order.")]
    pub blocks: Vec<NoteBlock>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(description = "Nothing was applied, because something these operations touch has changed since their revision.")]
pub struct NotePageConflict {
    #[wire(description = "notebook_changed")]
    pub code: String,
    pub page: NotePageCard,
    #[wire(description = "The blocks that changed, as they are now.")]
    pub blocks: Vec<NoteBlock>,
    #[wire(description = "Blocks the operations name that are no longer on the page.")]
    pub gone: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct NotePageHistory {
    pub changes: Vec<NotePageChange>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        format = "int64",
        description = "Send it back as before for older ones; absent on the last page."
    )]
    pub next: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(description = "Something an undo left alone, because it was changed again afterwards.")]
pub struct NotePageKept {
    pub page: String,
    pub title: String,
    #[wire(description = "block, title, layout, kind or page.")]
    pub what: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub block: Option<String>,
    #[wire(description = "Its words now, up to 200 characters; empty when it is gone.")]
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct NotePageUndone {
    pub change: NotePageChange,
    #[wire(description = "The pages it put back, as they are now.")]
    pub pages: Vec<NotePageCard>,
    #[wire(description = "Pages that are gone again because the change had made them.")]
    pub removed: Vec<String>,
    pub kept: Vec<NotePageKept>,
}
