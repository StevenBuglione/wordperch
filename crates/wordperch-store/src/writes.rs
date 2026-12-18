//! What readers wrote after a snapshot, so a rollback to that snapshot can take it back (#11): the Kotlin server's
//! `ops/WritesSince.kt`, behind `backup export-since` and `backup import-writes`.
//!
//! [`export_since`] compares a server's database with a snapshot of the same installation and writes every reader
//! row that is new or changed since, and every one removed, to a JSON file. It reads both read-only and never
//! migrates them, so a build can export from a database another build made. [`import_writes`] replays the file on
//! the restored server in one transaction. Where both sides changed the same thing, the newer value stays; a row
//! whose reader, book, edition or note the server doesn't have is skipped.
//!
//! Every statement, check, message and count is Kotlin's, in its order. The file is the one Kotlin writes, byte for
//! byte but for `exportedAt`, so each server imports what the other exported (`tests/integration/writes_since.py`).

use std::cmp::Ordering;
use std::collections::{BTreeSet, HashMap};
use std::fs::{self, OpenOptions};
use std::io::{self, Write as _};
use std::os::unix::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};

use rusqlite::types::Value;
use rusqlite::{Connection, OpenFlags, params_from_iter};
use serde::Deserialize;
use serde_json::{Map, Value as Json};

use crate::error::StoreError;
use crate::migrate::normalized;
use crate::snapshot::{self, SnapshotError, is_regular};
use crate::store::{DATABASE_FILE, Store};

/// One reader row: its columns in the order Kotlin selects them, as JSON values.
pub type Row = Map<String, Json>;

/// The writes file (Kotlin's `WritesSince`).
#[derive(Debug, Clone, PartialEq)]
pub struct WritesSince {
    /// Always 1.
    pub format: i32,
    /// The installation both databases belong to.
    pub installation: String,
    /// The snapshot's newest migration.
    pub snapshot_schema: i32,
    /// The server's newest migration.
    pub source_schema: i32,
    /// When it was exported, as Java's `Instant.toString()` writes it.
    pub exported_at: String,
    /// Each kind the server's database has a table for, in replay order.
    pub kinds: Vec<(&'static str, Changes)>,
}

/// Rows as they are on the newer side, and rows as they were in the snapshot before a reader removed them.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Changes {
    #[serde(default)]
    pub changed: Vec<Row>,
    #[serde(default)]
    pub removed: Vec<Row>,
}

/// What an import did, per kind (Kotlin's `ImportedWrites`). Each list keeps the order its names first came up in;
/// a skip names its kind and why.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ImportedWrites {
    pub applied: Counts,
    pub kept_newer: Counts,
    pub removed: Counts,
    pub skipped: Counts,
}

/// Counts by name, in the order the names first came up.
pub type Counts = Vec<(String, usize)>;

/// The writes file as `import-writes` reads it: every field Kotlin's has, and no other.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct WritesFile {
    format: i32,
    installation: String,
    #[expect(dead_code, reason = "read only to refuse a file without it, as Kotlin does")]
    snapshot_schema: i32,
    #[expect(dead_code, reason = "read only to refuse a file without it, as Kotlin does")]
    source_schema: i32,
    #[expect(dead_code, reason = "read only to refuse a file without it, as Kotlin does")]
    exported_at: String,
    kinds: HashMap<String, Changes>,
}

