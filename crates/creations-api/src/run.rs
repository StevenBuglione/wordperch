use std::collections::BTreeMap;

use crate::format::{ChoiceKind, Creation};
use crate::library::{Row, Value};

pub type Kept = BTreeMap<String, Vec<Row>>;

#[derive(Debug, Clone, Default)]
pub struct Pressed {
    pub row: Option<Row>,
    pub typed: BTreeMap<String, String>,
}

#[derive(Debug, Clone)]
pub enum Because {
    Time,
    Event(Row),
    Press(Pressed),
    Looking,
}

#[derive(Debug)]
pub struct Asked<'a> {
    pub today: i64,
    pub language: Language,
    pub chosen: &'a BTreeMap<String, Value>,
    pub kept: &'a Kept,
    pub because: Because,
    pub open_book: Option<String>,
    pub screen: Screen,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Own,
    SharedTv { agreed: bool },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    Put { list: String, row: Row },
    Set { list: String, before: Row, after: Row },
    Message { text: String, book: Option<String> },
    Join { keep: String, books: Vec<String> },
    Shelve { shelf: String, book: String },
    Write { book: String, lines: usize },
    Send { to: String, text: String },
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ran {
    pub changes: Vec<Change>,
    pub fits: usize,
    pub others: Vec<Row>,
    pub asked: usize,
    pub refused: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stopped {
    NoSuchPart(String),
    ChooseAgain(String),
    WouldAsk { letters: usize },
    AssistantFailed(String),
    TooMuch(String),
}

#[derive(Debug, Default)]
pub struct Before {
    pub rows: Vec<Swapped>,
}

#[derive(Debug, Clone)]
pub struct Swapped {
    pub list: String,
    pub before: Option<Row>,
    pub after: Option<Row>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Shown {
    Book {
        book: String,
        note: Option<String>,
        buttons: Vec<String>,
    },
    Person {
        name: String,
        line: String,
        aside: Option<String>,
        words: Option<String>,
    },
    Quote {
        text: String,
        book: Option<String>,
    },
    Row {
        label: String,
        value: String,
    },
    Card {
        front: String,
        back: String,
        quote: Option<String>,
        buttons: Vec<String>,
    },
    Covers {
        books: Vec<String>,
        numbered: bool,
    },
    Path(Vec<(String, String)>),
    Section {
        title: String,
        parts: Vec<Shown>,
    },
    Button(String),
    Form {
        press: String,
        fields: Vec<String>,
    },
    Empty(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    English,
    Spanish,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Said {
    pub words: String,
    pub change: Option<String>,
}

pub type Sentence = Vec<Said>;

#[derive(Debug, Clone, Copy)]
pub enum Around<'a> {
    Day { day: i64, today: i64 },
    Moment { day: i64, today: i64, minute: u16 },
    Length(i64),
    OneOf(usize),
    First(&'a Creation),
    Before(&'a Creation),
    May(&'a Creation),
    Waits(&'a Creation),
    Found,
    Stopped,
    Unread,
    Dated(i64),
    Added { helper: &'a str, book: &'a str },
    PageGone,
    PageFull,
    Unwritten,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pickable {
    pub value: String,
    pub words: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Turns {
    One(Vec<Pickable>),
    Clock,
    Own(ChoiceKind),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Turn {
    pub title: String,
    pub now: String,
    pub optional: bool,
    pub turns: Turns,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Plain {
    pub rules: Vec<Sentence>,
    pub shows: Vec<Sentence>,
    pub keeps: Vec<Sentence>,
    pub assistant: Option<Sentence>,
}
