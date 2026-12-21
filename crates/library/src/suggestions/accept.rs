use std::collections::HashMap;
use wordperch_store::CachedReads as _;

use rusqlite::{Connection, params};
use wordperch_core::java;
use wordperch_store::{Error, Result};

use super::{Accept, Accepted, Candidate, Kind, candidates, is_operation, merged, tagged, tags};
use crate::notes::{self, Absorbed, Note};

pub fn accept(db: &Connection, principal: &str, request: &Accept, now: i64) -> Result<Accepted> {
    if !is_operation(&request.operation) {
        return Err(Error::Failure("invalid_note"));
    }
    let stored: Option<String> = rusqlite::OptionalExtension::optional(db.query_row_cached(
        "SELECT result FROM note_operation WHERE principal_id=? AND operation_id=?",
        [principal, &request.operation],
        |r| r.get(0),
    ))?;
    if let Some(stored) = stored {
        return serde_json::from_str(&stored).map_err(|_| Error::Internal("a stored accept didn't read"));
    }
    let mut wanted: Vec<&str> = Vec::new();
    for id in &request.ids {
        if !wanted.contains(&id.as_str()) {
            wanted.push(id);
        }
    }
    if wanted.len() > 200 {
        return Err(Error::Failure("invalid_note"));
    }
    let known: HashMap<String, String> = db
        .prepare_cached("SELECT id, status FROM note_suggestion WHERE principal_id=?")?
        .query_map([principal], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    if wanted.iter().any(|id| !known.contains_key(*id)) {
        return Err(Error::Failure("suggestion_not_found"));
    }
    let already = |id: &str| known.get(id).is_some_and(|s| s == "accepted");
    let current = candidates::<std::hash::RandomState>(db, principal, None)?;
    let find = |id: &str| current.iter().rev().find(|c| c.id == id);
    let mut take: Vec<&Candidate> = wanted
        .iter()
        .filter(|id| !already(id))
        .filter_map(|id| find(id))
        .collect();
    let stale: Vec<String> = wanted
        .iter()
        .filter(|id| !already(id) && find(id).is_none())
        .map(|id| (*id).to_owned())
        .collect();
    take.sort_by_key(|c| c.kind);
    let applied = apply(db, &take)?;
    let (changed, removed) = write(db, principal, &applied, now)?;
    for id in &applied.accepted {
        db.execute(
            "UPDATE note_suggestion SET status='accepted', decided_at=? WHERE id=?",
            params![now, id],
        )?;
    }
    for id in &stale {
        db.execute(
            "UPDATE note_suggestion SET status='stale', decided_at=? WHERE id=? AND status='open'",
            params![now, id],
        )?;
    }
    let mut accepted = applied.accepted;
    accepted.extend(wanted.iter().filter(|id| already(id)).map(|id| (*id).to_owned()));
    let result = Accepted {
        accepted,
        changed,
        removed,
        stale,
    };
    db.execute(
        "INSERT INTO note_operation(principal_id, operation_id, result, created_at) VALUES(?,?,?,?)",
        params![principal, request.operation, result.stored(), now],
    )?;
    Ok(result)
}

fn write(db: &Connection, principal: &str, applied: &Applied, now: i64) -> Result<(Vec<Note>, Vec<String>)> {
    let mut changed = Vec::new();
    for (id, (after, edition)) in &applied.state {
        if applied.removed.contains(id) {
            continue;
        }
        let (Some(before), Some(reasons)) = (applied.originals.get(id), applied.reasons.get(id)) else {
            return Err(Error::Internal("an accepted note lost its record"));
        };
        let reasons = reasons.join("+");
        let keep = applied
            .absorbed
            .iter()
            .find(|(into, _)| into == id)
            .map(|(_, (n, e))| Absorbed::stored(n, e));
        let kept = notes::Kept { principal, edition };
        let revised = notes::Revised {
            reason: &reasons,
            absorbed: keep.as_deref(),
            at: now,
        };
        changed.push(notes::commit(db, kept, before, after, revised)?);
    }
    let removed = java::hash_set_order(applied.removed.iter().cloned());
    for gone in &removed {
        let into = applied
            .absorbed
            .iter()
            .find(|(_, (n, _))| n.id == *gone)
            .map_or_else(String::new, |(into, _)| into.clone());
        db.execute(
            "DELETE FROM reader_note WHERE id=? AND principal_id=?",
            [gone, principal],
        )?;
        db.execute(
            "INSERT OR REPLACE INTO reader_note_absorbed(id, principal_id, into_id) VALUES(?,?,?)",
            [gone, principal, &into],
        )?;
    }
    Ok((changed, removed))
}

#[derive(Default)]
struct Applied {
    state: Vec<(String, (Note, String))>,
    originals: HashMap<String, Note>,
    reasons: HashMap<String, Vec<&'static str>>,
    absorbed: Vec<(String, (Note, String))>,
    removed: Vec<String>,
    accepted: Vec<String>,
}

fn apply(db: &Connection, take: &[&Candidate]) -> rusqlite::Result<Applied> {
    let mut out = Applied::default();
    for c in take {
        let other = c.other.as_ref();
        if out.removed.contains(&c.note.id) || other.is_some_and(|o| out.removed.contains(&o.id)) {
            continue;
        }
        let at = out.state.iter().position(|(id, _)| *id == c.note.id);
        let base = at
            .and_then(|i| out.state.get(i))
            .map_or_else(|| c.note.clone(), |(_, (note, _))| note.clone());
        out.originals.entry(c.note.id.clone()).or_insert_with(|| c.note.clone());
        let value = c.value.as_deref().unwrap_or_default();
        let (next, reason) = match (c.kind, other) {
            (Kind::Merge, Some(other)) => {
                let next = merged(db, &base, other, &c.edition)?;
                match out.absorbed.iter_mut().find(|(id, _)| *id == c.note.id) {
                    Some(entry) => entry.1 = (other.clone(), c.edition.clone()),
                    None => out
                        .absorbed
                        .push((c.note.id.clone(), (other.clone(), c.edition.clone()))),
                }
                if !out.removed.contains(&other.id) {
                    out.removed.push(other.id.clone());
                }
                (next, "merge")
            }
            (Kind::File, _) => (
                Note {
                    chapter: value.parse().ok(),
                    ..base
                },
                "file",
            ),
            _ if tags(&base.body).iter().any(|t| t == value) => (base, "tag"),
            _ => (tagged(&base, value), "tag"),
        };
        match at.and_then(|i| out.state.get_mut(i)) {
            Some(entry) => entry.1 = (next, c.edition.clone()),
            None => out.state.push((c.note.id.clone(), (next, c.edition.clone()))),
        }
        let reasons = out.reasons.entry(c.note.id.clone()).or_default();
        if !reasons.contains(&reason) {
            reasons.push(reason);
        }
        out.accepted.push(c.id.clone());
    }
    Ok(out)
}
