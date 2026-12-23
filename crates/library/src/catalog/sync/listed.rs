use std::collections::HashSet;

use rusqlite::{Connection, params};
use wordperch_library_provider_api::{AgeLimit, SeriesListing};

pub(super) fn listed(
    db: &Connection,
    principal: &str,
    connection: &str,
    series: &[SeriesListing],
    limit: Option<AgeLimit>,
) -> rusqlite::Result<()> {
    if limit.is_some() {
        let kept: HashSet<&str> = series.iter().map(|s| s.id.as_str()).collect();
        let known: Vec<String> = db
            .prepare_cached(
                "SELECT upstream_series FROM catalog_progress WHERE principal_id=? AND connection_id=? AND upstream_chapter='0'",
            )?
            .query_map(params![principal, connection], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        for id in known.iter().filter(|id| !kept.contains(id.as_str())) {
            hide(db, principal, connection, id)?;
        }
    }
    db.execute(
        "UPDATE catalog_sync SET age_rating=?, include_unrated=? WHERE principal_id=? AND connection_id=?",
        params![
            limit.map(|l| l.rating),
            limit.map(|l| l.include_unrated),
            principal,
            connection
        ],
    )?;
    Ok(())
}

fn hide(db: &Connection, principal: &str, connection: &str, series: &str) -> rusqlite::Result<()> {
    db.prepare_cached(
        "DELETE FROM catalog_progress WHERE principal_id=? AND connection_id=? AND upstream_series=? AND upstream_chapter='0'",
    )?
    .execute(params![principal, connection, series])?;
    db.prepare_cached(
        "DELETE FROM offline_access WHERE principal_id=? AND work_id IN (SELECT work_id FROM library_copy WHERE connection_id=? AND upstream_series=?)",
    )?
    .execute(params![principal, connection, series])?;
    Ok(())
}
