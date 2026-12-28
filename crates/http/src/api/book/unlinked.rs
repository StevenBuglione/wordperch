use std::sync::Arc;

use rusqlite::Connection;
use wordperch_accounts_api::upstream::Upstream as _;
use wordperch_library_api::catalog::query::QueryCalls as _;
use wordperch_library_api::catalog::sync::Sync as _;
use wordperch_library_api::copies::Copy;
use wordperch_store::now;

use super::hidden;
use crate::Services;
use crate::api::Api;
use crate::api::access::granted;
use crate::api::account::Stop;
use crate::api::catalog::{KEY_REJECTED, Reader};
use crate::api::cover_checks::view_of;

pub(super) async fn why_not_here<S: Services>(api: &Arc<Api<S>>, reader: &Reader, passed_over: Vec<Copy>) -> Stop {
    if passed_over.is_empty() || reader.key_libraries.is_some() {
        return hidden();
    }
    let person = reader.grant.id.clone();
    let waits = api
        .db(move |store| store.read(|db| waits_for_a_key::<S>(db, &person, &passed_over)))
        .await;
    match waits {
        Ok(true) => Stop::Library(KEY_REJECTED),
        Ok(false) => hidden(),
        Err(why) => why.into(),
    }
}

fn waits_for_a_key<S: Services>(db: &Connection, person: &str, passed_over: &[Copy]) -> wordperch_store::Result<bool> {
    let refused = S::AccountsUpstream::refused_links(db, person, now())?;
    for copy in passed_over.iter().filter(|copy| refused.contains(&copy.connection)) {
        if was_shown::<S>(db, person, copy)? {
            return Ok(true);
        }
    }
    Ok(false)
}

fn was_shown<S: Services>(db: &Connection, person: &str, copy: &Copy) -> wordperch_store::Result<bool> {
    let library = &copy.connection;
    let Some(sections) = S::LibraryCatalogSync::last_libraries(db, person, library)? else {
        return Ok(false);
    };
    let Some(listed) = S::LibraryCatalogQuery::book_by_copy(db, &copy.work, &copy.id)? else {
        return Ok(false);
    };
    let allowed = granted::<S>(db, person, None)?.libraries;
    let sections = S::AccountsUpstream::scoped_sections(allowed.as_deref(), library, &sections);
    let limit = S::LibraryCatalogSync::state(db, person, library)?.and_then(|state| state.limit);
    let view = view_of(library, person, &sections, limit);
    Ok(S::LibraryCatalogQuery::view_allows(&view, db, &listed)?)
}
