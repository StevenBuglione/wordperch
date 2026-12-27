pub mod told;

use wordperch_core::db::Db;

use self::told::Told;

pub const SEEN: &str = "inbox.seenAt";
pub const ACCOUNT: &str = "account";
pub const TITLE_UNITS: usize = 200;
pub const BODY_UNITS: usize = 4000;
pub const ACCOUNT_NEW_SECONDS: i64 = 30 * 86_400;

#[must_use]
pub fn seen_on(device: &str) -> String {
    format!("{SEEN}:{device}")
}

#[derive(Debug, Clone, Copy)]
pub struct Post<'a> {
    pub principal: &'a str,
    pub kind: &'a str,
    pub title: &'a str,
    pub body: &'a str,
    pub told: Option<&'a Told>,
    pub source: &'a str,
    pub book: Option<&'a str>,
    pub spoiler_chapter: Option<i32>,
}

pub trait Inbox<D: Db> {
    fn post(db: &D::Conn, item: &Post<'_>, now: i64) -> Result<(), D::Failure>;
    fn seen(db: &D::Conn, principal: &str, device: Option<&str>, now: i64) -> Result<(), D::Error>;
}
