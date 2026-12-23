use super::{
    Access, Approval, Connection, Decision, Ended, NewAdmin, NewAdminRequest, Opened, Proof, Result, Store,
    Transaction, Trusted, Waiting,
};
use wordperch_accounts_api::passkeys::Confirmed;
use wordperch_permissions_api::Role;
use wordperch_store::Sqlite;

impl wordperch_accounts_api::admin_trust::AdminTrust<Sqlite> for crate::Accounts {
    #[inline]
    fn access(db: &Connection, token: Option<&str>, now: i64) -> Result<Access> {
        super::access(db, token, now)
    }

    #[inline]
    fn account(db: &Connection) -> Result<Option<String>> {
        super::account(db)
    }

    #[inline]
    fn linked_accounts(db: &Connection) -> Result<Vec<String>> {
        super::linked_accounts(db)
    }

    #[inline]
    fn link(
        tx: &Transaction<'_>,
        owner: Option<&str>,
        token: Option<&str>,
        confirmed: &Confirmed,
        with_secret: bool,
        now: i64,
    ) -> Result<Option<String>> {
        super::link(tx, owner, token, confirmed, with_secret, now)
    }

    #[inline]
    fn confirm_password(store: &Store, token: Option<&str>, password: &str, now: i64) -> Result<Confirmed> {
        super::confirm_password(store, token, password, now)
    }

    #[inline]
    fn redeemer(db: &Connection, token: Option<&str>, now: i64) -> Result<Option<Confirmed>> {
        super::redeemer(db, token, now)
    }

    #[inline]
    fn begin(store: &Store, request: NewAdminRequest<'_>, now: i64) -> Result<NewAdmin> {
        super::begin(store, request, now)
    }

    #[inline]
    fn change_role(tx: &Transaction<'_>, principal: &str, role: Role, now: i64) -> Result<()> {
        super::change_role(tx, principal, role, now)
    }

    #[inline]
    fn may_leave(db: &Connection, principal: &str) -> Result<()> {
        super::may_leave(db, principal)
    }

    #[inline]
    fn step_down(tx: &Transaction<'_>, token: Option<&str>, by_code: bool, now: i64) -> Result<()> {
        super::step_down(tx, token, by_code, now)
    }

    #[inline]
    fn open(store: &Store, token: Option<&str>, proof: Proof<'_>, new_secret: bool, now: i64) -> Result<Opened> {
        super::open(store, token, proof, new_secret, now)
    }

    #[inline]
    fn ask(tx: &Transaction<'_>, token: Option<&str>, now: i64) -> Result<Approval> {
        super::ask(tx, token, now)
    }

    #[inline]
    fn waiting(db: &Connection, token: Option<&str>, now: i64) -> Result<Vec<Waiting>> {
        super::waiting(db, token, now)
    }

    #[inline]
    fn approvers(db: &Connection, now: i64) -> Result<Vec<(String, [u8; 32])>> {
        super::approvers(db, now)
    }

    #[inline]
    fn decide(store: &Store, token: Option<&str>, id: &str, decision: Decision<'_>, now: i64) -> Result<Option<Ended>> {
        super::decide(store, token, id, decision, now)
    }

    #[inline]
    fn finish(
        tx: &Transaction<'_>,
        token: Option<&str>,
        id: &str,
        with_secret: bool,
        now: i64,
    ) -> Result<Option<String>> {
        super::finish(tx, token, id, with_secret, now)
    }

    #[inline]
    fn trusted(db: &Connection, token: Option<&str>, now: i64) -> Result<Vec<Trusted>> {
        super::trusted(db, token, now)
    }

    #[inline]
    fn distrust(tx: &Transaction<'_>, token: Option<&str>, id: &str, now: i64) -> Result<()> {
        super::distrust(tx, token, id, now)
    }
}