/// Why an export or import failed. Each message is Kotlin's for the same failure, where it has its own; the command
/// prints it after "WordPerch could not start or run the command: " and exits with 1.
#[derive(Debug, thiserror::Error)]
pub enum WritesError {
    /// A check failed (Kotlin's `require`, or a missing value).
    #[error("{0}")]
    Check(String),
    /// The snapshot folder failed `backup verify`.
    #[error(transparent)]
    Snapshot(#[from] SnapshotError),
    /// SQLite failed.
    #[error("{0}")]
    Sqlite(#[from] rusqlite::Error),
    /// The store's transaction could not start or commit.
    #[error(transparent)]
    Store(#[from] StoreError),
    /// A file could not be read or written.
    #[error("{0}")]
    Io(#[from] io::Error),
    /// The writes file isn't one `export-since` wrote.
    #[error("{0}")]
    Json(#[from] serde_json::Error),
}

fn check(ok: bool, message: impl Into<String>) -> Result<(), WritesError> {
    if ok {
        Ok(())
    } else {
        Err(WritesError::Check(message.into()))
    }
}

/// One kind of reader data. `newer` orders two versions of a row, newest last; without it rows are only ever added.
/// A removed row is taken away only if the target still has it exactly as the snapshot did.
struct Kind {
    name: &'static str,
    table: &'static str,
    key: &'static [&'static str],
    columns: &'static [&'static str],
    newer: &'static [&'static str],
    removable: bool,
    /// Columns naming a row of another table that must be on the server, after the reader, book and edition.
    requires: &'static [(&'static str, &'static str)],
}

impl Kind {
    fn requires(&self) -> impl Iterator<Item = &(&'static str, &'static str)> {
        const ALWAYS: [(&str, &str); 3] = [
            ("principal_id", "library_reader"),
            ("book_id", "library_series"),
            ("edition_id", "reading_edition"),
        ];
        ALWAYS.iter().chain(self.requires)
    }
}

const fn kind(name: &'static str, table: &'static str, key: &'static [&'static str]) -> Kind {
    Kind {
        name,
        table,
        key,
        columns: &[],
        newer: &[],
        removable: false,
        requires: &[],
    }
}

/// In replay order: a note comes before its revisions and its flashcard review.
const KINDS: [Kind; 15] = [
    Kind {
        columns: &["href", "utf16_offset", "revision", "saved_at", "saved_by"],
        newer: &["saved_at", "revision"],
        ..kind("places", "reading_checkpoint", &["principal_id", "edition_id"])
    },
    Kind {
        columns: &["end_utf16"],
        newer: &["end_utf16"],
        ..kind(
            "coverage",
            "confirmed_reading_range",
            &["principal_id", "edition_id", "href", "start_utf16"],
        )
    },
    Kind {
        columns: &[
            "principal_id",
            "book_id",
            "edition_id",
            "href",
            "start_offset",
            "end_offset",
            "quote",
            "body",
            "chapter",
            "created_at",
            "updated_at",
            "placement",
            "revision",
        ],
        newer: &["updated_at", "revision"],
        removable: true,
        ..kind("notes", "reader_note", &["id"])
    },
    Kind {
        columns: &[
            "principal_id",
            "edition_id",
            "href",
            "start_offset",
            "end_offset",
            "quote",
            "body",
            "chapter",
            "reason",
            "absorbed",
            "created_at",
        ],
        requires: &[("note_id", "reader_note")],
        ..kind("note revisions", "reader_note_revision", &["note_id", "revision"])
    },
    Kind {
        columns: &[
            "principal_id",
            "book_id",
            "edition_id",
            "href",
            "start_offset",
            "end_offset",
            "quote",
            "body",
            "chapter",
            "from_device",
            "created_at",
        ],
        removable: true,
        ..kind("drafts", "note_draft", &["id"])
    },
    Kind {
        columns: &[
            "principal_id",
            "book_id",
            "edition_id",
            "href",
            "utf16_offset",
            "excerpt",
            "chapter",
            "created_at",
        ],
        removable: true,
        ..kind("bookmarks", "reader_bookmark", &["id"])
    },
    Kind {
        columns: &["at"],
        newer: &["at"],
        removable: true,
        ..kind("book marks", "reader_book_mark", &["principal_id", "book_id", "mark"])
    },
    Kind {
        columns: &["rating", "at"],
        newer: &["at"],
        removable: true,
        ..kind("ratings", "reader_book_rating", &["principal_id", "book_id"])
    },
    Kind {
        columns: &["source"],
        removable: true,
        ..kind(
            "finished books",
            "reader_finish_event",
            &["principal_id", "book_id", "at"],
        )
    },
    Kind {
        columns: &["millis", "words"],
        newer: &["millis", "words"],
        ..kind(
            "reading time",
            "reader_reading_time",
            &["principal_id", "book_id", "hour"],
        )
    },
    Kind {
        columns: &["books_per_year", "minutes_per_day", "revision", "updated_at"],
        newer: &["revision"],
        removable: true,
        ..kind("reading goals", "reader_reading_goal", &["principal_id"])
    },
    Kind {
        columns: &[
            "principal_id",
            "edition_id",
            "href",
            "source_job",
            "content",
            "created_at",
            "original_reflection",
        ],
        ..kind("study notes", "saved_study_note", &["id"])
    },
    Kind {
        columns: &["reflection", "operation", "request", "created_at", "undone_from"],
        requires: &[("note_id", "saved_study_note")],
        ..kind("study note revisions", "study_note_revision", &["note_id", "revision"])
    },
    Kind {
        columns: &["edition_id", "revision", "state"],
        newer: &["revision"],
        ..kind("study", "reader_study", &["principal_id", "book_id"])
    },
    Kind {
        columns: &["principal_id", "note_revision", "revision", "streak", "due_at"],
        newer: &["revision"],
        requires: &[("note_id", "reader_note")],
        ..kind("card reviews", "ai_card_review", &["note_id"])
    },
];

/// What a skipped row's missing parent is called.
fn thing(table: &str) -> &'static str {
    match table {
        "library_reader" => "reader",
        "library_series" => "book",
        "reading_edition" => "edition",
        "reader_note" => "note",
        _ => "study note",
    }
}

