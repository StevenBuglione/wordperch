#![expect(
    clippy::unwrap_used,
    reason = "the shared helpers fail the test the way a test would"
)]

#[path = "reading_reader_data/history.rs"]
mod history;
#[path = "reading_reader_data/music.rs"]
mod music;

use std::collections::{HashMap, HashSet};

use rusqlite::{Connection, params};
use wordperch_reading::forget;
use wordperch_reading::restore::{self, Here};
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
         INSERT INTO library_reader(id, connection_id, upstream_id, name, key_ciphertext, active) VALUES('ann','c1',1,'Ann',x'01',1);
         INSERT INTO library_reader(id, connection_id, upstream_id, name, key_ciphertext, active) VALUES('bob','c1',2,'Bob',x'02',1);
         INSERT INTO library_series(id) VALUES('lantern'), ('harbour');
         INSERT INTO reading_edition(id, series_id, source_sha256, text_version) VALUES('e1', 'lantern', 'sha-1', 'v1');
         INSERT INTO reading_edition(id, series_id, source_sha256, text_version) VALUES('e2', 'harbour', 'sha-2', 'v1');
         INSERT INTO reading_resource(edition_id, href, text, sha256) VALUES('e1', 'a.xhtml', 'The lantern by the quay glowed steadily.', 'x');
         INSERT INTO reading_resource(edition_id, href, text, sha256) VALUES('e1', 'b.xhtml', 'Jory watched Mara leave. Mara called to Jory.', 'y');",
    )
    .unwrap();
    drop(db);
    (dir, Store::open(&path).unwrap())
}

fn films(db: &Connection) -> rusqlite::Result<()> {
    db.execute(
        "INSERT INTO screen_works(id, kind, name, title, added_at) VALUES('tide', 'FILM', 'tide', 'Tide', 1)",
        [],
    )?;
    for who in ["ann", "bob"] {
        db.execute(
            "INSERT INTO watch_places(principal_id, work, at_ms, going, changed_at) VALUES(?, 'tide', 5, 1, 1)",
            [who],
        )?;
        db.execute(
            "INSERT INTO watch_history(id, principal_id, work, started_at, ended_at) VALUES(?1, ?1, 'tide', 1, 2)",
            [who],
        )?;
        db.execute("INSERT INTO watch_off_tv(principal_id, work) VALUES(?, 'tide')", [who])?;
    }
    Ok(())
}

fn read_aloud(db: &Connection, who: &str, book: &str) -> rusqlite::Result<()> {
    db.execute(
        "INSERT INTO speech_receipt(principal_id, id, book_id, speaker, name, destination, paid_by, passages, characters, started_at, last_at)
         VALUES(?, ?, ?, 'server', 'voices.home', 'voices.home', 'owner', 1, 40, 1, 1)",
        params![who, format!("{who}-{book}"), book],
    )?;
    Ok(())
}

fn read_aloud_kept(db: &Connection) {
    for who in ["ann", "bob"] {
        let left = format!("SELECT count(*) FROM speech_receipt WHERE principal_id='{who}'");
        assert_eq!(count(db, &left), 1, "{who}");
    }
}

