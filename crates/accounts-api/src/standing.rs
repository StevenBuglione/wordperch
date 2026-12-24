use wordperch_core::db::Db;
use wordperch_permissions_api::{Administration, Person};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Caller<'a> {
    App(&'a str),
    Tv(&'a str),
    Known(&'a str),
}

pub trait Standing<D: Db> {
    fn person(db: &D::Conn, caller: Caller<'_>, now: i64) -> Result<Option<Person>, D::Failure>;
    fn administration(
        db: &D::Conn,
        opened: Option<&str>,
        session: Option<&str>,
        now: i64,
    ) -> Result<Administration, D::Failure>;
}
