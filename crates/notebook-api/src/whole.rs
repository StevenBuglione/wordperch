use wordperch_contract::types::NoteScrap;

use crate::{Excerpt, KeptRule, KnownBlock, KnownPage, Place, Reading};

#[derive(Debug, Clone, PartialEq)]
pub struct KeptNote {
    pub page: String,
    pub title: String,
    pub kind: String,
    pub chapter: Option<i64>,
    pub block: KnownBlock,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ElsewhereNote {
    pub book: String,
    pub title: String,
    pub place: Place,
    pub note: KeptNote,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Whole {
    pub operation: String,
    pub book: String,
    pub title: String,
    pub place: Place,
    pub about: Option<String>,
    pub kept: usize,
    pub scraps: Vec<NoteScrap>,
    pub notes: Vec<KeptNote>,
    pub elsewhere: Vec<ElsewhereNote>,
    pub excerpts: Vec<Excerpt>,
    pub reading: Reading,
    pub page: Option<KnownPage>,
    pub taken_out: Vec<String>,
    pub rules: Vec<KeptRule>,
}
