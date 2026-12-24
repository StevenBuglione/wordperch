use rusqlite::Connection;
use wordperch_store::{Error, at_one_moment};

fn count(db: &Connection) -> wordperch_store::Result<i64> {
    Ok(db.query_row("SELECT count(*) FROM thing", [], |row| row.get(0))?)
}

#[test]
fn everything_read_at_one_moment_misses_a_save_that_lands_in_between() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("one.db");
    let writer = Connection::open(&file).unwrap();
    writer
        .execute_batch("PRAGMA journal_mode=WAL; CREATE TABLE thing(id INTEGER) STRICT;")
        .unwrap();
    let reader = Connection::open(&file).unwrap();
    let add = || writer.execute("INSERT INTO thing VALUES(1)", []).unwrap();

    let apart = (count(&reader).unwrap(), add(), count(&reader).unwrap());
    assert_eq!(apart, (0, 1, 1));
    let together = at_one_moment(&reader, |db| {
        let before = count(db)?;
        add();
        Ok::<_, Error>((before, count(db)?))
    });
    assert_eq!(together.unwrap(), (1, 1));
    assert_eq!(count(&reader).unwrap(), 2);
    assert!(reader.is_autocommit());

    let failed = at_one_moment(&reader, |_| Err::<(), _>(Error::Failure("no")));
    assert!(failed.is_err() && reader.is_autocommit());
}

#[test]
fn a_moment_inside_a_write_is_the_write_s_own() {
    let mut db = Connection::open_in_memory().unwrap();
    db.execute_batch("CREATE TABLE thing(id INTEGER) STRICT").unwrap();
    let tx = db.transaction().unwrap();
    tx.execute("INSERT INTO thing VALUES(1)", []).unwrap();
    assert_eq!(at_one_moment(&tx, count).unwrap(), 1);
    tx.commit().unwrap();
    assert_eq!(count(&db).unwrap(), 1);
}
