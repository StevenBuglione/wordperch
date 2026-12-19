use super::{Candidate, Code, Connection, Device, Result, Transaction};
use wordperch_store::Sqlite;

impl wordperch_accounts_api::display::Display<Sqlite> for crate::Accounts {
    #[inline]
    fn device_principal(db: &Connection, verifier: &[u8], now: i64) -> Result<Option<String>> {
        super::device_principal(db, verifier, now)
    }

    #[inline]
    fn device_for(db: &Connection, verifier: &[u8]) -> Result<Option<String>> {
        super::device_for(db, verifier)
    }

    #[inline]
    fn device_name(db: &Connection, id: &str) -> Result<Option<String>> {
        super::device_name(db, id)
    }

    #[inline]
    fn create(db: &Transaction<'_>, name: &str, now: i64) -> Result<Code> {
        super::create(db, name, now)
    }

    #[inline]
    fn inspect(db: &Connection, code: &str, now: i64) -> Result<Candidate> {
        super::inspect(db, code, now)
    }

    #[inline]
    fn approve(db: &Transaction<'_>, user: &str, id: &str, code: &str, now: i64) -> Result<()> {
        super::approve(db, user, id, code, now)
    }

    #[inline]
    fn record_provider_sign_in(db: &Transaction<'_>, reader_token: &str, pairing: &str) -> Result<()> {
        super::record_provider_sign_in(db, reader_token, pairing)
    }

    #[inline]
    fn redeem(db: &Transaction<'_>, id: &str, proof: &str, now: i64) -> Result<(Device, String)> {
        super::redeem(db, id, proof, now)
    }

    #[inline]
    fn cancel(db: &Transaction<'_>, id: &str, proof: &str) -> Result<()> {
        super::cancel(db, id, proof)
    }

    #[inline]
    fn list(db: &Connection, user: &str, now: i64) -> Result<Vec<Device>> {
        super::list(db, user, now)
    }

    #[inline]
    fn revoke(db: &Transaction<'_>, user: &str, id: &str) -> Result<()> {
        super::revoke(db, user, id)
    }

    #[inline]
    fn current(db: &Connection, token: &str, now: i64) -> Result<Device> {
        super::current(db, token, now)
    }

    #[inline]
    fn sign_out(db: &Transaction<'_>, token: &str) -> Result<()> {
        super::sign_out(db, token)
    }
}