impl WritesSince {
    /// The kind called `name`, if the export has it.
    pub fn kind(&self, name: &str) -> Option<&Changes> {
        self.kinds
            .iter()
            .find(|(kind, _)| *kind == name)
            .map(|(_, changes)| changes)
    }

    /// The line `export-since` prints: each kind's counts, in compact JSON.
    pub fn summary(&self) -> String {
        let kinds: Map<String, Json> = self
            .kinds
            .iter()
            .map(|(name, changes)| {
                let counts = serde_json::json!({"changed": changes.changed.len(), "removed": changes.removed.len()});
                ((*name).to_owned(), counts)
            })
            .collect();
        Json::Object(kinds).to_string()
    }

    /// The file's text, as kotlinx writes it with `prettyPrint`, with its final line break. A list that is empty is
    /// left out, as a default value is.
    pub fn to_text(&self) -> String {
        let kinds: Map<String, Json> = self
            .kinds
            .iter()
            .map(|(name, changes)| {
                let mut lists = Map::new();
                for (list, rows) in [("changed", &changes.changed), ("removed", &changes.removed)] {
                    if !rows.is_empty() {
                        lists.insert(list.to_owned(), rows.iter().cloned().map(Json::Object).collect());
                    }
                }
                ((*name).to_owned(), Json::Object(lists))
            })
            .collect();
        let mut file = Map::new();
        file.insert("format".into(), self.format.into());
        file.insert("installation".into(), self.installation.clone().into());
        file.insert("snapshotSchema".into(), self.snapshot_schema.into());
        file.insert("sourceSchema".into(), self.source_schema.into());
        file.insert("exportedAt".into(), self.exported_at.clone().into());
        file.insert("kinds".into(), Json::Object(kinds));
        let mut text = String::new();
        pretty(&mut text, &Json::Object(file), 0);
        text.push('\n');
        text
    }
}

