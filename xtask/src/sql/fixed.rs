use std::time::Duration;

use wordperch_store::rusqlite::backup::Backup;
use wordperch_store::rusqlite::{self, Connection, Statement, StatementStatus};

pub(super) fn writable_copy(db: &Connection) -> rusqlite::Result<Connection> {
    let mut copy = Connection::open_in_memory()?;
    Backup::new(db, &mut copy)?.run_to_completion(1_000, Duration::ZERO, None)?;
    wordperch_store::filing::register(&copy)?;
    Ok(copy)
}

fn run(statement: &mut Statement<'_>) {
    drop(statement.raw_query().next());
}

fn replans(statement: &Statement<'_>) -> i32 {
    statement.get_status(StatementStatus::RePrepare)
}

fn replanning_parameters(db: &Connection, sql: &str) -> rusqlite::Result<Vec<usize>> {
    let mut statement = db.prepare(sql)?;
    let parameters = 1..=statement.parameter_count();
    for parameter in parameters.clone() {
        statement.raw_bind_parameter(parameter, "a")?;
    }
    run(&mut statement);
    let mut found = Vec::new();
    for parameter in parameters {
        statement.raw_bind_parameter(parameter, "a")?;
        let before = replans(&statement);
        run(&mut statement);
        if replans(&statement) > before {
            found.push(parameter);
        }
    }
    Ok(found)
}

fn undone<T>(db: &Connection, work: impl FnOnce() -> rusqlite::Result<T>) -> rusqlite::Result<T> {
    db.execute_batch("SAVEPOINT fixed")?;
    let done = work();
    db.execute_batch("ROLLBACK TO fixed; RELEASE fixed")?;
    done
}

pub(super) fn conditional(db: &Connection) -> rusqlite::Result<Vec<String>> {
    db.prepare("SELECT name FROM sqlite_schema WHERE type='index' AND sql LIKE '% WHERE %' ORDER BY name")?
        .query_map([], |row| row.get(0))?
        .collect()
}

pub(super) fn at_fault<'a>(db: &Connection, indexes: &'a [String], sql: &str) -> rusqlite::Result<Option<&'a str>> {
    let replanning = undone(db, || replanning_parameters(db, sql))?;
    if replanning.is_empty() {
        return Ok(None);
    }
    for index in indexes.iter().filter(|index| !sql.contains(index.as_str())) {
        let without = undone(db, || {
            db.execute_batch(&format!("DROP INDEX \"{index}\""))?;
            replanning_parameters(db, sql)
        })?;
        if replanning.iter().any(|parameter| !without.contains(parameter)) {
            return Ok(Some(index));
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fault(index: &str, sql: &str) -> Option<String> {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE copy(id TEXT PRIMARY KEY, library TEXT NOT NULL, book TEXT, gone INTEGER)")
            .unwrap();
        db.execute_batch(index).unwrap();
        let indexes = conditional(&db).unwrap();
        at_fault(&db, &indexes, sql).unwrap().map(str::to_owned)
    }

    const BY_LIBRARY: &str = "SELECT id FROM copy WHERE library=? AND book=?";

    #[test]
    fn an_index_for_one_fixed_value_is_at_fault_where_that_column_is_bound() {
        let fixed = "CREATE INDEX folder_copy ON copy(book) WHERE library = 'folders'";
        assert_eq!(fault(fixed, BY_LIBRARY).as_deref(), Some("folder_copy"));
        let changed = "UPDATE copy SET gone=1 WHERE library=?";
        assert_eq!(fault(fixed, changed).as_deref(), Some("folder_copy"));
        let with_a_limit = "SELECT id FROM copy WHERE library=? ORDER BY id LIMIT ?";
        assert_eq!(fault(fixed, with_a_limit).as_deref(), Some("folder_copy"));
    }

    #[test]
    fn other_indexes_and_statements_are_not_at_fault() {
        let fixed = "CREATE INDEX folder_copy ON copy(book) WHERE library = 'folders'";
        assert_eq!(fault(fixed, "SELECT id FROM copy WHERE book=?"), None);
        assert_eq!(
            fault(fixed, "SELECT id FROM copy WHERE library='folders' AND book=?"),
            None
        );
        assert_eq!(fault("CREATE INDEX plain ON copy(book, library)", BY_LIBRARY), None);
        let present = "CREATE INDEX missing ON copy(book) WHERE gone IS NOT NULL";
        assert_eq!(fault(present, BY_LIBRARY), None);
        assert_eq!(fault(fixed, "SELECT id FROM copy WHERE book=? LIMIT ?"), None);
    }
}
