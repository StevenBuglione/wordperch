use super::{Due, Identity, Logout, Result, Transaction};
use wordperch_store::Sqlite;

impl wordperch_accounts_api::provider_sessions::ProviderSessions<Sqlite> for crate::Accounts {
    #[inline]
    fn record(
        db: &Transaction<'_>,
        id: &str,
        identity: &Identity,
        role: &str,
        principal: Option<&str>,
        reader_token: Option<&str>,
        owner_token: Option<&str>,
        sealed: Option<&[u8]>,
        now: i64,
        confirmed_seconds: i64,
    ) -> Result<()> {
        super::record(
            db,
            id,
            identity,
            role,
            principal,
            reader_token,
            owner_token,
            sealed,
            now,
            confirmed_seconds,
        )
    }

    #[inline]
    fn logout(db: &Transaction<'_>, logout: &Logout, now: i64) -> Result<usize> {
        super::logout(db, logout, now)
    }

    #[inline]
    fn due(db: &Transaction<'_>, now: i64, check_seconds: i64, confirmed_seconds: i64, limit: i64) -> Result<Vec<Due>> {
        super::due(db, now, check_seconds, confirmed_seconds, limit)
    }

    #[inline]
    fn unrefreshable(db: &Transaction<'_>, id: &str) -> Result<()> {
        super::unrefreshable(db, id)
    }

    #[inline]
    fn rejected(db: &Transaction<'_>, id: &str) -> Result<()> {
        super::rejected(db, id)
    }

    #[inline]
    fn confirmed(
        db: &Transaction<'_>,
        id: &str,
        role: &str,
        sealed: Option<&[u8]>,
        now: i64,
        confirmed_seconds: i64,
    ) -> Result<()> {
        super::confirmed(db, id, role, sealed, now, confirmed_seconds)
    }
}