impl ImportedWrites {
    /// The line `import-writes` prints, in compact JSON.
    pub fn to_json(&self) -> String {
        let counts = |list: &Counts| -> Json {
            Json::Object(
                list.iter()
                    .map(|(name, count)| (name.clone(), (*count).into()))
                    .collect(),
            )
        };
        serde_json::json!({
            "applied": counts(&self.applied),
            "keptNewer": counts(&self.kept_newer),
            "removed": counts(&self.removed),
            "skipped": counts(&self.skipped),
        })
        .to_string()
    }
}

fn add(counts: &mut Counts, name: impl Into<String>, count: usize) {
    if count == 0 {
        return;
    }
    let name = name.into();
    match counts.iter_mut().find(|(known, _)| *known == name) {
        Some((_, total)) => *total += count,
        None => counts.push((name, count)),
    }
}

/// `value` as kotlinx's `prettyPrint` writes it: four spaces, `": "` between a key and its value, `[]` and `{}` for
/// an empty list or object, and a `Double` as Java's `Double.toString` writes it.
fn pretty(out: &mut String, value: &Json, depth: usize) {
    let (open, close, items): (char, char, Vec<(Option<&String>, &Json)>) = match value {
        Json::Object(map) if !map.is_empty() => ('{', '}', map.iter().map(|(k, v)| (Some(k), v)).collect()),
        Json::Array(list) if !list.is_empty() => ('[', ']', list.iter().map(|v| (None, v)).collect()),
        Json::Object(_) => return out.push_str("{}"),
        Json::Array(_) => return out.push_str("[]"),
        Json::Number(n) if n.is_f64() => {
            return out.push_str(&wordperch_domain::java::double_to_string(
                n.as_f64().unwrap_or_default(),
            ));
        }
        scalar => return out.push_str(&scalar.to_string()),
    };
    out.push(open);
    for (index, (key, item)) in items.into_iter().enumerate() {
        out.push_str(if index == 0 { "\n" } else { ",\n" });
        out.push_str(&"    ".repeat(depth + 1));
        if let Some(key) = key {
            out.push_str(&Json::String(key.clone()).to_string());
            out.push_str(": ");
        }
        pretty(out, item, depth + 1);
    }
    out.push('\n');
    out.push_str(&"    ".repeat(depth));
    out.push(close);
}

/// A WordPerch snapshot folder (checked as `backup verify` checks it), a household snapshot (its `data/state`), or
/// a database file.
fn snapshot_database(snapshot: &Path) -> Result<PathBuf, WritesError> {
    let household = snapshot.join("data/state").join(DATABASE_FILE);
    if is_regular(&snapshot.join(DATABASE_FILE)) {
        snapshot::verify(snapshot)?;
        Ok(snapshot.join(DATABASE_FILE))
    } else if is_regular(&household) {
        Ok(household)
    } else if is_regular(snapshot) {
        Ok(snapshot.to_owned())
    } else {
        Err(WritesError::Check(
            "Name a snapshot folder or its database file.".into(),
        ))
    }
}

/// `backup export-since`: the reader writes in the server's database in `state` since `snapshot`, written to
/// `destination`, a new file readable only by its owner. `exported_at` is the time to record, as Java's
/// `Instant.toString()` writes it.
pub fn export_since(
    state: &Path,
    snapshot: &Path,
    destination: &Path,
    exported_at: &dyn Fn() -> String,
) -> Result<WritesSince, WritesError> {
    let target = normalized(&std::path::absolute(destination)?);
    check(
        fs::symlink_metadata(&target).is_err(),
        "Choose a new file for the writes.",
    )?;
    let live = state.join(DATABASE_FILE);
    check(
        is_regular(&live),
        format!("No WordPerch database in {}.", state.display()),
    )?;
    let earlier = std::path::absolute(snapshot_database(snapshot)?)?;
    let writes = read_writes(&live, &earlier, exported_at)?;
    publish(&target, &writes.to_text())?;
    Ok(writes)
}

