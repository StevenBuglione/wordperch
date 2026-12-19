use crate::oidc::Identity;
use wordperch_core::db::Db;

pub const PENDING_SECONDS: i64 = 10 * 60;

#[derive(Debug)]
pub struct Pending {
    pub code_verifier: String,
    pub nonce: String,
    pub principal: Option<String>,
}

pub trait OidcSignIn<D: Db> {
    #[expect(clippy::too_many_arguments, reason = "the pending sign-in's columns")]
    fn start(
        db: &D::Tx<'_>,
        state: &str,
        binding: &str,
        code_verifier: &str,
        nonce: &str,
        principal: Option<&str>,
        now: i64,
    ) -> Result<(), D::Failure>;
    fn take(db: &D::Tx<'_>, state: &str, binding: Option<&str>, now: i64) -> Result<Option<Pending>, D::Failure>;
    fn link(db: &D::Tx<'_>, principal: &str, identity: &Identity, role: &str, now: i64) -> Result<bool, D::Failure>;
    fn reader_for(db: &D::Tx<'_>, identity: &Identity, role: &str, now: i64) -> Result<Option<String>, D::Failure>;
    fn reader_session(db: &D::Tx<'_>, principal: &str, now: i64) -> Result<String, D::Failure>;
    fn owner_session(db: &D::Tx<'_>, now: i64) -> Result<Option<String>, D::Failure>;
    fn link_of(db: &D::Conn, principal: &str, issuer: &str) -> Result<Option<(i64, Option<i64>)>, D::Failure>;
    fn unlink(db: &D::Tx<'_>, principal: &str) -> Result<(), D::Failure>;
}
