use wordperch_contract::types::NoteSource;

use crate::Place;

#[derive(Debug, Clone, PartialEq)]
pub struct Side {
    pub page: String,
    pub block: String,
    pub book: String,
    pub source: NoteSource,
    pub quote: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OtherLine {
    pub title: String,
    pub text: String,
    pub side: Side,
    pub places: Vec<Place>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Pair {
    pub here: Side,
    pub there: Side,
    pub why: String,
    pub places: Vec<Place>,
}
