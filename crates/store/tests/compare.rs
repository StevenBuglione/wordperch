#![cfg(test)]

use workspace_hack as _;

use std::path::Path;

use rusqlite::Connection;
use wordperch_store::compare::{added, kept};

fn database(folder: &Path, name: &str, rows: &str) -> std::path::PathBuf {
    let file = folder.join(name);
    let db = Connection::open(&file).unwrap();
    db.execute_batch(&format!(
        "CREATE TABLE library_reader(id TEXT PRIMARY KEY, name TEXT);
         CREATE TABLE reader_session(verifier BLOB PRIMARY KEY, expiry INTEGER);
         CREATE TABLE ai_thread(id TEXT PRIMARY KEY);
         {rows}"
    ))
    .unwrap();
    file
}

#[test]
fn what_is_missing_and_what_is_new_are_counted() {
    let folder = tempfile::tempdir().unwrap();
    let earlier = database(
        folder.path(),
        "earlier",
        "INSERT INTO library_reader VALUES('ada','Ada'),('bo','Bo');
         INSERT INTO reader_session VALUES(x'01',4102444800),(x'02',1);",
    );
    let live = database(
        folder.path(),
        "live",
        "INSERT INTO library_reader VALUES('ada','Ada L.'),('cy','Cy'); INSERT INTO ai_thread VALUES('one');",
    );
    let found = kept(&live, &earlier).unwrap();
    let of = |what: &str| found.iter().find(|row| row.what == what).unwrap();
    assert_eq!((of("readers").before, of("readers").missing), (2, 1));
    let devices = of("signed-in devices");
    assert_eq!(
        (devices.before, devices.missing),
        (1, 1),
        "a sign-in that ended by itself isn't lost"
    );
    assert!(
        found.iter().all(|row| row.what != "books"),
        "a table neither has isn't compared"
    );
    assert_eq!(
        added(&live, &earlier).unwrap(),
        [("new readers", 1), ("conversations", 1)]
    );
}
