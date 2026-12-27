use std::collections::BTreeMap;

use serde_json::Value;
use wordperch_contract::types::{NoteScrap, NoteSource};

use crate::{Applied, Edits, KeptRule, OtherLine, Pair, Place, Wonder, Wonders};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Passage {
    pub chapter: Option<i64>,
    pub href: String,
    pub start: i64,
    pub end: i64,
    pub text: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reading {
    pub read: Vec<Passage>,
    pub unread: String,
    pub found: Vec<Vec<usize>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct KnownBlock {
    pub id: String,
    pub kind: String,
    pub text: String,
    pub by_reader: bool,
    pub fields: BTreeMap<String, Value>,
    pub sources: Vec<NoteSource>,
    pub links: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct KnownPage {
    pub id: String,
    pub title: String,
    pub kind: String,
    pub revision: i64,
    pub blocks: Vec<KnownBlock>,
    pub links: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OpenQuestion {
    pub page: String,
    pub revision: i64,
    pub block: KnownBlock,
    pub chapter: Option<i64>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum StorySoFar {
    Untold,
    Ours { page: KnownPage, block: KnownBlock },
    Theirs { page: KnownPage },
    OutOfReach,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Excerpt {
    pub chapter: Option<i64>,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Packet {
    pub operation: String,
    pub book: String,
    pub title: String,
    pub place: Place,
    pub about: Option<String>,
    pub scraps: Vec<NoteScrap>,
    pub pages: Vec<KnownPage>,
    pub story: StorySoFar,
    pub questions: Vec<OpenQuestion>,
    pub excerpts: Vec<Excerpt>,
    pub reading: Reading,
    pub rules: Vec<KeptRule>,
    pub layout: String,
    pub may_ask: bool,
    pub wonder: Wonder,
    pub elsewhere: Vec<OtherLine>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asking {
    pub instructions: String,
    pub prompt: String,
    pub schema: Value,
    pub extras: &'static [&'static str],
    pub budget: i64,
    pub passages: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Tidying {
    pub edits: Edits,
    pub considered: Vec<String>,
    pub about: String,
    pub asked: bool,
    pub dropped: Vec<&'static str>,
    pub clashes: Vec<(String, String)>,
    pub wonders: Wonders,
    pub pairs: Vec<Pair>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Tidied {
    Applied(Applied),
    Shown,
    Refused(&'static str),
}
