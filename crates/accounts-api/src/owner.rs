use wordperch_core::db::Db;

pub const SESSION_SECONDS: i64 = 8 * 60 * 60;

#[derive(Debug, PartialEq, Eq)]
pub enum Claim {
    Success(String),
    Invalid,
    Unavailable,
    RateLimited,
}

pub trait Owner<D: Db> {
    fn name(db: &D::Conn) -> Result<Option<String>, D::Failure>;
    fn for_session(db: &D::Conn, token: Option<&str>, now: i64) -> Result<Option<String>, D::Failure>;
    fn claim(db: &D::Tx<'_>, token: &str, name: &str, now: i64) -> Result<Claim, D::Failure>;
}