fn read_writes(live: &Path, earlier: &Path, exported_at: &dyn Fn() -> String) -> Result<WritesSince, WritesError> {
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let db = Connection::open_with_flags(live, flags)?;
    db.execute_batch("PRAGMA query_only=ON")?;
    db.execute("ATTACH DATABASE ?1 AS snap", [earlier.to_string_lossy()])?;
    for (schema, side) in [("main", "server"), ("snap", "snapshot")] {
        check(
            single(&db, &format!("PRAGMA {schema}.integrity_check"))? == "ok",
            format!("SQLite integrity check failed for the {side}."),
        )?;
    }
    let installation = single(&db, "SELECT id FROM main.installation")?;
    check(
        installation == single(&db, "SELECT id FROM snap.installation")?,
        "The snapshot belongs to another installation.",
    )?;
    let snapshot_schema = schema_of(&db, "snap")?;
    let source_schema = schema_of(&db, "main")?;
    let exported_at = exported_at();
    let mut kinds = Vec::new();
    for kind in &KINDS {
        if let Some(changes) = changes_since(&db, kind)? {
            kinds.push((kind.name, changes));
        }
    }
    Ok(WritesSince {
        format: 1,
        installation,
        snapshot_schema,
        source_schema,
        exported_at,
        kinds,
    })
}

/// Writes `text` to a hidden file beside `target`, readable only by its owner, and moves it there in one step.
fn publish(target: &Path, text: &str) -> Result<(), WritesError> {
    let parent = target.parent().unwrap_or(Path::new("/"));
    let (staging, mut file) = loop {
        let mut number = [0u8; 8];
        getrandom::fill(&mut number).map_err(|e| io::Error::other(e.to_string()))?;
        let staging = parent.join(format!(".wordperch-writes-{}.json", u64::from_le_bytes(number)));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&staging)
        {
            Ok(file) => break (staging, file),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error.into()),
        }
    };
    let written = file
        .write_all(text.as_bytes())
        .and_then(|()| fs::rename(&staging, target));
    if written.is_err() {
        let _ = fs::remove_file(&staging);
    }
    Ok(written?)
}

/// Rows new or changed in `main` since `snap`, and rows of `snap` that `main` no longer has. `None` if the server
/// has no such table.
fn changes_since(db: &Connection, kind: &Kind) -> Result<Option<Changes>, WritesError> {
    let live = columns_of(db, "main", kind.table)?;
    if live.is_empty() {
        return Ok(None);
    }
    let columns: Vec<&str> = kind
        .key
        .iter()
        .chain(kind.columns)
        .copied()
        .filter(|c| live.contains(*c))
        .collect();
    let earlier = columns_of(db, "snap", kind.table)?;
    let shared: Vec<&str> = columns.iter().copied().filter(|c| earlier.contains(*c)).collect();
    let table = kind.table;
    let changed = if earlier.is_empty() {
        rows(db, &format!("SELECT {} FROM main.{table}", columns.join(", ")))?
    } else {
        rows(
            db,
            &format!(
                "SELECT {} FROM main.{table} l WHERE NOT EXISTS (SELECT 1 FROM snap.{table} s WHERE {})",
                joined(&columns, ", ", |c| format!("l.{c} AS {c}")),
                joined(&shared, " AND ", |c| format!("s.{c} IS l.{c}")),
            ),
        )?
    };
    let removed = if !kind.removable || earlier.is_empty() {
        Vec::new()
    } else {
        rows(
            db,
            &format!(
                "SELECT {} FROM snap.{table} s WHERE NOT EXISTS (SELECT 1 FROM main.{table} l WHERE {})",
                joined(&shared, ", ", |c| format!("s.{c} AS {c}")),
                joined(kind.key, " AND ", |c| format!("l.{c} IS s.{c}")),
            ),
        )?
    };
    Ok(Some(Changes { changed, removed }))
}