fn seed(db: &Connection) -> rusqlite::Result<()> {
    films(db)?;
    for (who, book) in [("ann", "lantern"), ("ann", "harbour"), ("bob", "lantern")] {
        let n = format!("{who}-{book}");
        db.execute(
            "INSERT INTO ai_operation(principal_id, id, book_id, task, model, destination, state, started_at)
             VALUES(?, ?, ?, 'ask', 'm', 'local', 'completed', 1)",
            params![who, n, book],
        )?;
        read_aloud(db, who, book)?;
        db.execute(
            "INSERT INTO reader_book_mark(principal_id, book_id, mark, at) VALUES(?, ?, 'next', 1)",
            params![who, book],
        )?;
        db.execute(
            "INSERT INTO ai_thread(id, principal_id, title, mode, book_id, created_at, updated_at) VALUES(?, ?, 't', 'book', ?, 1, 1)",
            params![n, who, book],
        )?;
        db.execute(
            "INSERT INTO ai_message(id, thread_id, principal_id, role, parts, created_at, seq) VALUES(?, ?, ?, 'reader', '[]', 1, 1)",
            params![n, n, who],
        )?;
        db.execute(
            "INSERT INTO ai_memory(id, principal_id, space, space_id, kind, text, learned, created_at, updated_at)
             VALUES(?1, ?2, 'book', ?3, 'view', 'Suspects Jory.', 'Suspects Jory.', 1, 1)",
            params![n, who, book],
        )?;
        db.execute(
            "INSERT INTO ai_memory_source(memory_id, message_id) VALUES(?1, ?1)",
            [&n],
        )?;
        db.execute(
            "INSERT INTO ai_place(subject, subject_id, edition_id, section, own) VALUES('item', ?1, 'e1', 0, 1), ('message', ?1, 'e1', 0, 1), ('title', ?1, 'e1', 0, 1)",
            [&n],
        )?;
    }
    for (who, book) in [
        ("ann", Some("lantern")),
        ("ann", Some("harbour")),
        ("ann", None),
        ("bob", Some("lantern")),
    ] {
        notebook_page(db, who, book)?;
    }
    for (id, who, page, other) in [
        ("pair-lantern", "ann", "page-ann-lantern", "page-ann-harbour"),
        ("pair-harbour", "ann", "page-ann-harbour", "page-ann-loose"),
    ] {
        db.execute(
            "INSERT INTO notebook_pair VALUES(?, ?, ?, 'b', 'one', '{}', 'q', ?, 'b', 'two', '{}', 'q', 'w', '[]', 1, NULL)",
            [id, who, page, other],
        )?;
    }
    note_rules(db)?;
    helpers(db)?;
    for who in ["ann", "bob"] {
        db.execute(
            "INSERT INTO plugin_reader_choice(principal_id, plugin_id, turned_on_at) VALUES(?, 'fixture.greeter', 1)",
            [who],
        )?;
        db.execute(
            "INSERT INTO reader_session(verifier, reader_id, expiry) VALUES(?, ?, 99999999999)",
            params![who.as_bytes(), who],
        )?;
    }
    let note = |id: &str, book: &str| {
        format!(
            r#"{{"id":"{id}","bookId":"{book}","href":"a.xhtml","start":0,"end":3,"quote":"The","body":"","createdAt":1,"updatedAt":1}}"#
        )
    };
    let accepted = format!(
        r#"{{"accepted":["s1"],"changed":[{},{}]}}"#,
        note("n1", "lantern"),
        note("n2", "harbour")
    );
    db.execute(
        "INSERT INTO note_operation(principal_id, operation_id, result, created_at) VALUES('ann', 'op', ?, 1)",
        [accepted],
    )?;
    Ok(())
}

fn note_rules(db: &Connection) -> rusqlite::Result<()> {
    for who in ["ann", "bob"] {
        db.execute(
            "INSERT INTO notebook_way(principal_id, layout, updated_at) VALUES(?, 'cards', 1)",
            [who],
        )?;
        db.execute(
            "INSERT INTO notebook_rule(id, principal_id, book_id, words, author, sort, created_at, updated_at)
             VALUES(?1||'-every', ?1, NULL, 'Keep it short', 'reader', 1, 1, 1),
                   (?1||'-lantern', ?1, 'lantern', 'Name the light', 'reader', 2, 1, 1)",
            [who],
        )?;
        db.execute(
            "INSERT INTO notebook_question(id, principal_id, book_id, chapter, text, choices, source, place, created_at)
             VALUES(?1||'-asked', ?1, 'lantern', 1, 'Is it lit?', '[]', '{}', '{}', 1),
                   (?1||'-elsewhere', ?1, 'harbour', 1, 'Is it deep?', '[]', '{}', '{}', 1)",
            [who],
        )?;
        db.execute(
            "INSERT INTO notebook_question_settled(question_id, text, source, place, created_at)
             VALUES(?1||'-asked', 'It is.', '{}', '{}', 2)",
            [who],
        )?;
        db.execute(
            "INSERT INTO notebook_trial(principal_id, id, page_id, revision, book_id, rule_id, place, created_at)
             VALUES(?1, ?1, 'page-'||?1||'-lantern', 1, 'lantern', ?1||'-lantern', '{}', 1)",
            [who],
        )?;
    }
    Ok(())
}

