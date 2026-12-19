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

pub trait ProviderSessions<D: Db> {
    #[expect(clippy::too_many_arguments, reason = "the sign-in's columns")]
    fn record(
        db: &D::Tx<'_>,
        id: &str,
        identity: &Identity,
        role: &str,
        principal: Option<&str>,
        reader_token: Option<&str>,
        owner_token: Option<&str>,
        sealed: Option<&[u8]>,
        now: i64,
        confirmed_seconds: i64,
    ) -> Result<(), D::Failure>;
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
