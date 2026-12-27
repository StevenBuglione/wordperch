use super::{Candidate, Code, Connection, Device, Lending, Lent, Result, Transaction, Turn, Wishes};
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
    fn approve(db: &Transaction<'_>, user: &str, id: &str, code: &str, wishes: Wishes, now: i64) -> Result<()> {
        super::approve(db, user, id, code, wishes, now)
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
    fn take(db: &Transaction<'_>, token: &str, now: i64) -> Result<Turn> {
        super::take(db, token, now)
    }

    #[inline]
    fn leave(db: &Transaction<'_>, token: &str) -> Result<Option<(String, String)>> {
        super::leave(db, token)
    }

    #[inline]
    fn answer(db: &Transaction<'_>, user: &str, id: &str, now: i64) -> Result<()> {
        super::answer(db, user, id, now)
    }

    #[inline]
    fn ask_first(db: &Transaction<'_>, user: &str, id: &str, first: bool, showing: bool, now: i64) -> Result<()> {
        super::ask_first(db, user, id, first, showing, now)
    }

    #[inline]
    fn asking_first(db: &Connection, user: &str) -> Result<Vec<String>> {
        super::asking_first(db, user)
    }

    #[inline]
    fn lend_ai(db: &Transaction<'_>, user: &str, id: &str, wish: Lending, now: i64) -> Result<Lent> {
        super::lend_ai(db, user, id, wish, now)
    }

    #[inline]
    fn lends_ai(db: &Connection, id: &str) -> Result<Option<Lent>> {
        super::lends_ai(db, id)
    }

    #[inline]
    fn lending_ai(db: &Connection, user: &str) -> Result<Vec<(String, Lent)>> {
        super::lending_ai(db, user)
    }

    #[inline]
    fn pays_by_use(db: &Connection, user: &str) -> Result<bool> {
        super::pays_by_use(db, user)
    }

    #[inline]
    fn sign_out(db: &Transaction<'_>, token: &str) -> Result<()> {
        super::sign_out(db, token)
    }
}
