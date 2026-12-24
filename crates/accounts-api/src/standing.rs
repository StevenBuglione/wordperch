use wordperch_core::db::Db;
use wordperch_permissions_api::{Administration, Person};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Caller<'a> {
    App(&'a str),
    Tv(&'a str),
    Known(&'a str),
}

impl std::fmt::Debug for Caller<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::App(_) => f.write_str("App"),
            Self::Tv(_) => f.write_str("Tv"),
            Self::Known(id) => f.debug_tuple("Known").field(id).finish(),
        }
    }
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
