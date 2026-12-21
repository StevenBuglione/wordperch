use rusqlite::Connection;
use wordperch_store::CachedReads as _;

use super::{SeriesTotal, resolve};

const SERIES_TOTAL_SECONDS: i64 = 7 * 24 * 60 * 60;

fn long_id(id: &str) -> Option<i64> {
    let digits = id.strip_prefix(['+', '-']).unwrap_or(id);
    (!digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
        .then(|| id.parse().ok())
        .flatten()
}

pub fn series_total(db: &Connection, connection: &str, id: &str, now: i64) -> rusqlite::Result<Option<SeriesTotal>> {
    use rusqlite::OptionalExtension as _;
    let Some((connection, series)) = resolve(connection, id) else {
        return Ok(None);
    };
    let Some(upstream) = long_id(series) else {
        return Ok(None);
    };
    db.query_row_cached(
        "SELECT total_count, total_for IS changed_at AND total_checked_at >= ? FROM catalog_series WHERE connection_id=? AND upstream_id=?",
        rusqlite::params![now - SERIES_TOTAL_SECONDS, connection, upstream],
        |r| {
            Ok(SeriesTotal {
                connection: connection.clone(),
                upstream: series.to_owned(),
                total: r.get(0)?,
                fresh: r.get::<_, Option<i64>>(1)? == Some(1),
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
    now: i64,
) -> rusqlite::Result<()> {
    let Some(id) = long_id(upstream) else { return Ok(()) };
    db.execute(
        "UPDATE catalog_series SET total_count=?, total_for=changed_at, total_checked_at=? WHERE connection_id=? AND upstream_id=?",
        rusqlite::params![total.filter(|t| (1..=100_000).contains(t)), now, connection, id],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn series_ids_read_as_java_longs() {
        assert_eq!(long_id("+12"), Some(12));
        assert_eq!(long_id("1x"), None);
    }
}
