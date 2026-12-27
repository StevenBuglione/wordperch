use std::collections::BTreeMap;

use crate::format::{Ask, ChoiceKind, How, Source};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Value {
    Text(String),
    Number(i64),
    Day(i64),
    YesNo(bool),
    Book(String),
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Reached {
    pub book: String,
    pub at: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Row {
    pub values: BTreeMap<String, Value>,
    pub reached: Vec<Reached>,
}

impl Row {
    pub fn get(&self, field: &str) -> Option<&Value> {
        self.values.get(field)
    }

    pub fn depends_on(&mut self, others: &[Reached]) {
        for other in others {
            match self.reached.iter_mut().find(|own| own.book == other.book) {
                Some(own) => own.at = own.at.max(other.at),
                None => self.reached.push(other.clone()),
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Only {
    pub field: String,
    pub how: How,
    pub value: Value,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wanted<'a> {
    pub source: &'a Source,
    pub book: Option<String>,
    pub chapter: Option<i64>,
    pub shelf: Option<String>,
    pub only: Vec<Only>,
}

pub trait Library {
    fn rows(&self, wanted: &Wanted<'_>) -> Vec<Row>;

    fn reach(&self, book: &str) -> u32;

    fn still_there(&self, choice: ChoiceKind, chosen: &Value) -> bool;
}

pub type Drafted = BTreeMap<String, String>;

pub trait Assistant {
    fn rows(&self, ask: &Ask, about: &[String]) -> Result<Vec<Drafted>, String>;

    fn carried(&self, ask: &Ask, rows: &[Drafted]) -> Result<Vec<bool>, String>;
}