fn helpers(db: &Connection) -> rusqlite::Result<()> {
    for who in ["ann", "bob"] {
        db.execute(
            "INSERT INTO helper(id, principal_id, name, icon, file, chosen, operation, created_at, changed_at)
             VALUES(?1||'-helper', ?1, 'Sunday pick', 'moon', '{}', '{}', 'made', 1, 1)",
            [who],
        )?;
        db.execute(
            "INSERT INTO helper_version VALUES(?1||'-helper', ?1, 1, '{}', '{}', 1)",
            [who],
        )?;
        db.execute(
            "INSERT INTO helper_due VALUES(?1||'-helper', ?1, 'pick', 0, 1, 1, 1)",
            [who],
        )?;
        db.execute(
            "INSERT INTO helper_waits VALUES(?1||'-helper', ?1, 'next', 'book.finished')",
            [who],
        )?;
        db.execute("INSERT INTO helper_reader(principal_id, zone) VALUES(?1, 'UTC')", [who])?;
        db.execute(
            "INSERT INTO reader_shelf(id, principal_id, kind, name, position, created_at, updated_at)
             VALUES(?1||'-finished', ?1, 'collection', 'Finished', 9, 1, 1)",
            [who],
        )?;
        for (position, book) in [(0, "lantern"), (1, "harbour")] {
            db.execute(
                "INSERT INTO helper_row VALUES(?1||'-helper', ?1, 'picks', ?2, ?3, '{}')",
                rusqlite::params![who, position, book],
            )?;
            db.execute(
                "INSERT INTO helper_run(id, helper_id, principal_id, version, rule, because, operation, day, at, took_ms,
                    ended, book_id)
                 VALUES(?1||'-'||?2, ?1||'-helper', ?1, 1, 'pick', 'press', ?2, 1, 1, 1, 'done', ?2)",
                [who, book],
            )?;
            db.execute(
                "INSERT INTO helper_run_row VALUES(?1||'-'||?2, ?1, 0, 'picks', ?2, NULL, '{}')",
                [who, book],
            )?;
            db.execute(
                "INSERT INTO helper_run_shelf SELECT ?1||'-'||?2, ?1, id, ?2 FROM reader_shelf WHERE id=?1||'-finished'",
                [who, book],
            )?;
            db.execute(
                "INSERT INTO helper_event(helper_id, principal_id, rule, kind, subject, book_id, at, look_at)
                 VALUES(?1||'-helper', ?1, 'next', 'book.finished', ?2, ?2, 1, 1)",
                [who, book],
            )?;
        }
    }
    Ok(())
}

