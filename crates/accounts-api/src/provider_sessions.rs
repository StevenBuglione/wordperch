use crate::oidc::Identity;
use crate::oidc::Logout;
use wordperch_core::db::Db;

#[derive(Debug, Clone)]
pub struct Due {
    pub id: String,
    pub subject: String,
    pub role: String,
    pub sealed: Vec<u8>,
}

#[derive(Clone, Copy)]
pub struct SignIn<'a> {
    pub id: &'a str,
    pub identity: &'a Identity,
    pub role: &'a str,
    pub principal: &'a str,
    pub token: &'a str,
    pub sealed: Option<&'a [u8]>,
}

impl std::fmt::Debug for SignIn<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SignIn").finish_non_exhaustive()
    }
}

pub trait ProviderSessions<D: Db> {
    fn record(db: &D::Tx<'_>, sign_in: SignIn<'_>, now: i64, confirmed_seconds: i64) -> Result<(), D::Failure>;
    fn logout(db: &D::Tx<'_>, logout: &Logout, now: i64) -> Result<usize, D::Failure>;
    fn due(
        db: &D::Tx<'_>,
        now: i64,
        check_seconds: i64,
        confirmed_seconds: i64,
        limit: i64,
    ) -> Result<Vec<Due>, D::Failure>;
    fn unrefreshable(db: &D::Tx<'_>, id: &str) -> Result<(), D::Failure>;
    fn rejected(db: &D::Tx<'_>, id: &str) -> Result<(), D::Failure>;
    fn confirmed(
        db: &D::Tx<'_>,
        id: &str,
        role: &str,
        sealed: Option<&[u8]>,
        now: i64,
        confirmed_seconds: i64,
    ) -> Result<(), D::Failure>;
}
