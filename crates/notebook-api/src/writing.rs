use serde_json::Value;
use wordperch_contract::types::NotePageChangeOrigin;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineKind {
    Text,
    Heading,
    List,
    Numbered,
    Todo,
    Callout,
    Question,
    Quote,
    Picture,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub kind: LineKind,
    pub text: String,
    pub links: Vec<String>,
    pub picture: Option<Value>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Beside {
    Start,
    End,
    After(String),
    Before(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Tweak {
    Add {
        line: Line,
        beside: Beside,
    },
    Reword {
        block: String,
        text: String,
        kind: Option<LineKind>,
    },
    Move {
        block: String,
        beside: Beside,
    },
    Remove {
        block: String,
    },
    Title(String),
    Link {
        block: Option<String>,
        to: String,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum Wish {
    Make {
        title: String,
        kind: Option<String>,
        book: Option<String>,
        lines: Vec<Line>,
    },
    Change {
        page: String,
        revision: i64,
        tweaks: Vec<Tweak>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Writing {
    pub operation: String,
    pub origin: NotePageChangeOrigin,
    pub heard: Vec<String>,
    pub books: Vec<String>,
    pub wish: Wish,
}
