#![expect(clippy::unwrap_used, reason = "a failed step fails the test")]

use rusqlite::{Connection, StatementStatus};
use wordperch_store::migrations;

fn fresh() -> Connection {
    let db = Connection::open_in_memory().unwrap();
    for migration in migrations() {
        db.execute_batch(migration.sql).unwrap();
    }
    db
}

#[test]
fn no_index_over_films_asks_for_a_fixed_value() {
    let db = fresh();
    let mut query = db
        .prepare(
            "SELECT name FROM sqlite_schema WHERE type='index' AND sql LIKE '% WHERE %' AND sql NOT LIKE '% IS NOT NULL'
             AND (tbl_name LIKE 'screen_%' OR tbl_name LIKE 'video_%' OR tbl_name LIKE 'watch_%')",
        )
        .unwrap();
    let found: Vec<String> = query
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    assert_eq!(found, Vec::<String>::new());
}

#[test]
fn asking_for_another_kind_prepares_nothing_anew() {
    let db = fresh();
    let mut query = db
        .prepare("SELECT id FROM screen_works WHERE name=?1 AND kind=?2")
        .unwrap();
    for kind in ["FILM", "SERIES", "EPISODE", "FILM"] {
        assert!(!query.exists(["tide", kind]).unwrap());
    }
    assert_eq!(query.get_status(StatementStatus::RePrepare), 0);
}

#[test]
fn a_shelf_is_read_in_order_from_its_index() {
    let db = fresh();
    for (order, index) in [
        ("r.filed, r.id", "screen_works_filed"),
        ("r.added_at DESC, r.id DESC", "screen_works_added"),
    ] {
        let plan: Vec<String> = db
            .prepare(&format!(
                "EXPLAIN QUERY PLAN SELECT r.id FROM screen_works r
                 WHERE r.filed IS NOT NULL AND (?1 IS NULL OR r.kind=?1) ORDER BY {order} LIMIT 5"
            ))
            .unwrap()
            .query_map([None::<&str>], |row| row.get(3))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        assert!(plan.len() == 1 && plan[0].contains(index), "{plan:?}");
    }
}
