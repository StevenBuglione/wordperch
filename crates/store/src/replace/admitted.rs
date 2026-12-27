use std::collections::HashSet;

use rusqlite::{Connection, Statement, Transaction, params};

use super::Access;
use super::passwords::has_table;

struct List {
    table: &'static str,
    read: &'static str,
    clear: &'static str,
    give: &'static str,
}

const LISTS: [List; 3] = [
    List {
        table: "music_access",
        read: "SELECT principal_id,source,'',given_at FROM music_access",
        clear: "DELETE FROM music_access WHERE principal_id=?",
        give: "INSERT INTO music_access(principal_id,source,given_at) SELECT ?1,?2,?4 WHERE ?3=''",
    },
    List {
        table: "video_access",
        read: "SELECT principal_id,source,section,given_at FROM video_access",
        clear: "DELETE FROM video_access WHERE principal_id=?",
        give: "INSERT INTO video_access(principal_id,source,section,given_at) VALUES(?,?,?,?)",
    },
    List {
        table: "enrichment_curator_grant",
        read: "SELECT principal_id,'','',granted_at FROM enrichment_curator_grant",
        clear: "DELETE FROM enrichment_curator_grant WHERE principal_id=?",
        give: "INSERT INTO enrichment_curator_grant(principal_id,granted_at) SELECT ?1,?4 WHERE ?2='' AND ?3=''",
    },
];

#[derive(Clone, PartialEq, Eq, Hash)]
struct Grant {
    reader: String,
    source: String,
    section: String,
}

impl Grant {
    fn is_within(&self, grants: &HashSet<Grant>) -> bool {
        grants.contains(self)
            || grants.contains(&Self {
                section: String::new(),
                ..self.clone()
            })
    }
}

pub(super) fn known(from: &Connection, to: &Transaction<'_>) -> rusqlite::Result<HashSet<String>> {
    let here: HashSet<String> = names(from.prepare("SELECT id FROM library_reader")?)?;
    Ok(names(to.prepare("SELECT id FROM library_reader")?)?
        .intersection(&here)
        .cloned()
        .collect())
}

pub(super) fn keep(
    from: &Connection,
    to: &Transaction<'_>,
    (access, known): (Access, &HashSet<String>),
) -> rusqlite::Result<bool> {
    let mut complete = true;
    if access == Access::AsBackedUp && !known.is_empty() && has_table(to, "video_sources")? {
        complete &= keep_sources(from, to)?;
    }
    for list in &LISTS {
        if has_table(to, list.table)? {
            complete &= keep_list(from, to, list, (access, known))?;
        }
    }
    if has_table(to, "offline_access")? {
        complete &= keep_refusals(from, to, known)?;
    }
    Ok(complete)
}

fn names(mut query: Statement<'_>) -> rusqlite::Result<HashSet<String>> {
    query.query_map([], |row| row.get(0))?.collect()
}

fn keep_sources(from: &Connection, to: &Transaction<'_>) -> rusqlite::Result<bool> {
    let today = from
        .prepare("SELECT source,first_at FROM video_sources")
        .and_then(|mut query| {
            query
                .query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)))?
                .collect::<rusqlite::Result<Vec<_>>>()
        });
    let mut add = to.prepare("INSERT INTO video_sources(source,first_at) VALUES(?,?) ON CONFLICT DO NOTHING")?;
    let complete = today.is_ok();
    for (source, first_at) in today.unwrap_or_default() {
        add.execute(params![source, first_at])?;
    }
    Ok(complete)
}

fn grants(db: &Connection, list: &List) -> rusqlite::Result<Vec<(Grant, i64)>> {
    db.prepare(list.read)?
        .query_map([], |row| {
            let grant = Grant {
                reader: row.get(0)?,
                source: row.get(1)?,
                section: row.get(2)?,
            };
            Ok((grant, row.get(3)?))
        })?
        .collect()
}

fn keep_list(
    from: &Connection,
    to: &Transaction<'_>,
    list: &List,
    (access, known): (Access, &HashSet<String>),
) -> rusqlite::Result<bool> {
    let today = grants(from, list);
    let complete = today.is_ok();
    let mut wanted = today.unwrap_or_default();
    if access == Access::AsToday {
        let held = grants(to, list)?;
        let alone = |rows: &[(Grant, i64)]| rows.iter().map(|(grant, _)| grant.clone()).collect::<HashSet<_>>();
        let (now, then) = (alone(&wanted), alone(&held));
        wanted.retain(|(grant, _)| grant.is_within(&then));
        wanted.extend(
            held.into_iter()
                .filter(|(grant, _)| grant.is_within(&now) && !now.contains(grant)),
        );
    }
    let mut clear = to.prepare(list.clear)?;
    for reader in known {
        clear.execute([reader])?;
    }
    let mut give = to.prepare(list.give)?;
    for (grant, at) in wanted.iter().filter(|(grant, _)| known.contains(&grant.reader)) {
        give.execute(params![grant.reader, grant.source, grant.section, at])?;
    }
    Ok(complete)
}

fn keep_refusals(from: &Connection, to: &Transaction<'_>, known: &HashSet<String>) -> rusqlite::Result<bool> {
    let opened = |db: &Connection| -> rusqlite::Result<HashSet<(String, String)>> {
        db.prepare("SELECT principal_id,work_id FROM offline_access")?
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect()
    };
    let today = opened(from);
    let complete = today.is_ok();
    let today = today.unwrap_or_default();
    let mut close = to.prepare("DELETE FROM offline_access WHERE principal_id=? AND work_id=?")?;
    for (reader, work) in opened(to)?
        .iter()
        .filter(|one| known.contains(&one.0) && !today.contains(*one))
    {
        close.execute([reader, work])?;
    }
    Ok(complete)
}
