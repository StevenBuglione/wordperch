#![expect(
    clippy::unwrap_used,
    reason = "the shared helpers fail the test the way a test would"
)]

use rusqlite::{Connection, params};
use wordperch_core::java;
use wordperch_reading::{account, stats};
use wordperch_store::Error;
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
         INSERT INTO library_reader(id, connection_id, upstream_id, name, key_ciphertext, active) VALUES('ann','c1',1,'Ann',x'01',1);",
    )
    .unwrap();
    drop(db);
    (dir, Store::open(&path).unwrap())
}

const NOW: i64 = 1_772_625_600;
const TODAY: i64 = 20_516;

#[test]
fn a_shorter_keep_limit_prunes_ask_history() {
    let (_dir, store) = store();
    store
        .write(|db| {
            for (id, days) in [("old", 10), ("new", 3)] {
                db.execute(
                    "INSERT INTO ask_history(id, principal_id, book_id, question, up_to, created_at) VALUES(?, 'ann', 'b', 'Who?', NULL, ?)",
                    params![id, NOW - days * 86_400],
                )?;
            }
            let defaults = account::preferences(db, "ann")?;
            let names: Vec<&String> = defaults.values.keys().collect();
            assert_eq!(names.first().map(|n| n.as_str()), Some("notify.newBooks"));
            assert!(matches!(
                account::change(db, "ann", &[("ask.keepDays".into(), "5".into())], NOW),
                Err(Error::Failure("invalid_preferences"))
            ));
            let changed = account::change(db, "ann", &[("ask.keepDays".into(), "7".into())], NOW)?;
            assert_eq!(changed.values["ask.keepDays"], "7");
            let log = account::ai_log::<wordperch_library::Library>(db, "ann", wordperch_core::language::Language::English)?;
            assert_eq!(log.entries.len(), 1);
            assert_eq!(log.entries[0].why, "You asked: \u{201C}Who?\u{201D}");
            assert_eq!(log.entries[0].read, "The pages you had read");
            let log = account::ai_log::<wordperch_library::Library>(db, "ann", wordperch_core::language::Language::Spanish)?;
            assert_eq!(log.entries[0].title, "Un libro que ya no está en el servidor");
            assert_eq!(log.entries[0].why, "Preguntaste: «Who?»");
            assert_eq!(log.entries[0].read, "Las páginas que habías leído");
            assert_eq!(account::data(db, "ann")?.ask_keep_days, 7);
            Ok::<_, Error>(())
        })
        .unwrap();
}

#[test]
fn statistics_follow_the_readers_zone() {
    let (_dir, store) = store();
    store
        .write(|db| {
            let rows = [("book-1", NOW - 2 * 3600, 600_000, 2_500), ("book-2", NOW - 13 * 3600, 120_000, 400)];
            for (book, at, millis, words) in rows {
                db.execute(
                    "INSERT INTO reader_reading_time(principal_id, book_id, hour, millis, words) VALUES('ann', ?, ?, ?, ?)",
                    params![book, at / 3600, millis, words],
                )?;
            }
            db.execute(
                "INSERT INTO reader_finish_event(principal_id, book_id, at, source) VALUES('ann', 'book-1', ?, 'mark')",
                [NOW - 100],
            )?;
            let utc = stats::stats::<wordperch_library::Library>(db, "ann", &java::zone(None), NOW * 1000)?;
            assert_eq!((utc.today, utc.minutes_today, utc.days.len()), (TODAY, 10, 2));
            assert_eq!((utc.week.minutes, utc.week.words, utc.week.active_days), (12, 2_900, 2));
            assert_eq!(utc.words_per_minute, Some(241));
            assert_eq!((utc.streak.days, utc.streak.longest, utc.streak.read_today), (2, 2, true));
            assert_eq!(utc.year.books_finished, 1);
            let books: Vec<&str> = utc.books.iter().map(|b| b.book_id.as_str()).collect();
            assert_eq!(books, ["book-1", "book-2"]);
            assert_eq!(utc.books[0].finish_days, [TODAY]);
            let east = stats::stats::<wordperch_library::Library>(db, "ann", &java::zone(Some("+02:00")), NOW * 1000)?;
            assert_eq!((east.zone.as_str(), east.minutes_today, east.days.len()), ("+02:00", 12, 1));
            assert_eq!(east.streak.days, 1);
            let region = stats::stats::<wordperch_library::Library>(db, "ann", &java::zone(Some("Europe/Athens")), NOW * 1000)?;
            assert_eq!((region.zone.as_str(), region.minutes_today, region.days.len()), ("Europe/Athens", 12, 1));
            Ok::<_, Error>(())
        })
        .unwrap();
}

#[test]
fn goals_change_only_from_the_revision_the_reader_saw() {
    let (_dir, store) = store();
    store
        .write(|db| {
            let change = |books: Option<i32>, revision: i64| stats::GoalsChange {
                books_per_year: books,
                minutes_per_day: None,
                revision,
            };
            assert!(matches!(
                stats::set_goals(db, "ann", &change(Some(0), 0), NOW),
                Err(Error::Failure("invalid_goals"))
            ));
            assert!(matches!(
                stats::set_goals(db, "ann", &change(Some(5), 3), NOW),
                Err(Error::Failure("reading_goals_changed"))
            ));
            let set = stats::set_goals(db, "ann", &change(Some(5), 0), NOW)?;
            assert_eq!((set.books_per_year, set.revision), (Some(5), 1));
            let cleared = stats::set_goals(db, "ann", &change(None, 1), NOW)?;
            assert_eq!((cleared.books_per_year, cleared.revision), (None, 2));
            Ok::<_, Error>(())
        })
        .unwrap();
}
