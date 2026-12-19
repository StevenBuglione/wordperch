use std::fmt::Debug;

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Caller {
    Owner,
    Reader(String),
    Plugin,
}

impl Caller {
    pub fn storage_prefix(&self) -> Option<String> {
        match self {
            Self::Owner => Some("reader/owner/".into()),
            Self::Reader(id) => Some(format!("reader/{id}/")),
            Self::Plugin => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookFacts {
    pub id: String,
    pub title: String,
    pub authors: Vec<String>,
}

pub trait Library: Send + Sync + Debug {
    fn book(&self, caller: &Caller, id: &str) -> Option<BookFacts>;
}
