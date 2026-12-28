use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use anyhow::Result;
use rusqlite::Connection;
use rusqlite::trace::{TraceEvent, TraceEventCodes};

pub fn change_before<T>(
    at: usize,
    database: &Path,
    change: impl FnOnce(&mut Connection) + Send + 'static,
    ask: impl FnOnce(&Connection) -> T,
) -> Result<Option<T>> {
    let mut asked = Connection::open(database)?;
    let mut elsewhere = Connection::open(database)?;
    let waiting = Arc::new(Mutex::new(Some(change)));
    let landing = Arc::clone(&waiting);
    let mut begun = 0;
    let on_each = move |event: TraceEvent<'_>| {
        if !matches!(event, TraceEvent::Stmt(..)) {
            return;
        }
        if begun == at
            && let Some(change) = landing.lock().unwrap_or_else(PoisonError::into_inner).take()
        {
            change(&mut elsewhere);
        }
        begun += 1;
    };
    asked.trace_v2(TraceEventCodes::SQLITE_TRACE_STMT, Some(on_each))?;
    let answer = ask(&asked);
    let landed = waiting.lock().unwrap_or_else(PoisonError::into_inner).is_none();
    Ok(landed.then_some(answer))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_lands_before_the_statement_it_was_meant_for() {
        let home = tempfile::tempdir().unwrap();
        let path = home.path().join("two.db");
        let db = Connection::open(&path).unwrap();
        db.execute_batch("PRAGMA journal_mode=WAL; CREATE TABLE shelf(books INTEGER); INSERT INTO shelf VALUES(0);")
            .unwrap();
        let twice = |db: &Connection| -> [i64; 2] {
            [(); 2].map(|()| db.query_row("SELECT books FROM shelf", [], |row| row.get(0)).unwrap())
        };
        let one_more = |db: &mut Connection| {
            db.execute("UPDATE shelf SET books=books+1", []).unwrap();
        };
        assert_eq!(change_before(0, &path, one_more, twice).unwrap(), Some([1, 1]));
        assert_eq!(change_before(1, &path, one_more, twice).unwrap(), Some([1, 2]));
        assert_eq!(change_before(2, &path, one_more, twice).unwrap(), None);
    }
}