fn notebook_page(db: &Connection, who: &str, book: Option<&str>) -> rusqlite::Result<()> {
    let id = format!("page-{who}-{}", book.unwrap_or("loose"));
    db.execute(
        "INSERT INTO notebook_page(id, principal_id, book_id, kind, author, title, title_by, title_revision, title_change,
            layout, layout_by, layout_change, revision, created_at, updated_at, state_change)
         VALUES(?1, ?2, ?3, 'page', 'reader', 'Kept', 'reader', 1, ?1, 'plain', 'reader', ?1, 1, 1, 1, ?1)",
        params![id, who, book],
    )?;
    db.execute(
        "INSERT INTO notebook_block(page_id, id, sort, kind, text, author, revision, content_change, order_change)
         VALUES(?1, 'b', 'i', 'paragraph', 'Kept words', 'reader', 1, ?1, ?1)",
        [&id],
    )?;
    db.execute("INSERT INTO notebook_link VALUES(?1, 'b', ?1)", [&id])?;
    db.execute("INSERT INTO notebook_source VALUES(?1, 'b', 0, 'note', 'n1', 1)", [&id])?;
    db.execute(
        "INSERT INTO notebook_change(id, principal_id, operation, request, origin, did, created_at)
         VALUES(?1, ?2, ?1, 'r', 'reader', '{}', 1)",
        [&id, who],
    )?;
    db.execute("INSERT INTO notebook_change_page VALUES(?1, ?1, 0, 1, '{}')", [&id])?;
    Ok(())
}

fn quoting_blocks(db: &Connection) -> rusqlite::Result<()> {
    for (id, author) in [("mine", "reader"), ("filed", "agent")] {
        db.execute(
            "INSERT INTO notebook_block(page_id, id, sort, kind, text, sources, places, author, revision, content_change,
                order_change)
             VALUES('page-ann-harbour', ?1, ?1, 'passage', 'The lantern by the quay',
                '[{\"kind\":\"passage\",\"book\":\"lantern\",\"edition\":\"e1\",\"href\":\"a.xhtml\",\"start\":0,\"end\":23}]',
                CASE ?2 WHEN 'agent' THEN '[{\"book\":\"lantern\",\"edition\":\"e1\",\"section\":0,\"offset\":23}]' END,
                ?2, 1, 'page-ann-harbour', 'page-ann-harbour')",
            [id, author],
        )?;
    }
    Ok(())
}

#[test]
fn forgetting_a_book_keeps_words_on_other_pages_that_quote_it() {
    let (_dir, store) = store();
    store
        .write(|db| {
            seed(db)?;
            quoting_blocks(db)?;
            let quoting = "SELECT count(*) FROM notebook_block WHERE page_id='page-ann-harbour'
                 AND text='The lantern by the quay' AND sources->>'$[0].book'='lantern'";
            assert_eq!(count(db, quoting), 2);
            forget::forget_book::<wordperch_library::Library>(db, "ann", "lantern")?;
            assert_eq!(count(db, quoting), 2);
            assert_eq!(
                count(
                    db,
                    "SELECT count(*) FROM notebook_page WHERE book_id='lantern' AND principal_id='ann'"
                ),
                0
            );
            Ok::<_, Error>(())
        })
        .unwrap();
}

const NOTEBOOK: [(&str, &str); 6] = [
    ("notebook_page", "id"),
    ("notebook_block", "page_id"),
    ("notebook_link", "page_id"),
    ("notebook_source", "page_id"),
    ("notebook_change", "id"),
    ("notebook_change_page", "page_id"),
];

fn notebooks(db: &Connection, page: &str) -> Vec<i64> {
    NOTEBOOK
        .iter()
        .map(|(table, column)| count(db, &format!("SELECT count(*) FROM {table} WHERE {column}='{page}'")))
        .chain([count(
            db,
            &format!(
                "SELECT count(*) FROM notebook_block_search JOIN notebook_block b ON b.row=notebook_block_search.rowid
                 WHERE notebook_block_search MATCH 'Kept' AND b.page_id='{page}'"
            ),
        )])
        .collect()
}

fn count(db: &Connection, sql: &str) -> i64 {
    db.query_row(sql, [], |r| r.get(0)).unwrap()
}

fn helpers_forgot_the_book(db: &Connection) {
    assert_eq!(count(db, "SELECT count(*) FROM helper"), 2);
    for table in [
        "helper_row",
        "helper_run",
        "helper_run_row",
        "helper_run_shelf",
        "helper_event",
    ] {
        let left = |who: &str| format!("SELECT count(*) FROM {table} WHERE principal_id='{who}'");
        assert_eq!((count(db, &left("ann")), count(db, &left("bob"))), (1, 2), "{table}");
    }
}

