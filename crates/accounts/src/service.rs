use wordperch_store::Sqlite;

impl wordperch_accounts_api::Common<Sqlite> for crate::Accounts {
    #[inline]
    fn token_shaped(token: &str) -> bool {
        super::token_shaped(token)
    }
}