fn joined(columns: &[&str], separator: &str, each: impl Fn(&str) -> String) -> String {
    columns.iter().map(|c| each(c)).collect::<Vec<_>>().join(separator)
}

fn rows(db: &Connection, sql: &str) -> Result<Vec<Row>, WritesError> {
    let mut statement = db.prepare(sql)?;
    let names: Vec<String> = statement.column_names().map(str::to_owned).collect();
    let mut found = statement.query([])?;
    let mut rows = Vec::new();
    while let Some(row) = found.next()? {
        let mut object = Map::new();
        for (index, name) in names.iter().enumerate() {
            let value = match row.get::<_, Value>(index)? {
                Value::Null => Json::Null,
                Value::Integer(n) => n.into(),
                Value::Text(text) => text.into(),
                Value::Real(x) => serde_json::Number::from_f64(x)
                    .map(Json::Number)
                    .ok_or_else(|| WritesError::Check(format!("Unexpected Double {x} in {name}.")))?,
                Value::Blob(_) => return Err(WritesError::Check(format!("Unexpected byte[] in {name}."))),
            };
            object.insert(name.clone(), value);
        }
        rows.push(object);
    }
    Ok(rows)
}

fn columns_of(db: &Connection, schema: &str, table: &str) -> Result<BTreeSet<String>, WritesError> {
    let mut statement = db.prepare(&format!("PRAGMA {schema}.table_info({table})"))?;
    let names = statement.query_map([], |row| row.get::<_, String>("name"))?;
    Ok(names.collect::<Result<_, _>>()?)
}

/// The first column of the first row, as JDBC's `getString` reads it.
fn single(db: &Connection, sql: &str) -> Result<String, WritesError> {
    let mut statement = db.prepare(sql)?;
    let mut rows = statement.query([])?;
    let value = match rows.next()? {
        Some(row) => row.get::<_, Value>(0)?,
        None => Value::Null,
    };
    match value {
        Value::Integer(n) => Ok(n.to_string()),
        Value::Real(x) => Ok(wordperch_domain::java::double_to_string(x)),
        Value::Text(text) => Ok(text),
        Value::Blob(bytes) => Ok(String::from_utf8_lossy(&bytes).into_owned()),
        Value::Null => Err(WritesError::Check(format!("Missing {sql}"))),
    }
}

fn schema_of(db: &Connection, schema: &str) -> Result<i32, WritesError> {
    let version = single(
        db,
        &format!(
            "SELECT CAST(version AS INTEGER) FROM {schema}.flyway_schema_history WHERE success=1 ORDER BY installed_rank DESC LIMIT 1"
        ),
    )?;
    version
        .parse()
        .map_err(|_| WritesError::Check(format!("For input string: \"{version}\"")))
}

/// `backup import-writes`: replays the writes file `file` on `store`, a database [`crate::migrate`] has brought to
/// this build's schema, in one transaction.
pub fn import_writes(store: &Store, file: &Path) -> Result<ImportedWrites, WritesError> {
    let size = fs::symlink_metadata(file)
        .ok()
        .filter(fs::Metadata::is_file)
        .map(|m| m.len());
    check(
        size.is_some_and(|size| (1..=512_000_000).contains(&size)),
        "Name the writes file that export-since made.",
    )?;
    let writes: WritesFile = serde_json::from_str(&fs::read_to_string(file)?)?;
    check(
        writes.format == 1,
        format!("This build reads writes format 1, not {}.", writes.format),
    )?;
    store.write(|tx| replay_all(tx, &writes))
}

