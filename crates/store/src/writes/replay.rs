use std::cmp::Ordering;
use std::collections::HashMap;

use rusqlite::types::Value;
use rusqlite::{Connection, ToSql, params_from_iter};
use serde_json::Value as Json;

use super::export::add_parts;
use super::kinds::{self, BEFORE, Kind, OF_A_SOURCE, PART, Part, thing};
use super::query::{BYTES, columns_of, joined, rows};
use super::{Changes, ImportedWrites, Row, WritesError, add, check};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Wins {
    Newest,
    Missing,
    Incoming,
}

pub(super) type Replaced = Vec<(&'static str, Row)>;
pub(super) type Defaults = HashMap<&'static str, Vec<(String, Json)>>;

pub(super) struct Replaying<'a> {
    db: &'a Connection,
    wins: Wins,
    defaults: Defaults,
    counts: ImportedWrites,
    replaced: Replaced,
}

type Waiting<'r> = (&'static Kind, &'r Vec<String>, &'r Row);

enum Replay {
    Applied,
    KeptNewer,
    Same,
}

impl<'a> Replaying<'a> {
    pub(super) fn new(db: &'a Connection, wins: Wins) -> Self {
        Self {
            db,
            wins,
            defaults: Defaults::new(),
            counts: ImportedWrites::default(),
            replaced: Vec::new(),
        }
    }

    pub(super) fn with_defaults(self, defaults: Defaults) -> Self {
        Self { defaults, ..self }
    }

    pub(super) fn run(mut self, given: &HashMap<String, Changes>) -> Result<(ImportedWrites, Replaced), WritesError> {
        self.name_unknown_kinds(given);
        let mut known = Vec::new();
        for kind in kinds::all() {
            let Some(changes) = given.get(kind.name) else {
                continue;
            };
            let total = changes.changed.len() + changes.removed.len();
            let columns = columns_of(self.db, "main", kind.table)?;
            if !kind.key.iter().all(|key| columns.iter().any(|column| column == key)) {
                let why = format!("{}: this build has nowhere to keep them", kind.name);
                add(&mut self.counts.skipped, why, total);
            } else if kind.only_withdrawn {
                self.withdraw(kind, changes, &kind.carried(&columns))?;
            } else {
                known.push((kind, changes, kind.carried(&columns)));
            }
        }
        let rows = known
            .iter()
            .flat_map(|(kind, changes, columns)| changes.changed.iter().map(move |row| (*kind, columns, row)));
        let mut again = self.refused_of(rows.collect())?;
        for (kind, changes, columns) in known.iter().rev() {
            for row in &changes.removed {
                self.remove(kind, &only(row, columns))?;
            }
        }
        self.counts.removed.reverse();
        loop {
            let waiting = again.len();
            again = self.refused_of(again)?;
            if again.is_empty() || again.len() == waiting {
                break;
            }
        }
        for (kind, columns, row) in again {
            if let Err(why) = self.change(kind, columns, row)? {
                add(&mut self.counts.skipped, format!("{}: {why}", kind.name), 1);
            }
        }
        Ok((self.counts, self.replaced))
    }

