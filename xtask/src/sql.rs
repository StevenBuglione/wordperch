mod allowed;
mod finder;
mod fixed;
mod scan;
mod template;

use std::io::Write as _;
use std::time::Instant;

use anyhow::{Context, bail};
use rusqlite::fallible_iterator::FallibleIterator;
use wordperch_store::rusqlite::{self, Connection};

use crate::contract::root;
use scan::{Cost, Found, Site, Statement};

const ON_REQUESTS: &[&str] = &["crates/accounts/src/", "crates/library/src/", "crates/reading/src/"];
const PLANNED: &[&str] = &["SELECT", "WITH", "INSERT", "UPDATE", "DELETE"];

pub(crate) fn check() -> anyhow::Result<()> {
    let started = Instant::now();
    let root = root();
    let found = scan::scan(&root)?;
    let folder = tempfile::Builder::new().prefix("wordperch-sql-check").tempdir()?;
    let (state, assets) = (folder.path().join("state"), folder.path().join("assets"));
    wordperch_store::migrate(&state, &assets).context("migrating a fresh database")?;
    let db = Connection::open(state.join(wordperch_store::DATABASE_FILE))?;
    wordperch_store::filing::register(&db)?;
    let records = std::fs::read_to_string(root.join("crates/telemetry/schema.sql"))?;
    db.execute_batch(&records)
        .context("the diagnostics file's own schema")?;
    let mut problems = Vec::new();
    let mut used_unprepared = vec![false; allowed::UNPREPARED.len()];
    for statement in &found.statements {
        let Err(error) = prepare(&db, statement) else { continue };
        if let Some(slot) = allowed::UNPREPARED
            .iter()
            .position(|a| a.matches_statement(statement))
            .and_then(|i| used_unprepared.get_mut(i))
        {
            *slot = true;
            continue;
        }
        let problem = format!("{}: {error}", at(&statement.site));
        if !problems.contains(&problem) {
            problems.push(problem);
        }
    }
    let mut used_built = vec![false; allowed::BUILT.len()];
    for call in &found.dynamic {
        if let Some(slot) = allowed::BUILT
            .iter()
            .position(|a| a.matches(&call.site))
            .and_then(|i| used_built.get_mut(i))
        {
            *slot = true;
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
    replanned(&found, &mut problems);
    fixed_indexes(&db, &found, &mut problems).context("running each statement with and without the partial indexes")?;
    stale(allowed::UNPREPARED, &used_unprepared, "UNPREPARED", &mut problems);
    stale(allowed::BUILT, &used_built, "BUILT", &mut problems);
    unexplained(allowed::UNPREPARED, "UNPREPARED", &mut problems);
    unexplained(allowed::BUILT, "BUILT", &mut problems);
    for problem in &problems {
        writeln!(std::io::stderr(), "sql-check: {problem}")?;
    }
    if !problems.is_empty() {
        bail!("{} SQL problems", problems.len());
    }
    writeln!(
        std::io::stderr(),
        "sql-check: {} statements from {} source files prepare against a migrated database; {} calls build theirs \
         at run time (allowed) ({} ms)",
        found.statements.len(),
        found.files,
        found.dynamic.len(),
        started.elapsed().as_millis(),
    )?;
    Ok(())
}

fn replanned(found: &Found, problems: &mut Vec<String>) {
    let mut used = vec![false; allowed::REPLANNED.len()];
    for call in &found.replanned {
        if !ON_REQUESTS.iter().any(|folder| call.site.file.starts_with(folder)) {
            continue;
        }
        if let Some(slot) = allowed::REPLANNED
            .iter()
            .position(|a| a.matches(&call.site))
            .and_then(|i| used.get_mut(i))
        {
            *slot = true;
            continue;
        }
        let instead = match call.cost {
            Cost::NotKept => "is planned again on every call: use prepare_cached or query_row_cached",
            Cost::BoundLimit => {
                "is planned again whenever its LIMIT is bound: write the number into it with format!(\"… LIMIT {most}\")"
            }
        };
        problems.push(format!(
            "{}: this statement {instead}, or add `{}` to xtask/src/sql/allowed.rs (REPLANNED) with the reason",
            at(&call.site),
            call.site.function,
        ));
    }
    stale(allowed::REPLANNED, &used, "REPLANNED", problems);
    unexplained(allowed::REPLANNED, "REPLANNED", problems);
}

fn fixed_indexes(db: &Connection, found: &Found, problems: &mut Vec<String>) -> rusqlite::Result<()> {
    let db = &fixed::writable_copy(db)?;
    let indexes = fixed::conditional(db)?;
    let planned = |sql: &str| PLANNED.iter().any(|verb| sql.trim_start().starts_with(verb));
    for statement in found.statements.iter().filter(|s| !s.batch && planned(&s.sql)) {
        if db.prepare(&statement.sql).is_err() {
            continue;
        }
        let Some(index) = fixed::at_fault(db, &indexes, &statement.sql)? else {
            continue;
        };
        problems.push(format!(
            "{}: SQLite plans this statement again on every run, because the index `{index}` holds only one fixed \
             value of a column that is bound here: give the index that column instead of a condition",
            at(&statement.site)
        ));
    }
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

fn unexplained(entries: &[allowed::Allowed], list: &str, problems: &mut Vec<String>) {
    for entry in entries.iter().filter(|entry| !entry.explained()) {
        problems.push(format!(
            "{list} entry for `{}` in {} gives no reason: say why the statement cannot be checked",
            entry.function, entry.file
        ));
    }
}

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
