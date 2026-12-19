use wordperch_core::utf16;
use wordperch_core::thrown::{self, NO_MATCH};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::future::Future;
use std::collections::HashMap;
use crate::tasks::model::Origin;
use crate::tasks::model::Status;
use crate::tasks::model::TaskKind;
use crate::tasks::model::TaskProvider;

#[derive(Debug, Clone)]
pub struct Start {
    pub reader: Option<String>,
    pub id: String,
    pub kind: TaskKind,
    pub title: String,
    pub origin: Origin,
    pub book: Option<String>,
    pub book_title: Option<String>,
    pub provider: Option<TaskProvider>,
    pub thread: Option<String>,
    pub status: Status,
    pub cancellable: bool,
    pub message: Option<String>,
}

impl Start {
    pub fn new(reader: Option<String>, id: impl Into<String>, kind: TaskKind, title: impl Into<String>) -> Self {
        Self {
            reader,
            id: id.into(),
            kind,
            title: title.into(),
            origin: Origin::Reader,
            book: None,
            book_title: None,
            provider: None,
            thread: None,
            status: Status::Running,
            cancellable: true,
            message: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    pub thread: String,
    pub message: String,
}


pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}
