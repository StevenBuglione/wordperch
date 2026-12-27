use rusqlite::Connection;
use wordperch_store::CachedReads as _;

use super::{SeriesTotal, resolve};
use crate::own_details::is_ours;

const SERIES_TOTAL_SECONDS: i64 = 7 * 24 * 60 * 60;

pub fn series_total(db: &Connection, connection: &str, id: &str, now: i64) -> rusqlite::Result<Option<SeriesTotal>> {
    use rusqlite::OptionalExtension as _;
    let Some((connection, series)) = resolve(connection, id).filter(|(_, series)| !is_ours(series)) else {
        return Ok(None);
    };
    db.query_row_cached(
        "SELECT total_count, summary, total_for IS changed_at AND total_checked_at >= ? FROM catalog_series WHERE connection_id=? AND upstream_id=?",
        rusqlite::params![now - SERIES_TOTAL_SECONDS, connection, series],
        |r| {
            Ok(SeriesTotal {
                connection: connection.clone(),
                upstream: series.to_owned(),
                total: r.get(0)?,
                summary: r.get(1)?,
                fresh: r.get::<_, Option<i64>>(2)? == Some(1),
            })
        },
    )
    .optional()
}

pub fn keep_series_total(
    db: &Connection,
    connection: &str,
    upstream: &str,
    total: Option<i32>,
    summary: Option<&str>,
    now: i64,
) -> rusqlite::Result<()> {
    db.execute(
        "UPDATE catalog_series SET total_count=?, summary=?, total_for=changed_at, total_checked_at=? WHERE connection_id=? AND upstream_id=?",
        rusqlite::params![
            total.filter(|t| (1..=100_000).contains(t)),
            summary.and_then(crate::catalog::text::summary),
            now,
            connection,
            upstream
        ],
    )?;
    Ok(())
}
