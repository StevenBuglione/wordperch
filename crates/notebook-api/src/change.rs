use serde::{Deserialize, Serialize};
use wordperch_contract::types::{
    NoteBlockInput, NoteOperation, NotePageChange, NotePageChangeOrigin, NotePageConflict,
};

#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Place {
    pub book: String,
    pub edition: String,
    pub section: i32,
    pub offset: i32,
}

impl Place {
    pub const fn spot(&self) -> (i32, i32) {
        (self.section, self.offset)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Draft {
    pub block: NoteBlockInput,
    pub places: Vec<Place>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NewPage {
    pub id: Option<String>,
    pub title: String,
    pub kind: Option<String>,
    pub book: Option<String>,
    pub layout: Option<String>,
    pub blocks: Vec<Draft>,
    pub places: Vec<Place>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Operation {
    pub operation: NoteOperation,
    pub places: Vec<Place>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PageEdit {
    pub page: String,
    pub revision: i64,
    pub operations: Vec<Operation>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub enum Step {
    Make(NewPage),
    Edit(PageEdit),
    Delete(String),
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Edits {
    pub operation: String,
    pub origin: NotePageChangeOrigin,
    pub summary: Option<String>,
    pub notice: Option<String>,
    pub steps: Vec<Step>,
}

impl Edits {
    pub fn by_hand(operation: String, step: Step) -> Self {
        Self {
            operation,
            origin: NotePageChangeOrigin::Reader,
            summary: None,
            notice: None,
            steps: vec![step],
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Applied {
    pub change: NotePageChange,
    pub repeated: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    Applied(Applied),
    Conflict(Box<NotePageConflict>),
}
