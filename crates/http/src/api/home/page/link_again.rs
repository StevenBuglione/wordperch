use rusqlite::Connection;
use wordperch_accounts_api::reader::Grant;
use wordperch_accounts_api::upstream::Upstream as _;
use wordperch_library_api::members::Members as _;

use crate::Services;

pub(super) fn libraries<S: Services>(db: &Connection, grant: &Grant, now: i64) -> wordperch_store::Result<Vec<String>> {
    if grant.key {
        return Ok(Vec::new());
    }
    let refused = S::AccountsUpstream::refused_links(db, &grant.id, now)?;
    if refused.is_empty() {
        return Ok(Vec::new());
    }
    Ok(S::LibraryMembers::names(db)?
        .into_iter()
        .filter(|(connection, _)| refused.contains(connection))
        .map(|(_, name)| name)
        .collect())
}
