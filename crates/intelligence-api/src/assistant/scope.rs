use std::collections::BTreeMap;

use crate::Hosts;
use crate::config::Config;
use crate::rules::ask::{SourceRequest, StudySource};
use crate::rules::recap::RecapScopes;
use crate::rules::scope::Scope;
use wordperch_core::db::Db;

pub trait ScopeCalls<D: Db, I: Hosts<D>> {
    fn behind<C: Config<D>>(db: &D::Conn, principal: &str, book: &str) -> Result<bool, D::Failure>;
    fn read_scope<C: Config<D>>(db: &D::Conn, principal: &str, edition: &str, book: &str) -> Result<Scope, D::Failure>;
    fn sources<C: Config<D>>(
        db: &D::Conn,
        edition: &str,
        scope: &Scope,
        request: &SourceRequest,
    ) -> Result<Vec<StudySource>, D::Failure>;
    fn unread(db: &D::Conn, edition: &str, read: &BTreeMap<String, i32>) -> Result<String, D::Failure>;
    fn last_printed<C: Config<D>>(db: &D::Conn, edition: &str) -> Result<Option<i32>, D::Failure>;
    fn chapters<C: Config<D>>(db: &D::Conn, edition: &str) -> Result<i32, D::Failure>;
    fn recap<C: Config<D>>(db: &D::Conn, principal: &str, book: &str) -> Result<RecapScopes, D::Failure>;
}
