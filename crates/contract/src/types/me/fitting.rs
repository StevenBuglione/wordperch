use crate::wire::{Registry, Wire};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[serde(rename_all = "snake_case")]
pub enum AddedBookAbout {
    Book,
    Series,
    Author,
    Record,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[serde(rename_all = "snake_case")]
pub enum AddedBookWhy {
    Identifier,
    Name,
    Author,
    Number,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[serde(rename_all = "snake_case")]
pub enum AddedBookChangeKind {
    Author,
    Series,
    Edition,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AddedBookPlace {
    #[wire(description = "The series to open.")]
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AddedBookOf {
    #[wire(description = "The book to open. The added one has this id now too.")]
    pub id: String,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AddedBookChange {
    #[wire(description = "What was changed. Only an author can come more than once.")]
    pub kind: AddedBookChangeKind,
    #[wire(optional, description = "The name as the file has it. Only with the kind author.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    #[wire(
        optional,
        description = "The name as the library writes it. Only with the kind author."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    #[wire(optional, description = "The series it was added to. Only with the kind series.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub series: Option<AddedBookPlace>,
    #[wire(optional, description = "The book's place in the series. Only with the kind series.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<f64>,
    #[wire(
        optional,
        description = "The book this is another file of. Only with the kind edition."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub of: Option<AddedBookOf>,
    #[wire(
        optional,
        description = "The connected library it was found in. Left out for WordPerch's own."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub library: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AddedBookFitted {
    #[wire(description = "Exactly what undo takes back.")]
    pub changes: Vec<AddedBookChange>,
    #[wire(
        description = "Whole numbers the series lacks between its first and its last book, as this person sees it."
    )]
    pub missing: Vec<i64>,
    #[wire(description = "Numbers that two different books of the series have.")]
    pub double: Vec<f64>,
    #[wire(description = "Whether it can be taken back.")]
    pub undo: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AddedBookCandidate {
    pub id: String,
    #[wire(description = "A title, a series or a person, after what the question is about.")]
    pub name: String,
    pub authors: Vec<String>,
    #[wire(
        optional,
        description = "How many books it has. Left out when the question is about a book."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub books: Option<i64>,
    #[wire(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<f64>,
    #[wire(optional, description = "The id of a book whose cover can stand for it.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover: Option<String>,
    #[wire(
        optional,
        description = "The connected library it is in. Left out for WordPerch's own."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub library: Option<String>,
    #[wire(
        optional,
        description = "The outside source that has it, as people know it. Only when the question is about a record."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[wire(optional, description = "When it came out: a year or a date. Only with a source.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub published: Option<String>,
    pub why: Vec<AddedBookWhy>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AddedBookQuestion {
    pub id: String,
    pub about: AddedBookAbout,
    #[wire(description = "What the file says: its title, its series or its author. With record, its title.")]
    pub subject: String,
    #[wire(description = "One to four, the best first. None of them is always a possible answer too.")]
    pub candidates: Vec<AddedBookCandidate>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AddedBookAnswer {
    pub question: String,
    #[wire(
        optional,
        description = "One of the candidates. Without it and without chosen, none of them: the question is closed for good."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub candidate: Option<String>,
    #[wire(
        optional,
        description = "Something the person found by searching: the ordinary id of a book, a series or an author, whichever the question is about."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chosen: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SharedBook {
    #[wire(description = "The title that goes away for everyone when the book is removed.")]
    pub title: String,
    #[wire(
        optional,
        description = "Who added and shared it. Left out when their profile is gone."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    pub added_at: i64,
    #[wire(description = "Whether the book stays in WordPerch because another library has it too.")]
    pub stays: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[serde(rename_all = "snake_case")]
pub enum AddedBookIdentity {
    Looking,
    Certain,
    Asking,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[serde(rename_all = "snake_case")]
#[wire(
    description = "kept_from_ai: the person asking keeps this book private from AI. unavailable: it can't be looked up for another reason."
)]
pub enum AddedBookNotLookedUp {
    KeptFromAi,
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AddedBookLookup {
    #[wire(description = "Whether the outside sources know which book this is.")]
    pub identity: AddedBookIdentity,
    #[wire(description = "Whether sources are still being asked for more about a book that is known.")]
    pub filling: bool,
    #[wire(
        optional,
        description = "The sources that could not answer about this book, as people know them. They are asked again later. Absent when every source answered."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub silent: Option<Vec<String>>,
    #[wire(
        optional,
        description = "True when no source answered at all, so that nothing is known about whether there is more to find."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nobody_answered: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AddedBookSearch {
    #[wire(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[wire(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    #[wire(optional, description = "With it, only the number is looked for.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub isbn: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AddedBookSearched {
    #[wire(description = "What to answer with, together with a candidate. Another search takes its place.")]
    pub question: String,
    pub candidates: Vec<AddedBookCandidate>,
    #[wire(description = "The sources that could not answer now, as people know them.")]
    pub silent: Vec<String>,
}

pub(in crate::types) fn include(registry: &mut Registry) {
    registry.include::<AddedBookAbout>();
    registry.include::<AddedBookAnswer>();
    registry.include::<AddedBookCandidate>();
    registry.include::<AddedBookChange>();
    registry.include::<AddedBookChangeKind>();
    registry.include::<AddedBookFitted>();
    registry.include::<AddedBookIdentity>();
    registry.include::<AddedBookLookup>();
    registry.include::<AddedBookNotLookedUp>();
    registry.include::<AddedBookOf>();
    registry.include::<AddedBookPlace>();
    registry.include::<AddedBookQuestion>();
    registry.include::<AddedBookSearch>();
    registry.include::<AddedBookSearched>();
    registry.include::<AddedBookWhy>();
    registry.include::<SharedBook>();
}