fn replay_all(db: &Connection, writes: &WritesFile) -> Result<ImportedWrites, WritesError> {
    check(
        single(db, "SELECT id FROM installation")? == writes.installation,
        "These writes come from another installation.",
    )?;
    let mut counts = ImportedWrites::default();
    for kind in &KINDS {
        let Some(changes) = writes.kinds.get(kind.name) else {
            continue;
        };
        let columns = columns_of(db, "main", kind.table)?;
        if columns.is_empty() || !kind.key.iter().all(|key| columns.contains(*key)) {
            let why = format!("{}: this build has nowhere to keep them", kind.name);
            add(&mut counts.skipped, why, changes.changed.len() + changes.removed.len());
            continue;
        }
        let known = |row: &Row| -> Row {
            row.iter()
                .filter(|(name, _)| columns.contains(name.as_str()))
                .map(|(name, value)| (name.clone(), value.clone()))
                .collect()
        };
        for row in &changes.changed {
            replay_changed(db, kind, &known(row), &mut counts)?;
        }
        for row in &changes.removed {
            replay_removed(db, kind, &known(row), &mut counts)?;
        }
    }
    Ok(counts)
}

fn replay_changed(db: &Connection, kind: &Kind, values: &Row, counts: &mut ImportedWrites) -> Result<(), WritesError> {
    for &(column, table) in kind.requires() {
        if let Some(value) = values.get(column)
            && !value.is_null()
            && !exists(db, table, &["id"], &[value])?
        {
            add(
                &mut counts.skipped,
                format!("{}: its {} is not on this server", kind.name, thing(table)),
                1,
            );
            return Ok(());
        }
    }
    db.execute_batch("SAVEPOINT replay")?;
    match replay(db, kind, values) {
        Ok(outcome) => {
            match outcome {
                Replay::Applied => add(&mut counts.applied, kind.name, 1),
                Replay::KeptNewer => add(&mut counts.kept_newer, kind.name, 1),
                Replay::Same => {}
            }
            db.execute_batch("RELEASE replay")?;
        }
        Err(WritesError::Sqlite(refused)) => {
            db.execute_batch("ROLLBACK TO replay; RELEASE replay")?;
            let why = format!("{}: refused by the database ({})", kind.name, reason(&refused));
            add(&mut counts.skipped, why, 1);
        }
        Err(other) => return Err(other),
    }
    Ok(())
}

/// The part of the JDBC message in its parentheses, which is SQLite's own message, up to its first `)`.
fn reason(error: &rusqlite::Error) -> String {
    let message = match error {
        rusqlite::Error::SqliteFailure(_, Some(message)) => message.clone(),
        rusqlite::Error::SqlInputError { msg, .. } => msg.clone(),
        other => other.to_string(),
    };
    message.split(')').next().unwrap_or_default().to_owned()
}

fn replay_removed(db: &Connection, kind: &Kind, values: &Row, counts: &mut ImportedWrites) -> Result<(), WritesError> {
    let names: Vec<&str> = values.keys().map(String::as_str).collect();
    let sql = format!(
        "DELETE FROM {} WHERE {}",
        kind.table,
        joined(&names, " AND ", |c| format!("{c} IS ?"))
    );
    let mut delete = db.prepare(&sql)?;
    let gone = delete.execute(params_from_iter(bound(values.values())?))?;
    if gone > 0 {
        add(&mut counts.removed, kind.name, gone);
    } else if exists(db, kind.table, kind.key, &key_of(kind, values)?)? {
        add(&mut counts.kept_newer, kind.name, 1);
    }
    Ok(())
}

enum Replay {
    Applied,
    KeptNewer,
    Same,
}