#[test]
fn forgetting_a_book_keeps_the_rest() {
    let (_dir, store) = store();
    store
        .write(|db| {
            seed(db)?;
            forget::forget_book::<wordperch_library::Library>(db, "ann", "lantern")?;
            assert_eq!(count(db, "SELECT count(*) FROM ai_operation WHERE principal_id='ann'"), 1);
            assert_eq!(count(db, "SELECT count(*) FROM ai_operation WHERE principal_id='bob'"), 1);
            read_aloud_kept(db);
            assert_eq!(count(db, "SELECT count(*) FROM ai_message WHERE principal_id='ann'"), 1);
            for rows in ["ai_memory", "ai_memory_source", "ai_place"] {
                let column = if rows == "ai_memory_source" { "memory_id" } else { "id" };
                let column = if rows == "ai_place" { "subject_id" } else { column };
                let gone = format!("SELECT count(*) FROM {rows} WHERE {column}='ann-lantern'");
                assert_eq!(count(db, &gone), 0, "{rows}");
                assert!(count(db, &format!("SELECT count(*) FROM {rows}")) > 0, "{rows}");
            }
            assert_eq!(count(db, "SELECT count(*) FROM reader_book_mark WHERE book_id='lantern'"), 1);
            assert_eq!(notebooks(db, "page-ann-lantern"), [0; 7]);
            for kept in ["page-ann-harbour", "page-ann-loose", "page-bob-lantern"] {
                assert_eq!(notebooks(db, kept), [1; 7], "{kept}");
            }
            let pairs = "SELECT group_concat(id, ' ') FROM (SELECT id FROM notebook_pair ORDER BY id)";
            let pairs: String = db.query_row(pairs, [], |r| r.get(0)).unwrap();
            assert_eq!(pairs, "pair-harbour");
            assert_eq!(count(db, "SELECT count(*) FROM notebook_rule WHERE principal_id='ann'"), 1);
            assert_eq!(count(db, "SELECT count(*) FROM notebook_rule WHERE principal_id='bob'"), 2);
            assert_eq!(count(db, "SELECT count(*) FROM notebook_trial"), 1);
            let asked = "SELECT group_concat(id, ' ') FROM (SELECT id FROM notebook_question ORDER BY id)";
            let asked: String = db.query_row(asked, [], |r| r.get(0))?;
            assert_eq!(asked, "ann-elsewhere bob-asked bob-elsewhere");
            assert_eq!(count(db, "SELECT count(*) FROM notebook_question_settled"), 1);
            helpers_forgot_the_book(db);
            let result: String = db.query_row("SELECT result FROM note_operation", [], |r| r.get(0))?;
            assert_eq!(
                result,
                r#"{"accepted":["s1"],"changed":[{"id":"n2","bookId":"harbour","href":"a.xhtml","start":0,"end":3,"quote":"The","body":"","createdAt":1,"updatedAt":1}]}"#
            );
            Ok::<_, Error>(())
        })
        .unwrap();
}

#[test]
fn deleting_a_profile_records_its_keys_as_withdrawn() {
    let (_dir, store) = store();
    store
        .write(|db| {
            seed(db)?;
            db.execute_batch(
                "DELETE FROM reading_app_download; DELETE FROM reading_app_password; DELETE FROM agent_activity;
                 DELETE FROM api_key_use; DELETE FROM api_key;
                 INSERT INTO api_key(id,principal_id,label,hint,verifier,created_at)
                   VALUES('k1','ann','Mine','','a',1),('k2','bob','Theirs','','b',1);
                 INSERT INTO reading_app_password(id,principal_id,label,login,verifier,created_at)
                   VALUES('p1','ann','Phone','a',x'01',1);",
            )?;
            forget::delete_profile(db, "ann")?;
            let recorded: String = db.query_row(
                "SELECT group_concat(action,' ') FROM installation_audit WHERE action LIKE 'key-withdrawn:%'",
                [],
                |r| r.get(0),
            )?;
            assert_eq!(recorded, "key-withdrawn:k1 key-withdrawn:p1");
            Ok::<_, Error>(())
        })
        .unwrap();
}

