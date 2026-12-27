use std::collections::HashMap;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use rusqlite::{Connection, OpenFlags, OptionalExtension as _, ToSql};
use serde_json::Value as Json;

use super::aside::ASIDE;
use super::back::defaults;
use super::export::add_parts;
use super::kinds::{self, Kind, PART, Part};
use super::query::{columns_of, rows, schema_of};
use super::replay::{self, Defaults, Replaying, Wins, bound, key_of, only};
use super::{Changes, Counts, ImportedWrites, Row, WritesError, WritesFile, add, import};
use crate::replace::WITHOUT_WRITES;
use crate::store::Store;

const WRITES: &str = "writes.json";
const RETURNED: &str = "returned.json";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Returned {
    pub returned: Counts,
    pub out_of_sight: Counts,
    pub changed_since: Counts,
    pub refused: Counts,
    pub waiting: Vec<String>,
}

impl Returned {
    pub fn to_json(&self) -> String {
        let count: usize = self.returned.iter().map(|(_, count)| count).sum();
        let kinds: Vec<&str> = self.returned.iter().map(|(name, _)| name.as_str()).collect();
        serde_json::json!({ "returned": count, "kinds": kinds, "waiting": !self.waiting.is_empty() }).to_string()
    }

    fn take_in(&mut self, added: ImportedWrites) {
        let returned = seen(added.applied, &added.out_of_sight);
        let hidden = [added.out_of_sight, added.removed].concat();
        for (counts, more) in [
            (&mut self.returned, returned),
            (&mut self.out_of_sight, hidden),
            (&mut self.changed_since, added.kept_newer),
            (&mut self.refused, added.skipped),
        ] {
            for (name, count) in more {
                add(counts, name, count);
            }
        }
    }
}

pub fn return_left_out(store: &Store, kept: &Path) -> Result<Returned, WritesError> {
    let writes = import::read(&kept.join(WRITES))?;
    let mut settled = settled(&kept.join(RETURNED))?;
    let aside = aside(&kept.join(ASIDE), &settled)?;
    let older = Older::open(&kept.join(WITHOUT_WRITES))?;
    let found = store.write(|tx| {
        import::same_installation(tx, &writes)?;
        let mut found = Returned::default();
        if let Some(aside) = &aside {
            import::same_installation(tx, aside)?;
            if schema_of(tx, "main")? < aside.source_schema {
                found.waiting.push(ASIDE.to_owned());
            } else {
                found.take_in(Replaying::new(tx, Wins::Missing).run(&aside.kinds)?.0);
            }
        }
        let mut open: Vec<(&String, &Changes)> = writes
            .kinds
            .iter()
            .filter(|(name, _)| !settled.contains(name))
            .collect();
        open.sort_by_key(|(name, _)| name.as_str());
        let returning = Returning {
            db: tx,
            older,
            defaults: defaults(tx)?,
        };
        returning.run(open, &mut found)?;
        Ok::<_, WritesError>(found)
    })?;
    settled.extend(
        aside
            .map(|_| ASIDE.to_owned())
            .filter(|name| !found.waiting.contains(name)),
    );
    settled.extend(writes.kinds.into_keys().filter(|name| !found.waiting.contains(name)));
    settled.sort();
    settled.dedup();
    fs::write(kept.join(RETURNED), serde_json::to_string(&settled)?)?;
    Ok(found)
}

fn settled(file: &Path) -> Result<Vec<String>, WritesError> {
    match fs::read_to_string(file) {
        Ok(text) => Ok(serde_json::from_str(&text)?),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error.into()),
    }
}

fn aside(file: &Path, settled: &[String]) -> Result<Option<WritesFile>, WritesError> {
    if settled.iter().any(|name| name == ASIDE) || !file.exists() {
        return Ok(None);
    }
    import::read(file).map(Some)
}

const fn comes_back(kind: &Kind) -> bool {
    !kind.only_withdrawn && kind.only_changes.is_none()
}

fn has_a_place(db: &Connection, kind: &Kind) -> Result<bool, WritesError> {
    let held = columns_of(db, "main", kind.table)?;
    Ok(kind.key.iter().all(|key| held.iter().any(|column| column == key)))
}

struct Older {
    db: Connection,
    empty: Connection,
}

impl Older {
    fn open(file: &Path) -> Result<Self, WritesError> {
        Ok(Self {
            db: Connection::open_with_flags(file, OpenFlags::SQLITE_OPEN_READ_ONLY)?,
            empty: Connection::open_in_memory()?,
        })
    }

