use rusqlite::{Connection, OptionalExtension as _, params};
use wordperch_sources_api::source::Introduction;
use wordperch_sources_api::{Fetched, Portrait, Who};
use wordperch_store::CachedReads as _;

use crate::{asking, order};

const DAY: i64 = 24 * 60 * 60;

pub(crate) fn portrait(
    db: &Connection,
    who: Who<'_>,
    sources: &[&Introduction],
    now: i64,
) -> rusqlite::Result<Option<Portrait>> {
    for finding in asking::findings(db, who)? {
        let Some(picture) = finding.record.portrait else {
            continue;
        };
        let state: Option<(Option<String>, i64)> = db
            .query_row_cached(
                "SELECT portrait, portrait_again_at FROM person_record WHERE connection_id=? AND person_id=? AND source=?",
                [who.connection, who.id, &finding.source],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let Some((Some(state), again_at)) = state else {
            continue;
        };
        if state == "unusable" {
            continue;
        }
        let source = sources.iter().find(|source| source.id == finding.source);
        let allowance = source
            .map(|source| order::allowance(db, source, now))
            .transpose()?
            .unwrap_or(0);
        if state == "kept" || again_at > now || allowance == 0 {
            return Ok(None);
        }
        return Ok(Some(Portrait {
            source: finding.source,
            name: finding.name,
            allowance,
            picture,
        }));
    }
    Ok(None)
}

fn mark(db: &Connection, who: Who<'_>, source: &str, state: &str, again_at: i64) -> rusqlite::Result<()> {
    db.prepare_cached(
        "UPDATE person_record SET portrait=?, portrait_again_at=? WHERE connection_id=? AND person_id=? AND source=?",
    )?
    .execute(params![state, again_at, who.connection, who.id, source])?;
    Ok(())
}

pub(crate) fn fetched(db: &Connection, who: Who<'_>, source: &str, fetched: Fetched, now: i64) -> rusqlite::Result<()> {
    match fetched {
        Fetched::Kept => {
            order::worked(db, source)?;
            mark(db, who, source, "kept", 0)
        }
        Fetched::Unusable => {
            order::worked(db, source)?;
            mark(db, who, source, "unusable", 0)
        }
        Fetched::Busy(seconds) => order::rest(db, source, now + i64::from(seconds)),
        Fetched::Failed => {
            order::failed(db, source, now)?;
            mark(db, who, source, "waiting", now + DAY)
        }
    }
}

pub(crate) fn lost(db: &Connection, who: Who<'_>, source: &str) -> rusqlite::Result<()> {
    mark(db, who, source, "waiting", 0)
}