#[test]
fn deleting_a_profile_takes_every_personal_row() {
    let (_dir, store) = store();
    store
        .write(|db| {
            seed(db)?;
            forget::delete_profile(db, "ann")?;
            for table in [
                "ai_operation",
                "speech_receipt",
                "ai_thread",
                "ai_message",
                "ai_memory",
                "plugin_reader_choice",
                "note_operation",
                "notebook_page",
                "notebook_pair",
                "notebook_change",
                "notebook_way",
                "notebook_question",
                "notebook_rule",
                "notebook_trial",
                "helper",
                "helper_version",
                "helper_due",
                "helper_waits",
                "helper_event",
                "helper_row",
                "helper_run",
                "helper_run_row",
                "helper_run_shelf",
                "helper_reader",
                "watch_places",
                "watch_history",
                "watch_off_tv",
            ] {
                let mine = count(db, &format!("SELECT count(*) FROM {table} WHERE principal_id='ann'"));
                assert_eq!(mine, 0, "{table}");
            }
            assert_eq!(
                count(db, "SELECT count(*) FROM reader_session WHERE reader_id='ann'"),
                0
            );
            assert_eq!(
                count(db, "SELECT count(*) FROM plugin_reader_choice WHERE principal_id='bob'"),
                1
            );
            for table in ["watch_places", "watch_history", "watch_off_tv"] {
                let theirs = count(db, &format!("SELECT count(*) FROM {table} WHERE principal_id='bob'"));
                assert_eq!(theirs, 1, "{table}");
            }
            assert_eq!(count(db, "SELECT count(*) FROM library_reader WHERE id='ann'"), 1);
            for gone in ["page-ann-lantern", "page-ann-harbour", "page-ann-loose"] {
                assert_eq!(notebooks(db, gone), [0; 7], "{gone}");
            }
            assert_eq!(notebooks(db, "page-bob-lantern"), [1; 7]);
            Ok::<_, Error>(())
        })
        .unwrap();
}

const GO_WITH_THEIR_PARENT: [&str; 4] = [
    "ai_card_action",
    "ai_card_review",
    "display_now",
    "display_remote_command",
];

const STAY_WITH_THE_ACCOUNT: [&str; 6] = [
    "credential_audit",
    "reader_account",
    "reader_feedback",
    "reader_passkey",
    "reader_permission",
    "reader_sign_in_email",
];

