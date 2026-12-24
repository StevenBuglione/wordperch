use wordperch_core::db::Db;

pub const PENDING_SECONDS: i64 = 10 * 60;

#[derive(Debug)]
pub struct Pending {
    pub code_verifier: String,
    pub nonce: String,
    pub principal: Option<String>,
}

#[derive(Debug, Clone, Copy)]
pub struct Started<'a> {
    pub state: &'a str,
    pub binding: &'a str,
    pub code_verifier: &'a str,
    pub nonce: &'a str,
    pub principal: Option<&'a str>,
}

pub trait OidcSignIn<D: Db> {
    fn start(db: &D::Tx<'_>, started: Started<'_>, now: i64) -> Result<(), D::Failure>;
    fn take(db: &D::Tx<'_>, state: &str, binding: Option<&str>, now: i64) -> Result<Option<Pending>, D::Failure>;
}