    fn refused_of<'r>(&mut self, rows: Vec<Waiting<'r>>) -> Result<Vec<Waiting<'r>>, WritesError> {
        let mut refused = Vec::new();
        for (kind, columns, row) in rows {
            if self.change(kind, columns, row)?.is_err() {
                refused.push((kind, columns, row));
            }
        }
        Ok(refused)
    }

    fn withdraw(&mut self, kind: &Kind, changes: &Changes, columns: &[String]) -> Result<(), WritesError> {
        let why = format!("{}: given or changed since, so it has to be given again", kind.name);
        add(&mut self.counts.skipped, why, changes.changed.len());
        if self.wins == Wins::Incoming {
            let sql = format!("DELETE FROM {} WHERE {}", kind.table, matching(kind.key));
            let mut delete = self.db.prepare(&sql)?;
            for row in &changes.changed {
                delete.execute(params_from_iter(bound(key_of(kind.key, row)?)?))?;
            }
        }
        for row in &changes.removed {
            self.remove(kind, &only(row, columns))?;
        }
        Ok(())
    }

    fn name_unknown_kinds(&mut self, given: &HashMap<String, Changes>) {
        let mut unknown: Vec<_> = given
            .iter()
            .filter(|(name, _)| kinds::all().all(|kind| kind.name != name.as_str()))
            .collect();
        unknown.sort_by_key(|(name, _)| name.as_str());
        for (name, changes) in unknown {
            let why = format!("{name}: this build doesn't know what this is");
            let total = changes.changed.len() + changes.removed.len();
            add(&mut self.counts.skipped, why, total);
        }
    }

    fn change(&mut self, kind: &Kind, columns: &[String], row: &Row) -> Result<Result<(), String>, WritesError> {
        let values = only(row, columns);
        for &(column, table) in kind.requires() {
            let key = if (column, table) == OF_A_SOURCE { column } else { "id" };
            if let Some(value) = values.get(column)
                && !value.is_null()
                && value.as_str() != Some("")
                && !exists(self.db, table, &[key], &[value])?
            {
                return Ok(Err(format!("its {} is not on this server", thing(table))));
            }
        }
        if let Some(names) = kind.only_changes {
            return self.change_only(kind, names, &values);
        }
        self.db.execute_batch("SAVEPOINT replay")?;
        match self.replay(kind, &values, row) {
            Ok((outcome, partly)) => {
                self.db.execute_batch("RELEASE replay")?;
                match outcome {
                    Replay::Applied => {
                        add(&mut self.counts.applied, kind.name, 1);
                        add(
                            &mut self.counts.out_of_sight,
                            kind.name,
                            usize::from(!kind.is_seen(&values)),
                        );
                        let partly = partly || self.leaves_out(kind.table, kind.follows, columns, row);
                        add(&mut self.counts.partly, kind.name, usize::from(partly));
                    }
                    Replay::KeptNewer => add(&mut self.counts.kept_newer, kind.name, 1),
                    Replay::Same => {}
                }
                Ok(Ok(()))
            }
            Err(WritesError::Sqlite(refused)) => {
                self.db.execute_batch("ROLLBACK TO replay; RELEASE replay")?;
                Ok(Err(if self.wins == Wins::Incoming && cannot_hold(&refused) {
                    "this version can't store what was chosen".to_owned()
                } else {
                    format!("refused by the database ({})", reason(&refused))
                }))
            }
            Err(other) => Err(other),
        }
    }

    fn change_only(&mut self, kind: &Kind, names: &[&str], values: &Row) -> Result<Result<(), String>, WritesError> {
        let whole: Vec<&str> = values.keys().map(String::as_str).collect();
        let same = |db: &Connection| exists(db, kind.table, &whole, &values.values().collect::<Vec<_>>());
        if !exists(self.db, kind.table, kind.key, &key_of(kind.key, values)?)? {
            return Ok(Err("new ones have to be set up again".to_owned()));
        }
        if self.wins != Wins::Incoming || same(self.db)? {
            let kept = usize::from(!same(self.db)?);
            add(&mut self.counts.kept_newer, kind.name, kept);
            return Ok(Ok(()));
        }
        let kept = |name: &String| kind.key.contains(&name.as_str()) || names.contains(&name.as_str());
        let changed = values.iter().filter(|(name, _)| kept(name));
        let changed = changed.map(|(name, value)| (name.clone(), value.clone())).collect();
        update(self.db, kind.table, kind.key, &changed)?;
        if same(self.db)? {
            add(&mut self.counts.applied, kind.name, 1);
            return Ok(Ok(()));
        }
        Ok(Err("some of what changed has to be set up again".to_owned()))
    }

    fn replay(&mut self, kind: &Kind, values: &Row, row: &Row) -> Result<(Replay, bool), WritesError> {
        let outcome = match kind.closes {
            Some(switch) => self.put_unless_closed(kind, switch, values, row)?,
            None => self.put(kind, values, row)?,
        };
        let mut partly = false;
        match outcome {
            Replay::Applied => {
                for part in kind.parts {
                    partly |= self.put_part(part, values, row.get(&part.label()))?;
                }
            }
            Replay::Same if self.holds_other_parts(kind, values, row)? => return Ok((Replay::KeptNewer, false)),
            Replay::Same | Replay::KeptNewer => {}
        }
        Ok((outcome, partly))
    }

    fn put_unless_closed(&mut self, kind: &Kind, switch: &str, values: &Row, row: &Row) -> Result<Replay, WritesError> {
        let key = key_of(kind.key, values)?;
        let turned_off = long_or_zero(values.get(switch)) == 1;
        let columns = [kind.key, &[switch]].concat();
        let already_off = exists(
            self.db,
            kind.table,
            &columns,
            &[key.as_slice(), &[&Json::from(1)]].concat(),
        )?;
        let mut kept = values.clone();
        if already_off && !turned_off {
            kept.insert(switch.to_owned(), 1.into());
            if self.wins == Wins::Incoming {
                let why = format!("{}: allowed again since, so it has to be allowed again", kind.name);
                add(&mut self.counts.skipped, why, 1);
            }
        }
        let outcome = self.put(kind, &kept, row)?;
        if turned_off && !already_off && !matches!(outcome, Replay::Applied) {
            let sql = format!("UPDATE {} SET {switch}=1 WHERE {}", kind.table, matching(kind.key));
            self.db.prepare(&sql)?.execute(params_from_iter(bound(key)?))?;
            return Ok(Replay::Applied);
        }
        Ok(outcome)
    }

    fn holds_other_parts(&self, kind: &Kind, values: &Row, row: &Row) -> Result<bool, WritesError> {
        if kind.parts.is_empty() {
            return Ok(false);
        }
        let mut held = values.clone();
        add_parts(self.db, kind, &mut held)?;
        for part in kind.parts {
            let columns = part.carried(&columns_of(self.db, "main", part.table)?);
            let listed = |from: &Row| -> Vec<Row> {
                let rows = from.get(&part.label()).and_then(Json::as_array);
                let rows = rows.into_iter().flatten().filter_map(Json::as_object);
                rows.map(|row| only(row, &columns)).collect()
            };
            let (here, given) = (listed(&held), listed(row));
            if here.len() != given.len() || given.iter().any(|row| !here.contains(row)) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn put(&mut self, kind: &Kind, values: &Row, row: &Row) -> Result<Replay, WritesError> {
        let key = bound(key_of(kind.key, values)?)?;
        let given: Vec<&dyn ToSql> = key.iter().map(|value| -> &dyn ToSql { value }).collect();
        let sql = format!(
            "SELECT {} FROM {} WHERE {}",
            kind.order(),
            kind.table,
            matching(kind.key)
        );
        let Some(existing) = rows(self.db, &sql, &given)?.pop() else {
            insert(self.db, kind.table, values)?;
            return Ok(Replay::Applied);
        };
        if self.wins != Wins::Incoming {
            let existing: Vec<Json> = existing.into_iter().map(|(_, value)| value).collect();
            let order = kind.newer.iter().map(|c| long_or_zero(values.get(*c)));
            let compared = order.zip(existing.iter().map(|value| long_or_zero(Some(value))));
            match compared.map(|(a, b)| a.cmp(&b)).find(|o| o.is_ne()) {
                Some(Ordering::Less) => return Ok(Replay::KeptNewer),
                None | Some(Ordering::Equal) => return self.same_or_newer(kind, values),
                Some(Ordering::Greater) => {}
            }
            let differs = row
                .get(BEFORE)
                .is_none_or(|before| before.as_array() != Some(&existing));
            if differs && self.wins == Wins::Missing {
                return Ok(Replay::KeptNewer);
            }
            if differs {
                let replaced = self.whole(kind, &given)?;
                self.replaced.push((kind.name, replaced));
            }
        }
        update(self.db, kind.table, kind.key, values)?;
        Ok(Replay::Applied)
    }

    fn same_or_newer(&self, kind: &Kind, values: &Row) -> Result<Replay, WritesError> {
        let names: Vec<&str> = values.keys().map(String::as_str).collect();
        let held = exists(self.db, kind.table, &names, &values.values().collect::<Vec<_>>())?;
        Ok(if held { Replay::Same } else { Replay::KeptNewer })
    }

    fn whole(&self, kind: &Kind, key: &[&dyn ToSql]) -> Result<Row, WritesError> {
        let columns = kind.carried(&columns_of(self.db, "main", kind.table)?);
        let sql = format!(
            "SELECT {} FROM {} WHERE {}",
            columns.join(", "),
            kind.table,
            matching(kind.key)
        );
        let mut row = rows(self.db, &sql, key)?.pop().unwrap_or_default();
        add_parts(self.db, kind, &mut row)?;
        Ok(row)
    }

    pub(super) fn put_part(&self, part: &Part, owner: &Row, given: Option<&Json>) -> Result<bool, WritesError> {
        let Some(Json::Array(given)) = given else {
            return Ok(false);
        };
        let columns = part.carried(&columns_of(self.db, "main", part.table)?);
        if columns.is_empty() {
            return Ok(!given.is_empty());
        }
        let mut partly = false;
        let mut wanted = Vec::new();
        for row in given {
            let row = row
                .as_object()
                .ok_or_else(|| WritesError::Check(format!("Unexpected value {row} in the writes file.")))?;
            let values = only(row, &columns);
            let key = key_of(part.key, &values)?;
            if exists(self.db, part.table, part.key, &key)? {
                update(self.db, part.table, part.key, &values)?;
            } else {
                insert(self.db, part.table, &values)?;
            }
            wanted.push(bound(key)?);
            partly |= self.leaves_out(part.table, &[], &columns, row);
        }
        let id = key_of(&["id"], owner)?;
        let held: Vec<Vec<Value>> = {
            let sql = format!(
                "SELECT {} FROM {} WHERE {} IS ?",
                part.key.join(", "),
                part.table,
                part.of
            );
            let mut query = self.db.prepare(&sql)?;
            let rows = query.query_map(params_from_iter(bound(id)?), |row| {
                (0..part.key.len()).map(|at| row.get(at)).collect()
            })?;
            rows.collect::<Result<_, _>>()?
        };
        let mut delete = self
            .db
            .prepare(&format!("DELETE FROM {} WHERE {}", part.table, matching(part.key)))?;
        for key in held {
            if !wanted.contains(&key) {
                delete.execute(params_from_iter(key))?;
            }
        }
        Ok(partly)
    }

    fn leaves_out(&self, table: &str, follows: &[&str], columns: &[String], row: &Row) -> bool {
        let usual = self.defaults.get(table);
        row.iter().any(|(name, value)| {
            !name.starts_with(PART)
                && !follows.contains(&name.as_str())
                && !columns.contains(name)
                && !value.is_null()
                && usual.is_none_or(|usual| !usual.iter().any(|(column, held)| column == name && held == value))
        })
    }

    fn remove(&mut self, kind: &Kind, values: &Row) -> Result<(), WritesError> {
        let key = key_of(kind.key, values)?;
        let (sql, given) = match self.wins {
            Wins::Incoming => (matching(kind.key), bound(key.iter().copied())?),
            Wins::Newest | Wins::Missing => {
                let names: Vec<&str> = values.keys().map(String::as_str).collect();
                (matching(&names), bound(values.values())?)
            }
        };
        let deleted = self
            .db
            .prepare(&format!("DELETE FROM {} WHERE {sql}", kind.table))?
            .execute(params_from_iter(given));
        match deleted {
            Ok(0) => {
                if exists(self.db, kind.table, kind.key, &key)? {
                    add(&mut self.counts.kept_newer, kind.name, 1);
                }
            }
            Ok(gone) => add(&mut self.counts.removed, kind.name, gone),
            Err(refused) => {
                let why = format!(
                    "{}: deleting was refused by the database ({})",
                    kind.name,
                    reason(&refused)
                );
                add(&mut self.counts.skipped, why, 1);
            }
        }
        Ok(())
    }
}

pub(super) fn only(row: &Row, columns: &[String]) -> Row {
    row.iter()
        .filter(|(name, _)| columns.contains(name))
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect()
}

pub(super) fn matching(columns: &[&str]) -> String {
    joined(columns, " AND ", |c| format!("{c} IS ?"))
}

pub(super) fn insert(db: &Connection, table: &str, values: &Row) -> Result<(), WritesError> {
    let names: Vec<&str> = values.keys().map(String::as_str).collect();
    let sql = format!(
        "INSERT INTO {table}({}) VALUES({})",
        names.join(", "),
        vec!["?"; names.len()].join(", ")
    );
    db.prepare(&sql)?.execute(params_from_iter(bound(values.values())?))?;
    Ok(())
}

pub(super) fn update(db: &Connection, table: &str, key: &[&str], values: &Row) -> Result<(), WritesError> {
    let updates: Vec<(&str, &Json)> = values
        .iter()
        .filter(|(name, _)| !key.contains(&name.as_str()))
        .map(|(name, value)| (name.as_str(), value))
        .collect();
    if updates.is_empty() {
        return Ok(());
    }
    let names: Vec<&str> = updates.iter().map(|(name, _)| *name).collect();
    let sql = format!(
        "UPDATE {table} SET {} WHERE {}",
        joined(&names, ", ", |c| format!("{c} = ?")),
        matching(key)
    );
    let arguments = bound(updates.iter().map(|(_, value)| *value).chain(key_of(key, values)?))?;
    db.prepare(&sql)?.execute(params_from_iter(arguments))?;
    Ok(())
}

pub(super) fn cannot_hold(error: &rusqlite::Error) -> bool {
    error
        .sqlite_error()
        .is_some_and(|error| error.extended_code.get() == rusqlite::ffi::SQLITE_CONSTRAINT_CHECK)
}

pub(super) fn reason(error: &rusqlite::Error) -> String {
    let message = if let rusqlite::Error::SqliteFailure(_, Some(message)) = error {
        message.clone()
    } else if let rusqlite::Error::SqlInputError { msg, .. } = error {
        msg.clone()
    } else {
        error.to_string()
    };
    message.split(')').next().unwrap_or_default().to_owned()
}

pub(super) fn key_of<'r>(key: &[&str], values: &'r Row) -> Result<Vec<&'r Json>, WritesError> {
    key.iter()
        .map(|name| {
            values
                .get(*name)
                .ok_or_else(|| WritesError::Check(format!("Key {name} is missing in the map.")))
        })
        .collect()
}

