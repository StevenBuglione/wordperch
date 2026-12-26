#![expect(
    clippy::unwrap_used,
    reason = "the shared helpers fail the test the way a test would"
)]

use rusqlite::Connection;
use wordperch_library::loans::{self, Reason};
use wordperch_store::{DATABASE_FILE, Store, migrations};

fn store() -> (tempfile::TempDir, Store) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(DATABASE_FILE);
    let db = Connection::open(&path).unwrap();
    for migration in migrations() {
        if migration.transactional {
            db.execute_batch(&format!("BEGIN;\n{}\nCOMMIT;", migration.sql))
                .unwrap();
        } else {
            db.execute_batch(migration.sql).unwrap();
        }
    }
    db.execute_batch(
        "INSERT OR IGNORE INTO installation(singleton,id) VALUES (1,'test-installation');
         INSERT INTO library_connection(id, generation, base_url) VALUES('c1', 1, 'http://kavita.test');
         INSERT INTO library_active_source VALUES(1, 'c1');
         INSERT INTO library_reader(id, connection_id, upstream_id, name, key_ciphertext, active) VALUES('ann','c1',1,'Ann',x'01',1);
         INSERT INTO library_reader(id, connection_id, upstream_id, name, key_ciphertext, active) VALUES('bob','c1',2,'bob',x'01',1);
         INSERT INTO library_reader(id, connection_id, upstream_id, name, key_ciphertext, active) VALUES('cy','c1',3,'Cy',x'01',0);",
    )
    .unwrap();
    drop(db);
    (dir, Store::open(&path).unwrap())
}

fn inbox(db: &Connection, reader: &str) -> Vec<(String, String)> {
    db.prepare("SELECT title, body FROM reader_inbox_item WHERE principal_id=? ORDER BY title")
        .unwrap()
        .query_map([reader], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap()
}

#[test]
fn a_loan_is_lent_renewed_once_and_ends_when_due() {
    let (_dir, store) = store();
    let now = 1_772_366_400;
    store
        .write(|db| {
            let loan = loans::lend(db, "book-1", "ann", "bob", now, 0)?;
            assert_eq!(loan.due_at, now + loans::SECONDS);
            assert_eq!(
                inbox(db, "bob"),
                vec![(
                    "Ann lent you A book no longer on the server".to_owned(),
                    "It's yours to read until March 22. Your place, notes and highlights stay yours after you give it back."
                        .to_owned()
                )]
            );
            assert!(matches!(
                loans::lend(db, "book-1", "ann", "bob", now, 0),
                Err(wordperch_store::Error::Failure("loan_exists"))
            ));
            assert!(matches!(
                loans::lend(db, "book-1", "ann", "ann", now, 0),
                Err(wordperch_store::Error::Failure("invalid_loan"))
            ));
            let renewed = loans::renew(db, &loan)?;
            assert_eq!(renewed.due_at, loan.due_at + loans::SECONDS);
            assert!(matches!(
                loans::renew(db, &renewed),
                Err(wordperch_store::Error::Failure("loan_renewed"))
            ));
            db.execute(
                "INSERT INTO offline_access(principal_id, work_id, title, confirmed_at) VALUES('bob','book-1','A book',?)",
                [now],
            )?;
            let later = renewed.due_at;
            assert_eq!(loans::borrowed(db, "bob", later)?, Vec::new());
            let (reason, offline): (String, i64) = db.query_row(
                "SELECT ended_reason, (SELECT count(*) FROM offline_access) FROM book_loan",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            assert_eq!((reason.as_str(), offline), (Reason::Expired.as_str(), 0));
            assert_eq!(
                inbox(db, "bob"),
                vec![(
                    "Your loan of A book no longer on the server has ended".to_owned(),
                    "It went back to Ann. Your place, notes and highlights stay yours.".to_owned()
                )]
            );
            assert_eq!(
                inbox(db, "ann"),
                vec![(
                    "A book no longer on the server is back".to_owned(),
                    "bob's loan ended.".to_owned()
                )]
            );
            Ok::<_, wordperch_store::Error>(())
        })
        .unwrap();
}

#[test]
fn lending_off_ends_every_loan_and_lists_the_household() {
    let (_dir, store) = store();
    let now = 1_772_366_400;
    store
        .write(|db| {
            loans::lend(db, "book-1", "ann", "bob", now, 0)?;
            loans::lend(db, "book-2", "bob", "ann", now, 0)?;
            assert_eq!(loans::lent(db, "ann", "book-1", now)?.len(), 1);
            loans::end_all(db, now + 5)?;
            assert_eq!(loans::borrowed(db, "bob", now + 5)?, Vec::new());
            assert!(
                inbox(db, "ann")
                    .iter()
                    .any(|(_, body)| body.starts_with("Your server's owner turned lending off."))
            );
            let names: Vec<String> = loans::household(db, "c1", &["bob"])?
                .into_iter()
                .map(|c| c.name)
                .collect();
            assert_eq!(names, vec!["Ann".to_owned()]);
            db.execute_batch(
                "INSERT INTO library_reader(id, name, key_ciphertext, active, key_in_vault) VALUES('dee','Dee',x'01',1,1);
                 INSERT INTO reader_account(principal_id, username, password_hash, recovery_verifier, changed_at, legacy_sign_in)
                     VALUES('cy','cy','unused',randomblob(32),1,1),('dee','dee','unused',randomblob(32),1,1);",
            )?;
            let names: Vec<String> = loans::household(db, "native-folders", &["bob"])?
                .into_iter()
                .map(|c| c.name)
                .collect();
            assert_eq!(names, ["Cy", "Dee"], "people with an account need no Kavita");
            assert_eq!(loans::reader_name(db, "nobody")?, "A reader");
            Ok::<_, wordperch_store::Error>(())
        })
        .unwrap();
}