#[test]
fn deleting_a_profile_reaches_every_personal_table() {
    let (_dir, store) = store();
    store
        .write(|db| {
            db.execute_batch("PRAGMA defer_foreign_keys=ON")?;
            let tables: Vec<String> = db
                .prepare(
                    "SELECT m.name FROM sqlite_schema m JOIN pragma_table_info(m.name) c ON c.name='principal_id'
                     WHERE m.type='table' ORDER BY m.name",
                )?
                .query_map([], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            let source = include_str!("../../reading/src/forget.rs");
            let missed: Vec<&String> = tables
                .iter()
                .filter(|table| !GO_WITH_THEIR_PARENT.contains(&table.as_str()))
                .filter(|table| !STAY_WITH_THE_ACCOUNT.contains(&table.as_str()))
                .filter(|table| !source.contains(&format!("\"{table}\"")))
                .collect();
            assert_eq!(missed, Vec::<&String>::new());
            Ok::<_, Error>(())
        })
        .unwrap();
}

#[test]
fn an_archive_puts_back_what_fits_here() {
    let (_dir, store) = store();
    let text = r#"{"format":"wordperch-reader-archive","version":1,
        "notes":[
          {"id":"5ef05e00-0000-4000-8000-000000000001","anchor":{"bookId":"lantern","title":"The Lantern","editionSha256":"old","href":"a.xhtml","start":0,"end":5},
           "quote":"Mara called to Jory.","body":"b","author":"Desk helper","createdAt":5,"updatedAt":6},
          {"id":"5ef05e00-0000-4000-8000-000000000002","anchor":{"bookId":"lantern","title":"The Lantern","editionSha256":"sha-1","href":"a.xhtml","start":4,"end":11},
           "quote":"lantern","body":"","createdAt":5,"updatedAt":6},
          {"id":"5ef05e00-0000-4000-8000-000000000003","anchor":{"bookId":"lantern","title":"The Lantern","editionSha256":"old","href":"a.xhtml","start":0,"end":5},
           "quote":"Words found nowhere at all","body":"","createdAt":5,"updatedAt":6},
          {"id":"5ef05e00-0000-4000-8000-000000000004","anchor":{"bookId":"gone","title":"Gone","editionSha256":"old","href":"a.xhtml","start":0,"end":5},
           "quote":"x","body":"","createdAt":5,"updatedAt":6}],
        "places":[{"anchor":{"bookId":"lantern","title":"The Lantern","editionSha256":"sha-1","href":"b.xhtml","start":9,"end":9}}],
        "marks":[{"bookId":"lantern","title":"The Lantern","mark":"next","at":7},{"bookId":"gone","title":"Gone","mark":"next","at":7}],
        "goals":{"booksPerYear":12},
        "shelves":[{"kind":"collection","name":"Kept","books":["lantern",""]},{"kind":"collection","name":" kept "}]}"#;
    let archive = restore::parse(text).expect("the archive reads");
    assert_eq!(archive.books(), ["lantern", "gone"]);
    let visible: HashSet<String> = ["lantern".to_owned()].into();
    let editions: HashMap<String, (String, String)> =
        [("lantern".to_owned(), ("e1".to_owned(), "sha-1".to_owned()))].into();
    let here = Here {
        visible: &visible,
        editions: &editions,
    };
    store
        .write(|db| {
            let report = restore::restore::<wordperch_library::Library>(db, "ann", &archive, &here, 1_772_625_600)?;
            assert_eq!(
                (
                    report.notes,
                    report.places,
                    report.marks,
                    report.goals,
                    report.shelves,
                    report.already_here
                ),
                (2, 1, 1, 1, 1, 1)
            );
            assert_eq!(report.missing_books, ["Gone"]);
            assert_eq!(report.unplaced, ["Words found nowhere at all"]);
            let found: (String, i64, i64) = db.query_row(
                "SELECT href, start_offset, end_offset FROM reader_note WHERE id='5ef05e00-0000-4000-8000-000000000001'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )?;
            assert_eq!(found, ("b.xhtml".to_owned(), 25, 45));
            let authors: Vec<Option<String>> = db
                .prepare("SELECT author FROM reader_note ORDER BY id")?
                .query_map([], |r| r.get(0))?
                .collect::<Result<_, _>>()?;
            assert_eq!(authors, [Some("Desk helper".to_owned()), None]);
            let place: (String, i64) = db.query_row(
                "SELECT href, utf16_offset FROM reading_checkpoint WHERE principal_id='ann'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            assert_eq!(place, ("b.xhtml".to_owned(), 9));
            assert_eq!(count(db, "SELECT count(*) FROM automation_event"), 0);
            let again = restore::restore::<wordperch_library::Library>(db, "ann", &archive, &here, 1_772_625_600)?;
            assert_eq!((again.notes, again.places, again.marks, again.goals), (0, 0, 0, 0));
            Ok::<_, Error>(())
        })
        .unwrap();
}