fn long_or_zero(value: Option<&Json>) -> i64 {
    match value {
        Some(Json::Number(n)) => n.as_i64(),
        Some(Json::String(text)) => text.parse().ok(),
        _ => None,
    }
    .unwrap_or(0)
}

fn exists(db: &Connection, table: &str, columns: &[&str], values: &[&Json]) -> Result<bool, WritesError> {
    let mut query = db.prepare(&format!("SELECT 1 FROM {table} WHERE {}", matching(columns)))?;
    let mut found = query.query(params_from_iter(bound(values.iter().copied())?))?;
    Ok(found.next()?.is_some())
}

pub(super) fn bound<'v>(values: impl IntoIterator<Item = &'v Json>) -> Result<Vec<Value>, WritesError> {
    let unexpected = |value: &Json| WritesError::Check(format!("Unexpected value {value} in the writes file."));
    values
        .into_iter()
        .map(|value| match value {
            Json::Null => Ok(Value::Null),
            Json::String(text) => Ok(Value::Text(text.clone())),
            Json::Number(n) => match (n.as_i64(), n.as_f64()) {
                (Some(whole), _) => Ok(Value::Integer(whole)),
                (None, Some(decimal)) => Ok(Value::Real(decimal)),
                (None, None) => Err(unexpected(value)),
            },
            Json::Object(held) => {
                let bytes = held.get(BYTES).and_then(Json::as_str).and_then(bytes);
                check(held.len() == 1, unexpected(value).to_string())?;
                bytes.map(Value::Blob).ok_or_else(|| unexpected(value))
            }
            Json::Bool(_) | Json::Array(_) => Err(unexpected(value)),
        })
        .collect()
}

fn bytes(hex: &str) -> Option<Vec<u8>> {
    let digits: Option<Vec<u8>> = hex
        .chars()
        .map(|digit| digit.to_digit(16).and_then(|digit| u8::try_from(digit).ok()))
        .collect();
    digits?
        .chunks(2)
        .map(|pair| match pair {
            [high, low] => Some(high << 4 | low),
            _ => None,
        })
        .collect()
}