    fn refuses(&self, table: &str, values: &Row) -> Result<bool, WritesError> {
        if columns_of(&self.empty, "main", table)?.is_empty() {
            let made: Option<String> = self
                .db
                .query_row(
                    "SELECT sql FROM sqlite_schema WHERE type='table' AND name=?",
                    [table],
                    |row| row.get(0),
                )
                .optional()?;
            self.empty.pragma_update(None, "foreign_keys", false)?;
            self.empty.execute_batch(&made.unwrap_or_default())?;
        }
        let tried = self.empty.unchecked_transaction()?;
        let refused = match replay::insert(&tried, table, values) {
            Err(WritesError::Sqlite(error)) => replay::cannot_hold(&error),
            _ => false,
        };
        tried.rollback()?;
        Ok(refused)
    }
}

struct Missing<'a> {
    kind: &'a Kind,
    row: &'a Row,
    there: bool,
    values: Row,
    parts: Vec<&'a Part>,
}

struct Returning<'a> {
    db: &'a Connection,
    older: Older,
    defaults: Defaults,
}

impl Returning<'_> {
    fn run(&self, given: Vec<(&String, &Changes)>, found: &mut Returned) -> Result<(), WritesError> {
        let mut whole = HashMap::new();
        let mut partly = Vec::new();
        for (name, changes) in given {
            let known = kinds::all().find(|kind| kind.name == name);
            if known.is_some_and(|kind| !comes_back(kind)) {
                continue;
            }
            if let Some(kind) = known
                && self.makes_room(kind, &changes.changed)?
            {
                found.waiting.push(name.clone());
            }
            match known {
                Some(kind) if !self.fits(kind, &changes.changed)? => found.waiting.push(name.clone()),
                Some(kind) if has_a_place(&self.older.db, kind)? => partly.push((kind, &changes.changed)),
                Some(_) => drop(whole.insert(name.clone(), changes.clone())),
                None => found.waiting.push(name.clone()),
            }
        }
        let (added, _) = Replaying::new(self.db, Wins::Missing).run(&whole)?;
        found.take_in(added);
        for (kind, rows) in partly {
            self.complete(kind, rows, found)?;
        }
        Ok(())
    }

    fn makes_room(&self, kind: &Kind, given: &[Row]) -> Result<bool, WritesError> {
        let mut made = false;
        for row in given {
            if let Some(source) = kind.source_missing_in(self.db, row)?
                && kind.source_missing_in(&self.older.db, row)?.is_some()
            {
                made |= self.db.execute(
                    "INSERT INTO source_state(source,name,enabled) VALUES(?1,?1,0)",
                    [source],
                )? > 0;
            }
        }
        Ok(made)
    }

    fn fits(&self, kind: &Kind, given: &[Row]) -> Result<bool, WritesError> {
        let table = columns_of(self.db, "main", kind.table)?;
        let chosen = |table: &str, held: &[String], row: &Row| {
            !row.iter().any(|(name, value)| {
                !name.starts_with(PART)
                    && !kind.follows.contains(&name.as_str())
                    && !held.contains(name)
                    && self.is_chosen(table, name, value)
            })
        };
        if !has_a_place(self.db, kind)? || !given.iter().all(|row| chosen(kind.table, &table, row)) {
            return Ok(false);
        }
        for part in kind.parts {
            let held = columns_of(self.db, "main", part.table)?;
            if !given
                .iter()
                .flat_map(|row| listed(row, part))
                .all(|row| chosen(part.table, &held, &row))
            {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn complete(&self, kind: &Kind, given: &[Row], found: &mut Returned) -> Result<(), WritesError> {
        let known = kind.carried(&columns_of(&self.older.db, "main", kind.table)?);
        let columns = kind.carried(&columns_of(self.db, "main", kind.table)?);
        for row in given {
            let brought = only(row, &known);
            let refused =
                self.older.refuses(kind.table, &brought)? || kind.source_missing_in(&self.older.db, row)?.is_some();
            let new = self.new_values(kind.table, (&known, &columns), kind.follows, row);
            let parts = self.new_parts(kind, row)?;
            if !refused && new.is_empty() && parts.is_empty() {
                continue;
            }
            let held = held(self.db, kind, row, &columns)?;
            let then = if refused {
                self::held(&self.older.db, kind, row, &known)?
            } else {
                Some(brought)
            };
            let untouched = match (&held, &then) {
                (None, None) => true,
                (Some(held), Some(then)) => {
                    let now = only(held, &known);
                    now == only(then, &columns) && self.new_values(kind.table, (&known, &columns), &[], held).is_empty()
                }
                _ => false,
            };
            let values = if refused { only(row, &columns) } else { new };
            let there = held.is_some();
            if untouched {
                let missing = Missing {
                    kind,
                    row,
                    there,
                    values,
                    parts,
                };
                self.put(&missing, found)?;
            } else {
                add(&mut found.changed_since, kind.name, usize::from(there));
            }
        }
        Ok(())
    }

    fn is_chosen(&self, table: &str, name: &str, value: &Json) -> bool {
        let usual = self.defaults.get(table);
        !value.is_null()
            && usual.is_none_or(|usual| !usual.iter().any(|(column, held)| column == name && held == value))
    }

    fn new_values(&self, table: &str, (known, columns): (&[String], &[String]), follows: &[&str], row: &Row) -> Row {
        row.iter()
            .filter(|(name, value)| {
                !name.starts_with(PART)
                    && columns.contains(name)
                    && !known.contains(name)
                    && !follows.contains(&name.as_str())
                    && self.is_chosen(table, name, value)
            })
            .map(|(name, value)| (name.clone(), value.clone()))
            .collect()
    }

    fn new_parts<'k>(&self, kind: &'k Kind, row: &Row) -> Result<Vec<&'k Part>, WritesError> {
        let mut here = row.clone();
        add_parts(self.db, kind, &mut here)?;
        let mut new = Vec::new();
        for part in kind.parts {
            let known = part.carried(&columns_of(&self.older.db, "main", part.table)?);
            let columns = part.carried(&columns_of(self.db, "main", part.table)?);
            let (given, held) = (listed(row, part), listed(&here, part));
            let more = |row: &Row| !self.new_values(part.table, (&known, &columns), &[], row).is_empty();
            let untouched = if known.is_empty() {
                held.is_empty()
            } else {
                held.len() == given.len()
                    && !held.iter().any(more)
                    && given
                        .iter()
                        .all(|row| held.iter().any(|held| only(held, &known) == only(row, &known)))
            };
            if untouched && given.iter().any(more) {
                new.push(part);
            }
        }
        Ok(new)
    }

    fn put(&self, missing: &Missing<'_>, found: &mut Returned) -> Result<(), WritesError> {
        self.db.execute_batch("SAVEPOINT again")?;
        match self.write(missing) {
            Ok(()) => {
                self.db.execute_batch("RELEASE again")?;
                let counts = if missing.kind.is_seen(missing.row) {
                    &mut found.returned
                } else {
                    &mut found.out_of_sight
                };
                add(counts, missing.kind.name, 1);
                Ok(())
            }
            Err(WritesError::Sqlite(refused)) => {
                self.db.execute_batch("ROLLBACK TO again; RELEASE again")?;
                let why = format!(
                    "{}: refused by the database ({})",
                    missing.kind.name,
                    replay::reason(&refused)
                );
                add(&mut found.refused, why, 1);
                Ok(())
            }
            Err(other) => Err(other),
        }
    }

    fn write(&self, missing: &Missing<'_>) -> Result<(), WritesError> {
        let (kind, row) = (missing.kind, missing.row);
        if missing.there {
            let mut whole = missing.values.clone();
            for (name, value) in kind.key.iter().zip(key_of(kind.key, row)?) {
                whole.insert((*name).to_owned(), value.clone());
            }
            replay::update(self.db, kind.table, kind.key, &whole)?;
        } else {
            replay::insert(self.db, kind.table, &missing.values)?;
        }
        for part in &missing.parts {
            Replaying::new(self.db, Wins::Missing).put_part(part, row, row.get(&part.label()))?;
        }
        Ok(())
    }
}

fn seen(applied: Counts, out_of_sight: &Counts) -> Counts {
    let hidden = |name: &str| {
        out_of_sight
            .iter()
            .find(|(held, _)| held == name)
            .map_or(0, |(_, count)| *count)
    };
    applied
        .into_iter()
        .map(|(name, count)| (count - hidden(&name), name))
        .filter(|(count, _)| *count > 0)
        .map(|(count, name)| (name, count))
        .collect()
}

fn listed(from: &Row, part: &Part) -> Vec<Row> {
    let rows = from.get(&part.label()).and_then(Json::as_array);
    let rows = rows.into_iter().flatten().filter_map(Json::as_object);
    rows.cloned().collect()
}

fn held(db: &Connection, kind: &Kind, row: &Row, columns: &[String]) -> Result<Option<Row>, WritesError> {
    let key = bound(key_of(kind.key, row)?)?;
    let given: Vec<&dyn ToSql> = key.iter().map(|value| -> &dyn ToSql { value }).collect();
    let sql = format!(
        "SELECT {} FROM {} WHERE {}",
        columns.join(", "),
        kind.table,
        replay::matching(kind.key)
    );
    Ok(rows(db, &sql, &given)?.pop())
}
