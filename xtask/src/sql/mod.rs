//! `cargo xtask sql-check`: every SQL statement written in the workspace's shipped Rust code prepares against a
//! database `wordperch_store::migrate` just made (M10, #270). A statement only a rarely taken path runs, misspelling a
//! column or naming a table a migration renamed, fails here instead of in a reader's request.
//!
//! [`scan`] finds the statements with `syn`: string literals and `concat!`s passed to rusqlite's statement-taking
//! calls (`prepare`, `prepare_cached`, `execute`, `execute_batch`, `query_row`, `query_one`, `query_row_and_then`),
//! the constants and local variables passed instead, and any other literal or `format!` that starts like SQL. A
//! `format!` whose holes are constants (`{COLUMNS}`, `notes::COLUMNS`), string literals, or local variables with a
//! known set of texts (`let others = if … { "" } else { "AND …" }`, `for (table, column) in [("…", "…"), …]`,
//! `vec!["?"; n].join(",")`) is written out too, and each of its variants is checked.
//!
//! Each statement is prepared as rusqlite prepares it: a call's statement must be one statement; `execute_batch`'s,
//! and SQL found outside a call (constants, arguments to the workspace's own helpers), are prepared one statement at
//! a time, running the `CREATE`, `DROP` and `ALTER` ones inside a savepoint undone afterwards, so later statements see
//! what earlier ones made. A `CREATE` of something the schema already holds counts as prepared.
//!
//! Statements built at run time from other values can't be prepared here: each such call is in [`allowed::BUILT`]
//! with the reason, and so is every statement that is meant not to prepare against the plain schema
//! ([`allowed::UNPREPARED`]). An entry nothing matches any more fails the check, so the lists stay true.

mod allowed;
mod finder;
mod scan;
mod template;

use std::time::Instant;

use anyhow::{Context, bail};
use rusqlite::fallible_iterator::FallibleIterator;
use wordperch_store::rusqlite::{self, Connection};

use crate::contract::root;
use scan::{Site, Statement};

pub(crate) fn check() -> anyhow::Result<()> {
    let started = Instant::now();
    let root = root();
    let found = scan::scan(&root)?;
    let folder = tempfile::Builder::new().prefix("wordperch-sql-check").tempdir()?;
    let (state, assets) = (folder.path().join("state"), folder.path().join("assets"));
    wordperch_store::migrate(&state, &assets).context("migrating a fresh database")?;
    let db = Connection::open(state.join(wordperch_store::DATABASE_FILE))?;
    let mut problems = Vec::new();
    let mut used_unprepared = vec![false; allowed::UNPREPARED.len()];
    for statement in &found.statements {
        let Err(error) = prepare(&db, statement) else { continue };
        if let Some(i) = allowed::UNPREPARED.iter().position(|a| a.matches_statement(statement)) {
            used_unprepared[i] = true;
            continue;
        }
        let problem = format!("{}: {error}", at(&statement.site));
        // A statement's variants may fail alike.
        if !problems.contains(&problem) {
            problems.push(problem);
        }
    }
    let mut used_built = vec![false; allowed::BUILT.len()];
    for call in &found.dynamic {
        if let Some(i) = allowed::BUILT.iter().position(|a| a.matches(&call.site)) {
            used_built[i] = true;
            continue;
        }
        problems.push(format!(
            "{}: `{}({})` takes a statement built at run time: add `{}` in {} to xtask/src/sql/allowed.rs \
             (BUILT) with the reason, or write the statement out",
            at(&call.site),
            call.method,
            call.argument,
            call.site.function,
            call.site.file,
        ));
    }
    stale(allowed::UNPREPARED, &used_unprepared, "UNPREPARED", &mut problems);
    stale(allowed::BUILT, &used_built, "BUILT", &mut problems);
    for problem in &problems {
        eprintln!("sql-check: {problem}");
    }
    if !problems.is_empty() {
        bail!("{} SQL problems", problems.len());
    }
    eprintln!(
        "sql-check: {} statements from {} source files prepare against a migrated database; {} calls build theirs \
         at run time (allowed) ({} ms)",
        found.statements.len(),
        found.files,
        found.dynamic.len(),
        started.elapsed().as_millis(),
    );
    Ok(())
}

fn at(site: &Site) -> String {
    format!("{}:{} (in {})", site.file, site.line, site.function)
}

fn stale(entries: &[allowed::Allowed], used: &[bool], list: &str, problems: &mut Vec<String>) {
    for (entry, _) in entries.iter().zip(used).filter(|(_, used)| !**used) {
        problems.push(format!(
            "{list} entry for `{}` in {} matches nothing any more: remove it",
            entry.function, entry.file
        ));
    }
}

/// Prepares `statement` as the code that runs it would, against `db`: SQLite's message and the line it points at.
fn prepare(db: &Connection, statement: &Statement) -> Result<(), String> {
    let result = if statement.batch {
        db.execute_batch("SAVEPOINT sql_check").map_err(|e| describe(&e))?;
        let result = batch(db, &statement.sql);
        db.execute_batch("ROLLBACK TO sql_check; RELEASE sql_check")
            .map_err(|e| describe(&e))?;
        result
    } else {
        db.prepare(&statement.sql).map(drop)
    };
    match result {
        Err(error) if !already_exists(&error) => Err(describe(&error)),
        _ => Ok(()),
    }
}

/// Prepares each statement in turn, running the ones that make or change the schema so later ones see it.
fn batch(db: &Connection, sql: &str) -> rusqlite::Result<()> {
    let mut statements = rusqlite::Batch::new(db, sql);
    while let Some(mut statement) = statements.next()? {
        let text = statement.expanded_sql().unwrap_or_default();
        if ["CREATE", "DROP", "ALTER"]
            .iter()
            .any(|ddl| text.trim_start().starts_with(ddl))
        {
            statement.raw_execute()?;
        }
    }
    Ok(())
}

/// SQLite refuses to prepare a `CREATE` of something that exists: the statement is sound, and the schema has it. The
/// rest of a batch after it isn't prepared (SQLite gives no position to go on from).
fn already_exists(error: &rusqlite::Error) -> bool {
    let (rusqlite::Error::SqlInputError { msg, .. } | rusqlite::Error::SqliteFailure(_, Some(msg))) = error else {
        return false;
    };
    msg.ends_with(" already exists")
        && ["table ", "index ", "view ", "trigger "]
            .iter()
            .any(|k| msg.starts_with(k))
}

fn describe(error: &rusqlite::Error) -> String {
    let rusqlite::Error::SqlInputError { msg, sql, offset, .. } = error else {
        return error.to_string();
    };
    let offset = usize::try_from(*offset).unwrap_or_default().min(sql.len());
    let start = sql[..offset].rfind('\n').map_or(0, |i| i + 1);
    let end = sql[offset..].find('\n').map_or(sql.len(), |i| offset + i);
    format!("{msg}, at: {}", sql.get(start..end).unwrap_or_default().trim())
}
