use rusqlite::{Connection, params};
use wordperch_library_api::catalog::query::View;
use wordperch_library_api::fitting::{About, Copy};
use wordperch_store::Result;

use super::placing::{NATIVE, refused, seen};
use crate::catalog::query::JOINED;

pub(super) fn credit(db: &Connection, view: &View, copy: Copy<'_>, writers: &[(String, String)]) -> Result<()> {
    db.execute("DELETE FROM copy_writer WHERE copy_id=?", [copy.id])?;
    let apart = refused(db, copy.id)?;
    for (person, name) in writers {
        if apart.contains(&(About::Author, name.clone())) {
            continue;
        }
        let Some((connection, author)) = author_named(db, view, copy, name)? else {
            continue;
        };
        db.execute(
            "INSERT OR IGNORE INTO copy_writer(copy_id,person_id,connection_id,author_id) VALUES(?,?,?,?)",
            params![copy.id, person, connection, author],
        )?;
    }
    Ok(())
}

fn author_named(
    db: &Connection,
    view: &View,
    copy: Copy<'_>,
    name: &str,
) -> rusqlite::Result<Option<(String, String)>> {
    let mut statement = db.prepare_cached(&format!(
        "SELECT DISTINCT w.connection_id,w.person_id {JOINED} JOIN catalog_writer w ON w.connection_id=b.connection_id
            AND w.upstream_series=b.upstream_series AND w.upstream_chapter=b.upstream_chapter
         WHERE {} AND w.name=? AND s.library_id NOT IN (SELECT connection_id FROM library_member
            WHERE provider IN ('added','added-private'))",
        seen(view, copy.private)
    ))?;
    let found = statement
        .query_map([name], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<Vec<(String, String)>>>()?;
    if found.iter().any(|(connection, _)| connection == NATIVE) {
        return Ok(None);
    }
    for source in &view.sources {
        let mut theirs = found.iter().filter(|(connection, _)| *connection == source.connection);
        if let Some(author) = theirs.next() {
            return Ok(theirs.next().is_none().then(|| author.clone()));
        }
    }
    Ok(None)
}
