use super::{
    Aead, Change, Checked, Connection, Environment, GroupPermission, OidcSettings, Result, Setup, Transaction,
};
use wordperch_store::Sqlite;

impl wordperch_accounts_api::identity::Identity<Sqlite> for crate::Accounts {
    #[inline]
    fn provider(db: &Connection, env: &Environment, key: Option<&Aead>) -> Result<Option<OidcSettings>> {
        super::provider(db, env, key)
    }

    #[inline]
    fn password_sign_in(db: &Connection, env: &Environment, key: Option<&Aead>) -> Result<bool> {
        super::password_sign_in(db, env, key)
    }

    #[inline]
    fn groups_valid(groups: &[GroupPermission]) -> bool {
        super::groups_valid(groups)
    }

    #[inline]
    fn replace_groups(db: &Transaction<'_>, groups: &[GroupPermission], now: i64) -> Result<()> {
        super::replace_groups(db, groups, now)
    }

    #[inline]
    fn apply_groups(db: &Transaction<'_>, principal: &str, groups: &[String], now: i64) -> Result<()> {
        super::apply_groups(db, principal, groups, now)
    }

    #[inline]
    fn setup(db: &Connection, env: &Environment, key: Option<&Aead>) -> Result<Setup> {
        super::setup(db, env, key)
    }

    #[inline]
    fn check(
        db: &Connection,
        env: &Environment,
        key: Option<&Aead>,
        change: Change,
    ) -> Result<std::result::Result<Checked, &'static str>> {
        super::check(db, env, key, change)
    }

    #[inline]
    fn save(db: &Transaction<'_>, checked: &Checked, sealed: Option<&[u8]>, now: i64) -> Result<()> {
        super::save(db, checked, sealed, now)
    }

    #[inline]
    fn remove(db: &Transaction<'_>, env: &Environment) -> Result<std::result::Result<(), &'static str>> {
        super::remove(db, env)
    }

    #[inline]
    fn set_password_sign_in(
        db: &Transaction<'_>,
        env: &Environment,
        key: Option<&Aead>,
        on: bool,
    ) -> Result<std::result::Result<(), &'static str>> {
        super::set_password_sign_in(db, env, key, on)
    }

    #[inline]
    fn normal_email(raw: &str) -> Option<String> {
        super::normal_email(raw)
    }
}
