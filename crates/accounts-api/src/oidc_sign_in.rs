use wordperch_core::db::Db;

pub const PENDING_SECONDS: i64 = 10 * 60;

pub struct Pending {
    pub code_verifier: String,
    pub nonce: String,
    pub principal: Option<String>,
}

impl std::fmt::Debug for Pending {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Pending").finish_non_exhaustive()
    }
}

#[derive(Clone, Copy)]
pub struct Started<'a> {
    pub state: &'a str,
    pub binding: &'a str,
    pub code_verifier: &'a str,
    pub nonce: &'a str,
    pub principal: Option<&'a str>,
}

impl std::fmt::Debug for Started<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Started").finish_non_exhaustive()
    }
}

pub trait OidcSignIn<D: Db> {
    fn start(db: &D::Tx<'_>, started: Started<'_>, now: i64) -> Result<(), D::Failure>;
    fn take(db: &D::Tx<'_>, state: &str, binding: Option<&str>, now: i64) -> Result<Option<Pending>, D::Failure>;
}
