use wordperch_core::db::Db;

pub const SEEN: &str = "inbox.seenAt";

#[derive(Debug, Clone, Copy)]
pub struct Post<'a> {
    pub principal: &'a str,
    pub kind: &'a str,
    pub title: &'a str,
    pub body: &'a str,
    pub source: &'a str,
    pub book: Option<&'a str>,
    pub spoiler_chapter: Option<i32>,
}

pub trait Inbox<D: Db> {
    fn post(db: &D::Conn, item: &Post<'_>, now: i64) -> Result<(), D::Failure>;
    fn seen(db: &D::Conn, principal: &str, now: i64) -> Result<(), D::Error>;
}
