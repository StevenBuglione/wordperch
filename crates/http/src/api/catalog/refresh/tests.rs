use super::*;
use crate::Tested;

const NOW: i64 = 1_800_000_000;

struct Library {
    store: Store,
    db: Connection,
    _state: tempfile::TempDir,
}

fn asked() -> Asked {
    Asked {
        connection: "library".to_owned(),
        principal: "reader".to_owned(),
        subject: "library/reader".to_owned(),
        first: false,
        limit: None,
        now: NOW,
    }
}

impl Library {
    fn syncing() -> Self {
        let state = tempfile::tempdir().unwrap();
        wordperch_store::migrate(state.path(), &state.path().join("assets")).unwrap();
        let file = state.path().join(wordperch_store::DATABASE_FILE);
        let db = Connection::open(&file).unwrap();
        db.pragma_update(None, "foreign_keys", false).unwrap();
        db.execute_batch(
            "INSERT INTO catalog_sync(principal_id, connection_id, started_at, finished_at, series_total, series_done)
             VALUES('reader', 'library', 1799999999, NULL, 1, 0);
             INSERT INTO server_job(id, kind, subject, title, state, position, created_at)
             VALUES('running', 'catalog_sync', 'library/reader', 'Sync the library', 'running', 1, 1799999999);",
        )
        .unwrap();
        Self {
            store: Store::open(&file).unwrap(),
            db,
            _state: state,
        }
    }

    fn end_sync(&self, at: i64) {
        self.db
            .execute_batch(&format!(
                "BEGIN; UPDATE catalog_sync SET finished_at={at}, series_done=1;
                 UPDATE server_job SET state='done', finished_at={at}; COMMIT;"
            ))
            .unwrap();
    }

    fn jobs(&self) -> Vec<String> {
        self.db
            .prepare("SELECT id FROM server_job ORDER BY position")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
    }
}

#[test]
fn a_sync_that_ends_between_the_two_reads_queues_no_second_one() {
    let library = Library::syncing();
    let queued = queue::<Tested>(&library.store, "second", &asked(), |db| {
        assert!(stale::<Tested>(db, &asked())?, "the sync hasn't finished yet");
        library.end_sync(NOW);
        assert!(none_open::<Tested>(db, &asked())?, "its job has ended since");
        Ok(true)
    })
    .unwrap();
    assert!(!queued);
    assert_eq!(library.jobs(), ["running"]);
}

#[test]
fn an_old_sync_is_queued_again_once() {
    let library = Library::syncing();
    library.end_sync(NOW - FRESH_SECONDS);
    let again = |id: &str| queue::<Tested>(&library.store, id, &asked(), |db| due::<Tested>(db, &asked())).unwrap();
    assert!(again("second"));
    assert!(!again("third"));
    assert_eq!(library.jobs(), ["running", "second"]);
}

#[test]
fn a_library_without_a_book_is_asked_again_after_a_minute() {
    let library = Library::syncing();
    library.end_sync(NOW - EMPTY_FRESH_SECONDS);
    assert!(!library.store.read(|db| stale::<Tested>(db, &asked())).unwrap());
    library
        .db
        .execute("UPDATE catalog_sync SET series_total=0, series_done=0", [])
        .unwrap();
    assert!(library.store.read(|db| stale::<Tested>(db, &asked())).unwrap());
    library.end_sync(NOW - EMPTY_FRESH_SECONDS + 1);
    assert!(!library.store.read(|db| stale::<Tested>(db, &asked())).unwrap());
}

#[test]
fn a_library_that_did_not_answer_may_be_asked_sooner_than_one_that_answered_wrongly() {
    let library = Library::syncing();
    let due_after = |failure: &str| {
        library
            .db
            .execute_batch(&format!(
                "UPDATE catalog_sync SET started_at={}, failure='{failure}'; UPDATE server_job SET state='failed';",
                NOW - 10
            ))
            .unwrap();
        due::<Tested>(&library.db, &asked()).unwrap()
    };
    assert!(due_after("upstream_unavailable"));
    assert!(!due_after("upstream_contract"));
}
