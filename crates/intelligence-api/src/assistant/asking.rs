use crate::Hosts;
use crate::config::Config;
use crate::rules::scope::Scope;
use wordperch_core::db::Db;

pub trait AskingCalls<D: Db, I: Hosts<D>> {
    fn check_scope<C: Config<D>>(
        db: &D::Conn,
        reader: &str,
        book: &str,
        edition: &str,
        expected: &Scope,
        note: Option<&str>,
    ) -> Result<(), D::Failure>;
    fn record_ask<C: Config<D>>(
        db: &D::Conn,
        reader: &str,
        book: &str,
        question: &str,
        up_to: Option<i32>,
        now: i64,
    ) -> Result<(), D::Failure>;
}
