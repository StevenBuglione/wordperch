use super::fitting::{AddedBookFitted, AddedBookLookup, AddedBookNotLookedUp, AddedBookQuestion};
use crate::wire::{Registry, Wire};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[serde(rename_all = "snake_case")]
pub enum AddedBookState {
    Uploading,
    Checking,
    Added,
    AlreadyThere,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[serde(rename_all = "snake_case")]
pub enum AddedBookReason {
    Unsupported,
    Protected,
    Damaged,
    ChapterTooLong,
    Empty,
    Changed,
    NoSpace,
    Server,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[serde(rename_all = "snake_case")]
pub enum AddedBookAudience {
    Everyone,
    Private,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AddedBookSeries {
    #[wire(
        optional,
        description = "The series to open. Left out while this is the only book of the series."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub name: String,
    #[wire(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AddedBookFound {
    #[wire(description = "The ordinary book id: opening, covers and everything else work as for any book.")]
    pub id: String,
    pub title: String,
    pub authors: Vec<String>,
    #[wire(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub series: Option<AddedBookSeries>,
    pub format: String,
    #[wire(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    #[wire(description = "Whether the file has a cover of its own.")]
    pub cover: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AddedBook {
    pub id: String,
    pub key: String,
    pub name: String,
    pub bytes: i64,
    #[wire(description = "How much of the file has arrived. The next part starts here.")]
    pub received: i64,
    pub state: AddedBookState,
    #[wire(optional, description = "Why the file was not added. Only with the state failed.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<AddedBookReason>,
    #[wire(
        optional,
        description = "Whether sending the same file again can help. Only with the state failed."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retry: Option<bool>,
    pub audience: AddedBookAudience,
    #[wire(description = "Whether this person may change who sees the book.")]
    pub may_share: bool,
    pub added_at: i64,
    #[wire(
        optional,
        description = "The book, once it can be opened: the new one, or the one that was already there."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub book: Option<AddedBookFound>,
    #[wire(
        optional,
        description = "Where WordPerch placed the book by itself, or after an answer. Left out when it had nothing to join."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fitted: Option<AddedBookFitted>,
    #[wire(
        optional,
        description = "What WordPerch was not sure about. The book can be read all the same, and the question may stay open."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub question: Option<AddedBookQuestion>,
    #[wire(
        optional,
        description = "How far looking the book up has come. Left out when no source is asked about it."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lookup: Option<AddedBookLookup>,
    #[wire(
        optional,
        description = "Why no source may be asked about this book. Only while an outside source for books is on. Then neither looking up again nor a search finds anything."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub not_looked_up: Option<AddedBookNotLookedUp>,
    #[wire(
        optional,
        description = "True when this person's own AI could help with the book and they have not said yet whether it may. Their answer is lookForBooks in their AI settings, for this book and later ones."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offer_ai: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AddedBookLimits {
    pub bytes: i64,
    #[wire(description = "The most bytes one part may have.")]
    pub part: i64,
    #[wire(description = "How many files may be unfinished at once.")]
    pub open: i64,
    pub formats: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AddedBooks {
    pub limits: AddedBookLimits,
    #[wire(description = "Whether this person may add books. Without it they still see and remove what they added.")]
    pub may_add: bool,
    #[wire(
        optional,
        description = "True when at least one outside source for books is on, so a book can be looked up and searched for. Otherwise it is left out."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub may_look_up: Option<bool>,
    pub starts_as: AddedBookAudience,
    pub items: Vec<AddedBook>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AddedBookInput {
    #[wire(
        description = "The app's own name for the file: 8 to 64 letters, digits or hyphens. The same key is the same file."
    )]
    pub key: String,
    pub name: String,
    pub bytes: i64,
    #[wire(optional, description = "With it, a file that is already there is not sent at all.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
    #[wire(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audience: Option<AddedBookAudience>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AddedBookAudienceInput {
    pub audience: AddedBookAudience,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[serde(rename_all = "snake_case")]
pub enum AddedBookDetailSourceKind {
    File,
    Person,
    Library,
    Source,
    Connection,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AddedBookDetailSource {
    pub kind: AddedBookDetailSourceKind,
    #[wire(
        optional,
        description = "True when the person is the one asking. Only with the kind person."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub you: Option<bool>,
    #[wire(optional, description = "The plugin that found it. Only with the kind source.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[wire(optional, description = "The source as people know it. Only with the kind source.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[wire(optional, description = "Its page about the book. Only with the kind source.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AddedBookIdentifier {
    #[wire(description = "What names it, such as isbn or doi. Any other name is possible.")]
    pub kind: String,
    pub value: String,
    pub source: AddedBookDetailSource,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AddedBookDetail {
    pub field: String,
    #[wire(
        schema = r#"{"description": "A text, a number, a list of them, or null when a person said the book has none.", "anyOf": [{"type": ["string", "number", "array"], "items": {}}, {"type": "null"}]}"#
    )]
    pub value: serde_json::Value,
    pub source: AddedBookDetailSource,
    pub editable: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AddedBookDetailsLibrary {
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AddedBookDetails {
    #[wire(
        optional,
        description = "The connected library the book comes from, by its name on the Libraries page. Absent for an added book."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub library: Option<AddedBookDetailsLibrary>,
    pub identifiers: Vec<AddedBookIdentifier>,
    pub fields: Vec<AddedBookDetail>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AddedBookDetailInput {
    #[wire(
        schema = r#"{"description": "A text, a number, a list of texts for the authors, or null for none.", "anyOf": [{"type": ["string", "number", "array"], "items": {}}, {"type": "null"}]}"#
    )]
    pub value: serde_json::Value,
}

pub(in crate::types) fn include(registry: &mut Registry) {
    registry.include::<AddedBook>();
    registry.include::<AddedBookAudience>();
    registry.include::<AddedBookAudienceInput>();
    registry.include::<AddedBookFound>();
    registry.include::<AddedBookInput>();
    registry.include::<AddedBookLimits>();
    registry.include::<AddedBookReason>();
    registry.include::<AddedBookSeries>();
    registry.include::<AddedBookState>();
    registry.include::<AddedBooks>();
    registry.include::<AddedBookDetail>();
    registry.include::<AddedBookDetailInput>();
    registry.include::<AddedBookDetailsLibrary>();
    registry.include::<AddedBookDetailSource>();
    registry.include::<AddedBookDetailSourceKind>();
    registry.include::<AddedBookDetails>();
    registry.include::<AddedBookIdentifier>();
}
