use wordperch_core::db::Db;
use wordperch_crypto::tokens::TURN_TOKEN_PREFIX;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentAccess {
    pub principal: String,
    pub token: String,
    pub allow_changes: bool,
    pub label: String,
    pub permitted: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Activity<'a> {
    pub tool: &'a str,
    pub book: Option<&'a str>,
    pub summary: &'a str,
    pub chars: i32,
}

pub fn shaped(secret: &str, prefix: &str) -> bool {
    secret.strip_prefix(prefix).is_some_and(|rest| {
        rest.len() == 43
            && rest
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    })
}

pub fn turn_shaped(secret: &str) -> bool {
    shaped(secret, TURN_TOKEN_PREFIX)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Holder {
    Gone,
    WithoutAi,
    Allowed,
}

pub trait Tokens<D: Db> {
    fn agent_bearer(header: &str) -> Option<&str>;
    fn turn_bearer(header: &str) -> Option<&str>;
    fn authenticate(
        db: &D::Conn,
        token: &str,
        now: i64,
        holder: impl FnOnce(&str) -> Result<Holder, D::Failure>,
    ) -> Result<Option<AgentAccess>, D::Failure>;
    fn log(db: &D::Conn, access: &AgentAccess, activity: Activity<'_>, now: i64) -> Result<(), D::Failure>;
    fn quoted(db: &D::Conn, token: &str, book: &str, since: i64) -> Result<i32, D::Failure>;
}
