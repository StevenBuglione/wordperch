use std::collections::BTreeMap;

use crate::rules::ask::{SourceRequest, StudySource};
use crate::rules::recap::RecapScopes;
use crate::rules::scope::Scope;
use rusqlite::Connection;
use wordperch_store::Result;

impl wordperch_intelligence_api::assistant::scope::ScopeCalls<wordperch_store::Sqlite, crate::Intelligence>
    for crate::Intelligence
{
    #[inline]
    fn behind<C: wordperch_intelligence_api::config::Config<wordperch_store::Sqlite>>(
        db: &Connection,
        principal: &str,
        book: &str,
    ) -> Result<bool> {
        crate::assistant::behind::<C>(db, principal, book)
    }
    #[inline]
    fn read_scope<C: wordperch_intelligence_api::config::Config<wordperch_store::Sqlite>>(
        db: &Connection,
        principal: &str,
        edition: &str,
        book: &str,
    ) -> Result<Scope> {
        crate::assistant::read_scope::<C>(db, principal, edition, book)
    }
    #[inline]
    fn sources<C: wordperch_intelligence_api::config::Config<wordperch_store::Sqlite>>(
        db: &Connection,
        edition: &str,
        scope: &Scope,
        request: &SourceRequest,
    ) -> Result<Vec<StudySource>> {
        crate::assistant::sources::<C>(db, edition, scope, request)
    }
    #[inline]
    fn unread(db: &Connection, edition: &str, read: &BTreeMap<String, i32>) -> Result<String> {
        crate::assistant::unread(db, edition, read)
    }
    #[inline]
    fn last_printed<C: wordperch_intelligence_api::config::Config<wordperch_store::Sqlite>>(
        db: &Connection,
        edition: &str,
    ) -> Result<Option<i32>> {
        crate::assistant::last_printed::<C>(db, edition)
    }
    #[inline]
    fn chapters<C: wordperch_intelligence_api::config::Config<wordperch_store::Sqlite>>(
        db: &Connection,
        edition: &str,
    ) -> Result<i32> {
        crate::assistant::chapters::<C>(db, edition)
    }
    #[inline]
    fn recap<C: wordperch_intelligence_api::config::Config<wordperch_store::Sqlite>>(
        db: &Connection,
        principal: &str,
        book: &str,
    ) -> Result<RecapScopes> {
        crate::assistant::recap::<C>(db, principal, book)
    }
}
