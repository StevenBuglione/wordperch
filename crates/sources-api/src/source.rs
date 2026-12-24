use std::fmt::Debug;
use std::pin::Pin;

use crate::records::{BookRecord, PersonRecord, Question};

pub const MOST_CANDIDATES: usize = 10;
pub const LARGEST_PICTURE: usize = 10 * 1024 * 1024;

pub type Pending<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct About {
    pub reads: Vec<String>,
    pub finds: bool,
    pub supplies: Vec<String>,
    pub languages: Vec<String>,
}

impl About {
    pub fn supplies(&self, field: &str) -> bool {
        self.supplies.iter().any(|one| one == field)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Introduction {
    pub id: String,
    pub name: String,
    pub version: String,
    pub people: Option<About>,
    pub books: Option<About>,
    pub per_day: Option<u32>,
    pub asks: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Answer<R> {
    Found(R),
    Nothing,
    Busy { wait_seconds: u32 },
    Failed(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Answered<R> {
    pub answer: Answer<R>,
    pub requests: u32,
}

pub trait Source: Debug + Send + Sync {
    fn introduction(&self) -> &Introduction;
    fn people<'a>(&'a self, question: &'a Question, allowance: u32) -> Pending<'a, Answered<Vec<PersonRecord>>>;
    fn books<'a>(&'a self, question: &'a Question, allowance: u32) -> Pending<'a, Answered<Vec<BookRecord>>>;
    fn picture<'a>(&'a self, address: &'a str, allowance: u32) -> Pending<'a, Answered<Vec<u8>>>;
}