fn replay(db: &Connection, kind: &Kind, values: &Row) -> Result<Replay, WritesError> {
    let key = key_of(kind, values)?;
    let order = kind.newer;
    let wanted = if order.is_empty() {
        "1".to_owned()
    } else {
        joined(order, ", ", |c| format!("CAST(coalesce({c}, 0) AS INTEGER)"))
    };
    let matching = joined(kind.key, " AND ", |c| format!("{c} IS ?"));
    let mut query = db.prepare(&format!("SELECT {wanted} FROM {} WHERE {matching}", kind.table))?;
    let mut found = query.query(params_from_iter(bound(key.iter().copied())?))?;
    let existing: Option<Vec<i64>> = match found.next()? {
        Some(row) => Some((0..order.len()).map(|i| row.get(i)).collect::<Result<_, _>>()?),
        None => None,
    };
    let Some(existing) = existing else {
        let names: Vec<&str> = values.keys().map(String::as_str).collect();
        let sql = format!(
            "INSERT INTO {}({}) VALUES({})",
            kind.table,
            names.join(", "),
            vec!["?"; names.len()].join(", ")
        );
        db.prepare(&sql)?.execute(params_from_iter(bound(values.values())?))?;
        return Ok(Replay::Applied);
    };
    if order.is_empty() {
        return Ok(Replay::Same);
    }
    let incoming = order.iter().map(|c| long_or_zero(values.get(*c)));
    match incoming.zip(&existing).map(|(a, b)| a.cmp(b)).find(|o| o.is_ne()) {
        Some(Ordering::Less) => return Ok(Replay::KeptNewer),
        None | Some(Ordering::Equal) => return Ok(Replay::Same),
        Some(Ordering::Greater) => {}
    }
    let updates: Vec<(&str, &Json)> = values
        .iter()
        .filter(|(name, _)| !kind.key.contains(&name.as_str()))
        .map(|(name, value)| (name.as_str(), value))
        .collect();
    let names: Vec<&str> = updates.iter().map(|(name, _)| *name).collect();
    let sql = format!(
        "UPDATE {} SET {} WHERE {matching}",
        kind.table,
        joined(&names, ", ", |c| format!("{c} = ?"))
    );
    let arguments = bound(updates.iter().map(|(_, value)| *value).chain(key.iter().copied()))?;
    db.prepare(&sql)?.execute(params_from_iter(arguments))?;
    Ok(Replay::Applied)
}

/// The row's key values, as Kotlin's `getValue` takes them.
fn key_of<'a>(kind: &Kind, values: &'a Row) -> Result<Vec<&'a Json>, WritesError> {
    kind.key
        .iter()
        .map(|name| {
            values
                .get(*name)
                .ok_or_else(|| WritesError::Check(format!("Key {name} is missing in the map.")))
        })
        .collect()
}

/// kotlinx's `longOrNull` of a value, or 0: a whole number, or a string holding one.
fn long_or_zero(value: Option<&Json>) -> i64 {
    match value {
        Some(Json::Number(n)) => n.as_i64(),
        Some(Json::String(text)) => text.parse().ok(),
        _ => None,
    }
    .unwrap_or(0)
}

fn exists(db: &Connection, table: &str, columns: &[&str], values: &[&Json]) -> Result<bool, WritesError> {
    let sql = format!(
        "SELECT 1 FROM {table} WHERE {}",
        joined(columns, " AND ", |c| format!("{c} IS ?"))
    );
    let mut query = db.prepare(&sql)?;
    let mut found = query.query(params_from_iter(bound(values.iter().copied())?))?;
    Ok(found.next()?.is_some())
}

/// Each value as Kotlin binds it: text, a whole number, a decimal or `NULL`. Anything else isn't a column's value.
fn bound<'a>(values: impl IntoIterator<Item = &'a Json>) -> Result<Vec<Value>, WritesError> {
    values
        .into_iter()
        .map(|value| match value {
            Json::Null => Ok(Value::Null),
            Json::String(text) => Ok(Value::Text(text.clone())),
            Json::Number(n) => match (n.as_i64(), n.as_f64()) {
                (Some(whole), _) => Ok(Value::Integer(whole)),
                (None, Some(decimal)) => Ok(Value::Real(decimal)),
                (None, None) => Err(WritesError::Check(format!(
                    "Unexpected value {value} in the writes file."
                ))),
            },
            other => Err(WritesError::Check(format!(
                "Unexpected value {other} in the writes file."
            ))),
        })
        .collect()
}
