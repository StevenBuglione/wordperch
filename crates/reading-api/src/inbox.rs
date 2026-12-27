use serde::Serialize;
use std::collections::HashSet;
use wordperch_core::db::Db;
use wordperch_core::language::Language;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub body: String,
    pub book_id: Option<String>,
    pub at: i64,
    pub unread: bool,
    pub waits_for: Option<i32>,
    pub device_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub helper_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Inbox {
    pub items: Vec<Item>,
    pub unread: usize,
}

pub type Visible<'a, E> = dyn FnMut(&[String]) -> Result<HashSet<String>, E> + 'a;

pub trait InboxCalls<D: Db> {
    fn inbox(
        db: &D::Conn,
        principal: &str,
        device: Option<&str>,
        language: Language,
        now: i64,
        visible: &mut Visible<'_, D::Failure>,
    ) -> Result<Inbox, D::Failure>;
}
