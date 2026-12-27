use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

use rusqlite::{Connection, Row, params};
use wordperch_store::{CachedReads as _, Store, StoreError};

use crate::bindings::folders::wordperch::plugin::records as wit;
use crate::imports::{Env, State};
use crate::manifest::{STORAGE, length};

const MOST_CHANGES: usize = 5_000;
const MOST_ENTRIES: i64 = 1_500_000;
const MOST_IDS: usize = 500;
const LONGEST_PAGE: u32 = 1_000;
const LONGEST_ORDER: usize = 4_000;
const LONGEST_WORDS: usize = 2_000;
const LONGEST_VALUE: usize = 16_000;
const MOST_WORDS: usize = 8;
const PAST_EVERY_TEXT: char = char::MAX;
const UNCOUNTED: i64 = -1;

#[derive(Debug)]
pub(crate) struct Room(AtomicI64);

impl Default for Room {
    fn default() -> Self {
        Self(AtomicI64::new(UNCOUNTED))
    }
}

fn named(text: &str) -> bool {
    (1..=200).contains(&length(text))
}

fn check(change: &wit::Change) -> Result<(), String> {
    let (list, id) = match change {
        wit::Change::Put((list, entry)) => {
            for (field, text, most) in [
                ("order", &entry.order, LONGEST_ORDER),
                ("words", &entry.words, LONGEST_WORDS),
                ("value", &entry.value, LONGEST_VALUE),
            ] {
                if length(text) > most {
                    return Err(format!("An entry's {field} is limited to {most} characters."));
                }
            }
            (list, Some(&entry.id))
        }
        wit::Change::Delete((list, id)) => (list, Some(id)),
        wit::Change::Clear((list, _)) => (list, None),
    };
    if named(list) && id.is_none_or(|id| named(id)) {
        Ok(())
    } else {
        Err("Names and ids are 1 to 200 characters.".into())
    }
}

fn entry(row: &Row<'_>) -> rusqlite::Result<wit::Entry> {
    Ok(wit::Entry {
        id: row.get(0)?,
        order: row.get(1)?,
        words: row.get(2)?,
        value: row.get(3)?,
    })
}

fn count(db: &Connection, plugin: &str) -> rusqlite::Result<i64> {
    db.query_row_cached(
        "SELECT count(*) FROM plugin_record WHERE plugin_id=?",
        [plugin],
        |row| row.get(0),
    )
}

fn apply(db: &Connection, plugin: &str, changes: &[wit::Change]) -> rusqlite::Result<()> {
    let mut keep_place = db.prepare_cached(
        "UPDATE plugin_record SET words=?5, value=?6 WHERE plugin_id=?1 AND list=?2 AND id=?3 AND position=?4",
    )?;
    let mut put = db.prepare_cached(
        "INSERT INTO plugin_record(plugin_id, list, id, position, words, value) VALUES(?, ?, ?, ?, ?, ?)
         ON CONFLICT(plugin_id, list, id) DO UPDATE
         SET position=excluded.position, words=excluded.words, value=excluded.value",
    )?;
    let mut delete = db.prepare_cached("DELETE FROM plugin_record WHERE plugin_id=? AND list=? AND id=?")?;
    let mut clear = db.prepare_cached(
        "DELETE FROM plugin_record WHERE plugin_id=?1 AND list=?2 AND position>=?3 AND position<?3 || ?4",
    )?;
    for change in changes {
        match change {
            wit::Change::Put((list, entry)) => {
                let row = [plugin, list, &entry.id, &entry.order, &entry.words, &entry.value];
                match keep_place.execute(row)? {
                    0 => put.execute(row)?,
                    kept => kept,
                }
            }
            wit::Change::Delete((list, id)) => delete.execute([plugin, list, id])?,
            wit::Change::Clear((list, prefix)) => {
                clear.execute(params![plugin, list, prefix, PAST_EVERY_TEXT.to_string()])?
            }
        };
    }
    Ok(())
}

pub(crate) fn write(
    store: &Store,
    plugin: &str,
    room: &Room,
    changes: &[wit::Change],
) -> Result<Result<(), String>, StoreError> {
    if changes.len() > MOST_CHANGES {
        return Ok(Err(format!("At most {MOST_CHANGES} changes are made at once.")));
    }
    if let Err(reason) = changes.iter().try_for_each(check) {
        return Ok(Err(reason));
    }
    let puts = changes
        .iter()
        .filter(|change| matches!(change, wit::Change::Put(_)))
        .count();
    let puts = i64::try_from(puts).unwrap_or(i64::MAX);
    store.write(|db| {
        let mut held = room.0.load(Ordering::Relaxed);
        if held == UNCOUNTED || held.saturating_add(puts) > MOST_ENTRIES {
            held = count(db, plugin)?;
        }
        if held.saturating_add(puts) > MOST_ENTRIES {
            return Ok(Err(format!("A plugin keeps at most {MOST_ENTRIES} entries.")));
        }
        apply(db, plugin, changes)?;
        room.0.store(held.saturating_add(puts), Ordering::Relaxed);
        Ok(Ok(()))
    })
}

