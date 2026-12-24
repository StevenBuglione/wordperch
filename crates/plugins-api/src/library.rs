use std::fmt::Debug;

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Caller {
    ServerCode,
    Person { id: String, administers: bool },
    Plugin,
}

impl Caller {
    pub fn person(id: impl Into<String>) -> Self {
        Self::Person {
            id: id.into(),
            administers: false,
        }
    }

    pub fn administrator(id: impl Into<String>) -> Self {
        Self::Person {
            id: id.into(),
            administers: true,
        }
    }

    pub fn storage_prefix(&self) -> Option<String> {
        match self {
            Self::ServerCode => Some("reader/owner/".into()),
            Self::Person { id, .. } => Some(format!("reader/{id}/")),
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