pub(crate) fn get(store: &Store, plugin: &str, list: &str, ids: &[String]) -> Result<Vec<wit::Entry>, StoreError> {
    store.read(|db| {
        let mut query = db.prepare_cached(
            "SELECT id, position, words, value FROM plugin_record WHERE plugin_id=? AND list=? AND id=?",
        )?;
        let mut found = Vec::new();
        for id in ids.iter().take(MOST_IDS) {
            let rows = query.query_map([plugin, list, id], entry)?;
            for row in rows {
                found.push(row?);
            }
        }
        Ok(found)
    })
}

pub(crate) fn page(
    store: &Store,
    plugin: &str,
    list: &str,
    prefix: &str,
    after: Option<&wit::Position>,
    limit: u32,
) -> Result<Vec<wit::Entry>, StoreError> {
    let limit = limit.clamp(1, LONGEST_PAGE);
    store.read(|db| {
        let until = format!("{prefix}{PAST_EVERY_TEXT}");
        let (start, id) = after
            .filter(|after| after.order.as_str() >= prefix)
            .map_or((prefix, ""), |after| (&after.order, &after.id));
        let mut query = db.prepare_cached(
            "SELECT id, position, words, value FROM plugin_record
             WHERE plugin_id=?1 AND list=?2 AND (position, id) > (?3, ?4) AND position < ?5
             ORDER BY position, id LIMIT ?6",
        )?;
        let rows = query.query_map(params![plugin, list, start, id, until, limit], entry)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    })
}

pub(crate) fn search(
    store: &Store,
    plugin: &str,
    list: &str,
    words: &str,
    skip: u32,
    limit: u32,
) -> Result<Vec<wit::Entry>, StoreError> {
    let words = words.to_lowercase();
    let words: Vec<&str> = words.split_whitespace().take(MOST_WORDS).collect();
    if words.is_empty() {
        return Ok(Vec::new());
    }
    let word = |at: usize| words.get(at).copied().unwrap_or_default();
    store.read(|db| {
        let mut query = db.prepare_cached(
            "SELECT id, position, words, value FROM plugin_record
             WHERE plugin_id=?1 AND list=?2 AND instr(words, ?3) > 0 AND instr(words, ?4) > 0
                AND instr(words, ?5) > 0 AND instr(words, ?6) > 0 AND instr(words, ?7) > 0
                AND instr(words, ?8) > 0 AND instr(words, ?9) > 0 AND instr(words, ?10) > 0
             ORDER BY position, id LIMIT ?11 OFFSET ?12",
        )?;
        let rows = query.query_map(
            params![
                plugin,
                list,
                word(0),
                word(1),
                word(2),
                word(3),
                word(4),
                word(5),
                word(6),
                word(7),
                limit.clamp(1, LONGEST_PAGE),
                skip
            ],
            entry,
        )?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    })
}

fn failed(error: StoreError) -> wasmtime::Error {
    wasmtime::Error::new(error).context("The server's storage failed")
}

async fn away<T: Send + 'static>(
    env: Arc<Env>,
    work: impl FnOnce(&Store, &Env) -> Result<T, StoreError> + Send + 'static,
) -> wasmtime::Result<T> {
    tokio::task::spawn_blocking(move || work(&env.services.store, &env))
        .await
        .map_err(|_| wasmtime::Error::msg("The server's storage stopped"))?
        .map_err(failed)
}

impl wit::Host for State {
    async fn write(&mut self, changes: Vec<wit::Change>) -> wasmtime::Result<Result<(), String>> {
        self.require(STORAGE)?;
        let env = Arc::clone(&self.env);
        away(env, move |store, env| {
            let kept = write(store, &env.id, &env.room, &changes)?;
            if let (Ok(()), Some(films)) = (&kept, &env.films) {
                films.written();
            }
            Ok(kept)
        })
        .await
    }

    fn get(&mut self, list: String, ids: Vec<String>) -> wasmtime::Result<Vec<wit::Entry>> {
        self.require(STORAGE)?;
        get(&self.env.services.store, &self.env.id, &list, &ids).map_err(failed)
    }

    fn page(
        &mut self,
        list: String,
        prefix: String,
        after: Option<wit::Position>,
        limit: u32,
    ) -> wasmtime::Result<Vec<wit::Entry>> {
        self.require(STORAGE)?;
        let (store, plugin) = (&self.env.services.store, &self.env.id);
        page(store, plugin, &list, &prefix, after.as_ref(), limit).map_err(failed)
    }

    async fn search(
        &mut self,
        list: String,
        words: String,
        skip: u32,
        limit: u32,
    ) -> wasmtime::Result<Vec<wit::Entry>> {
        self.require(STORAGE)?;
        let env = Arc::clone(&self.env);
        away(env, move |store, env| {
            search(store, &env.id, &list, &words, skip, limit)
        })
        .await
    }
}
