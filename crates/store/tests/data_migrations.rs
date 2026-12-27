#![cfg(test)]

mod common;
#[path = "data_migrations/own_details.rs"]
mod own_details;

use std::fmt::Write as _;

use rusqlite::Connection;
use rusqlite::types::Value;
use wordperch_store::{DATABASE_FILE, migrate, migrations};

fn upgraded(version: &str, sql: &str) -> (tempfile::TempDir, Connection) {
    let dir = tempfile::tempdir().unwrap();
    let state = dir.path().join("state");
    std::fs::create_dir_all(&state).unwrap();
    let count = migrations().iter().position(|m| m.version.as_str() == version).unwrap() + 1;
    common::migrated(&state, count);
    let old = Connection::open(state.join(DATABASE_FILE)).unwrap();
    old.pragma_update(None, "foreign_keys", true).unwrap();
    old.execute_batch(sql).unwrap();
    drop(old);
    migrate(&state, &dir.path().join("assets")).unwrap();
    let db = Connection::open(state.join(DATABASE_FILE)).unwrap();
    db.pragma_update(None, "foreign_keys", true).unwrap();
    (dir, db)
}

fn rows(db: &Connection, sql: &str) -> Vec<Vec<Value>> {
    let mut statement = db.prepare(sql).unwrap();
    let columns = statement.column_count();
    statement
        .query_map([], |row| (0..columns).map(|i| row.get::<_, Value>(i)).collect())
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

fn t(text: &str) -> Value {
    Value::Text(text.to_owned())
}

fn i(n: i64) -> Value {
    Value::Integer(n)
}

fn sound(db: &Connection) {
    assert_eq!(rows(db, "PRAGMA foreign_key_check"), Vec::<Vec<Value>>::new());
    assert_eq!(rows(db, "PRAGMA integrity_check"), [[t("ok")]]);
}

fn active_source(db: &Connection) -> Vec<Vec<Value>> {
    rows(
        db,
        "SELECT c.id, c.generation FROM library_active_source a JOIN library_connection c ON c.id = a.connection_id",
    )
}

const AT_V54: &str = "INSERT INTO library_connection(id, generation, base_url) VALUES('kavita', 1, 'https://library.test');
         INSERT INTO library_active_source VALUES(1, 'kavita');
         INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES('reader','kavita',7,'Reader',X'00',1);
         INSERT INTO library_series VALUES('lantern','kavita',1,0),('tide-1','kavita',2,11),('tide-2','kavita',2,12);
         INSERT INTO reading_edition VALUES('lantern-e','lantern','aa','epub-text-v1'),('tide-e','tide-1','bb','epub-text-v1');
         INSERT INTO reading_checkpoint(principal_id,edition_id,href,utf16_offset,revision) VALUES('reader','lantern-e','a.xhtml',40,3);
         INSERT INTO reader_note(id,principal_id,book_id,edition_id,href,start_offset,end_offset,quote,body,created_at,updated_at)
             VALUES('note','reader','tide-1','tide-e','b.xhtml',2,9,'harbour','Why here?',1,1);
         INSERT INTO reader_book_mark VALUES('reader','tide-2','next',5);
         INSERT INTO catalog_series(connection_id,upstream_id,library_id,name,sort_name,added_at,changed_at,book_count,seen)
             VALUES('kavita',1,3,'The Lantern','lantern','2026-01-01','2026-01-01',1,1),('kavita',2,3,'Tide','tide','2026-01-02','2026-01-02',2,1);
         INSERT INTO catalog_book(connection_id,upstream_series,upstream_chapter,book_id,position,title,sort_title,added_at) VALUES
             ('kavita',1,0,'lantern',0,'The Lantern','lantern','2026-01-01'),
             ('kavita',2,11,'tide-1',0,'Tide 1','tide 1','2026-01-02'),
             ('kavita',2,12,'tide-2',1,'Tide 2','tide 2','2026-01-02');
         INSERT INTO catalog_writer VALUES('kavita',2,11,40,'Ada Vale',0);
         INSERT INTO catalog_progress VALUES('reader','kavita',2,12,14,'2026-01-03');";

#[test]
fn every_book_becomes_its_own_works_only_copy() {
    let (_dir, db) = upgraded("54", AT_V54);
    assert_eq!(
        rows(&db, "SELECT id FROM library_series ORDER BY id"),
        [[t("lantern")], [t("tide-1")], [t("tide-2")]]
    );
    let copy = |id: &str, series: &str, chapter: &str| {
        vec![
            t(id),
            t(id),
            t("kavita"),
            t(series),
            t(chapter),
            t("origin"),
            Value::Null,
        ]
    };
    assert_eq!(
        rows(
            &db,
            "SELECT id, work_id, connection_id, upstream_series, upstream_chapter, link, missing_since FROM library_copy ORDER BY id"
        ),
        [
            copy("lantern", "1", "0"),
            copy("tide-1", "2", "11"),
            copy("tide-2", "2", "12")
        ]
    );
    assert_eq!(
        rows(&db, "SELECT id, series_id FROM reading_edition ORDER BY id"),
        [[t("lantern-e"), t("lantern")], [t("tide-e"), t("tide-1")]]
    );
    assert_eq!(
        rows(
            &db,
            "SELECT principal_id, edition_id, href, utf16_offset, revision FROM reading_checkpoint"
        ),
        [[t("reader"), t("lantern-e"), t("a.xhtml"), i(40), i(3)]]
    );
    assert_eq!(
        rows(
            &db,
            "SELECT book_id, edition_id, start_offset, end_offset FROM reader_note"
        ),
        [[t("tide-1"), t("tide-e"), i(2), i(9)]]
    );
    assert_eq!(
        rows(&db, "SELECT book_id, mark FROM reader_book_mark"),
        [[t("tide-2"), t("next")]]
    );
    the_catalog_keeps_its_upstream_ids_as_text(&db);
    sound(&db);
}

fn the_catalog_keeps_its_upstream_ids_as_text(db: &Connection) {
    assert_eq!(
        rows(
            db,
            "SELECT copy_id, book_id, upstream_series, upstream_chapter FROM catalog_book ORDER BY copy_id"
        ),
        [
            [t("lantern"), t("lantern"), t("1"), t("0")],
            [t("tide-1"), t("tide-1"), t("2"), t("11")],
            [t("tide-2"), t("tide-2"), t("2"), t("12")]
        ]
    );
    assert_eq!(
        rows(
            db,
            "SELECT DISTINCT typeof(upstream_id), typeof(library_id) FROM catalog_series"
        ),
        [[t("text"), t("text")]]
    );
    assert_eq!(
        rows(
            db,
            "SELECT upstream_series, upstream_chapter, person_id, name FROM catalog_writer"
        ),
        [[t("2"), t("11"), t("40"), t("Ada Vale")]]
    );
    assert_eq!(
        rows(
            db,
            "SELECT upstream_series, upstream_chapter, pages_read FROM catalog_progress"
        ),
        [[t("2"), t("12"), i(14)]]
    );
    assert_eq!(
        rows(db, "SELECT id, upstream_id FROM library_reader"),
        [[t("reader"), t("7")]]
    );
}

const AT_V61: &str = "
    INSERT INTO library_connection(id, generation, base_url, kavita_install_id) VALUES
        ('first', 1, 'https://old.library.test', 'install-1'), ('second', 2, 'https://library.test', 'install-1');
    INSERT INTO library_active_source VALUES(1, 'second');
    INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES('reader','second','7','Reader',X'00',1);
    INSERT INTO library_series(id) VALUES('lantern');
    INSERT INTO library_copy VALUES('lantern','lantern','second','10','0','origin',1,NULL);
    INSERT INTO reading_edition VALUES('lantern-e','lantern','aa','epub-text-v1');
    INSERT INTO reading_checkpoint(principal_id,edition_id,href,utf16_offset,revision) VALUES('reader','lantern-e','a.xhtml',40,3);
    INSERT INTO catalog_series(connection_id,upstream_id,library_id,name,sort_name,added_at,changed_at,book_count,seen)
        VALUES('second','10','3','The Lantern','lantern','2026-01-01','2026-01-01',1,1);
    INSERT INTO catalog_book(connection_id,upstream_series,upstream_chapter,book_id,copy_id,position,title,sort_title,added_at)
        VALUES('second','10','0','lantern','lantern',0,'The Lantern','lantern','2026-01-01');";

#[test]
fn another_library_keeps_the_library_and_its_generations() {
    let (_dir, db) = upgraded("61", AT_V61);
    assert_eq!(
        rows(
            &db,
            "SELECT id, generation, base_url, kavita_install_id FROM library_connection ORDER BY id"
        ),
        [
            [t("first"), i(1), t("https://old.library.test"), t("install-1")],
            [t("second"), i(2), t("https://library.test"), t("install-1")]
        ]
    );
    assert_eq!(active_source(&db), [[t("second"), i(2)]]);
    assert_eq!(
        rows(
            &db,
            "SELECT principal_id, edition_id, utf16_offset FROM reading_checkpoint"
        ),
        [[t("reader"), t("lantern-e"), i(40)]]
    );
    assert_eq!(
        rows(&db, "SELECT book_id, connection_id FROM catalog_book"),
        [[t("lantern"), t("second")]]
    );
    assert_eq!(rows(&db, "SELECT * FROM library_member"), Vec::<Vec<Value>>::new());
    sound(&db);
}

#[test]
fn a_librarys_key_and_place_are_its_own() {
    let (_dir, db) = upgraded("61", AT_V61);
    db.execute_batch(
        "INSERT INTO library_connection(id, generation, base_url) VALUES('shelf', NULL, 'folder:/srv/books'), ('shelf-2', NULL, 'folder:/srv/more');
         INSERT INTO library_member(connection_id, key, name, provider, position, enabled, owner_link, added_at) VALUES('shelf','shelf','Shared shelf','folders',1,1,X'01',5);",
    )
    .unwrap();
    let member = |key: &str, position: u32| {
        db.execute_batch(&format!(
            "INSERT INTO library_member(connection_id, key, name, provider, position, enabled, owner_link, added_at) \
             VALUES('shelf-2',{key},'More','folders',{position},1,X'01',5)"
        ))
    };
    for bad in ["'Shelf'", "'two words'", "''", "'shelf'"] {
        assert!(member(bad, 2).is_err(), "{bad}");
    }
    assert!(
        member("'more'", 1).is_err(),
        "a second library in the first one's place"
    );
    member("'more'", 2).unwrap();
    assert_eq!(
        rows(
            &db,
            "SELECT generation FROM library_connection WHERE id IN ('shelf','shelf-2')"
        ),
        [[Value::Null], [Value::Null]]
    );
    sound(&db);
}

#[test]
fn the_first_library_becomes_the_active_source() {
    let (_dir, db) = upgraded(
        "7",
        "INSERT INTO library_connection VALUES(1,'source','https://old.test');
         INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES('reader','source',1,'Reader',X'00',1);
         INSERT INTO reader_session VALUES(X'01','reader',1000);
         INSERT INTO library_series(id, connection_id, upstream_id) VALUES('title','source',1);
         INSERT INTO reading_edition VALUES('edition','title','digest','epub-text-v1');
         INSERT INTO reading_checkpoint(principal_id,edition_id,href,utf16_offset,revision) VALUES('reader','edition','chapter.xhtml',4,1);",
    );
    assert_eq!(active_source(&db), [[t("source"), i(1)]]);
    assert_eq!(
        rows(
            &db,
            "SELECT href, utf16_offset, revision FROM reading_checkpoint WHERE principal_id='reader' AND edition_id='edition'"
        ),
        [[t("chapter.xhtml"), i(4), i(1)]]
    );
    assert_eq!(
        rows(&db, "SELECT id, active FROM library_reader"),
        [[t("reader"), i(1)]]
    );
    sound(&db);
}

#[test]
fn chapters_already_read_through_count_as_completed() {
    let words = |n: usize, word: &str| vec![word; n].join(" ");
    let sections = [
        ("c1.xhtml", words(300, "harbor")),
        ("c2.xhtml", words(300, "ferry") + "\n\n"),
        ("c3.xhtml", words(300, "compass")),
    ];
    let mut sql = String::from(
        "INSERT INTO library_connection(id, generation, base_url) VALUES('fixture', 1, 'https://fixture.test');
         INSERT INTO library_active_source VALUES(1, 'fixture');
         INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES('ada','fixture',1,'Ada',X'00',1);
         INSERT INTO library_series(id) VALUES('book');
         INSERT INTO library_copy(id, work_id, connection_id, upstream_series, upstream_chapter, link, linked_at)
             VALUES('book','book','fixture','1','0','origin',0);
         INSERT INTO reading_edition VALUES('edition','book','hash','text-v1');",
    );
    for (n, (href, text)) in sections.iter().enumerate() {
        let length = text.encode_utf16().count();
        write!(
            sql,
            "INSERT INTO reading_resource VALUES('edition','{href}','{text}','h');
             INSERT INTO reading_block VALUES('edition','b{n}','{href}',{n},0,{length},'h');"
        )
        .unwrap();
    }
    let (c1, c3) = (sections[0].1.len(), sections[2].1.len());
    write!(
        sql,
        "INSERT INTO confirmed_reading_range VALUES('ada','edition','c1.xhtml',0,{c1});
         INSERT INTO confirmed_reading_range VALUES('ada','edition','c2.xhtml',0,100);
         INSERT INTO confirmed_reading_range VALUES('ada','edition','c3.xhtml',50,{c3});"
    )
    .unwrap();
    let (_dir, db) = upgraded("55", &sql);
    assert_eq!(
        rows(
            &db,
            "SELECT principal_id, edition_id, href, mode FROM reader_chapter_completion"
        ),
        [[t("ada"), t("edition"), t("c1.xhtml"), t("coverage")]]
    );
    assert_eq!(rows(&db, "SELECT count(*) FROM confirmed_reading_range"), [[i(3)]]);
    sound(&db);
}

#[test]
fn chats_kept_before_search_existed_are_indexed_by_their_own_rows() {
    let message = |id: &str, seq: i32, text: &str| {
        format!(
            "INSERT INTO ai_message(id,thread_id,principal_id,role,parts,text,created_at,seq)
                VALUES('{id}','t','ada','reader','[]','{text}',1,{seq});"
        )
    };
    let (_dir, db) = upgraded(
        "101",
        &format!(
            "INSERT INTO library_connection(id, generation, base_url) VALUES('c', 1, 'https://library.test');
             INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active)
                VALUES('ada','c','1','Ada',X'00',1);
             INSERT INTO ai_thread(id,principal_id,title,mode,created_at,updated_at) VALUES('t','ada','Bells','ask',1,1);
             {}{}{}
             DELETE FROM ai_message WHERE id='gone';",
            message("gone", 1, "Who rang the bell?"),
            message("lantern", 2, "Why the lantern?"),
            message("bell", 3, "Whose bell is it?"),
        ),
    );
    db.execute(
        "INSERT INTO ai_message_search(ai_message_search,rank) VALUES('integrity-check',1)",
        [],
    )
    .unwrap();
    assert_eq!(
        rows(
            &db,
            "SELECT m.id FROM ai_message_search s JOIN ai_message m ON m.rowid=s.rowid WHERE ai_message_search MATCH 'bell'"
        ),
        [[t("bell")]]
    );
    assert_eq!(rows(&db, "SELECT count(*) FROM ai_message WHERE kept_out=1"), [[i(0)]]);
    sound(&db);
}

#[test]
fn what_a_books_chats_settled_keeps_its_place_and_its_book_when_projects_come() {
    let (_dir, db) = upgraded(
        "155",
        "INSERT INTO library_connection(id, generation, base_url) VALUES('c', 1, 'https://library.test');
         INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active)
            VALUES('ada','c','1','Ada',X'00',1);
         INSERT INTO library_series(id) VALUES('bells');
         INSERT INTO reading_edition(id,series_id,source_sha256,text_version) VALUES('e','bells','s','v');
         INSERT INTO ai_thread(id,principal_id,title,mode,book_id,created_at,updated_at)
            VALUES('t','ada','Bells','ask','bells',1,1);
         INSERT INTO ai_message(id,thread_id,principal_id,role,parts,text,created_at,seq)
            VALUES('m','t','ada','reader','[]','Who rang it?',1,1);
         INSERT INTO ai_memory(id,principal_id,space,space_id,kind,text,learned,by_reader,created_at,updated_at)
            VALUES('k','ada','book','bells','view','Mine.','Theirs.',1,1,2);
         INSERT INTO ai_memory_source(memory_id,message_id) VALUES('k','m');
         INSERT INTO ai_place(subject,subject_id,edition_id,section,utf16_offset,own)
            VALUES('message','m','e',0,5,1),('title','t','e',0,5,1),('item','k','e',NULL,0,1);
         INSERT INTO ai_forgotten(principal_id,subject,subject_id,forgotten_at) VALUES('ada','item','old',3);",
    );
    assert_eq!(
        rows(&db, "SELECT subject, book_id FROM ai_place ORDER BY subject"),
        [
            [t("item"), t("bells")],
            [t("message"), t("bells")],
            [t("title"), t("bells")]
        ]
    );
    assert_eq!(
        rows(&db, "SELECT space, space_id, text, learned, by_reader FROM ai_memory"),
        [[t("book"), t("bells"), t("Mine."), t("Theirs."), i(1)]]
    );
    assert_eq!(rows(&db, "SELECT message_id FROM ai_memory_source"), [[t("m")]]);
    assert_eq!(rows(&db, "SELECT subject_id FROM ai_forgotten"), [[t("old")]]);
    assert_eq!(
        rows(&db, "SELECT count(*) FROM ai_thread WHERE project_id IS NULL"),
        [[i(1)]]
    );
    db.execute("DELETE FROM ai_message WHERE id='m'", []).unwrap();
    assert_eq!(
        rows(&db, "SELECT count(*) FROM ai_memory"),
        [[i(0)]],
        "what a chat settled still goes with it"
    );
    sound(&db);
}

#[test]
fn a_book_already_private_from_ai_counts_under_every_id_it_goes_by() {
    let (_dir, db) = upgraded(
        "108",
        "INSERT INTO library_connection(id, generation, base_url) VALUES('fixture', 1, 'https://fixture.test');
         INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES('ada','fixture',1,'Ada',X'00',1);
         INSERT INTO library_series(id) VALUES('river'),('open'),('later');
         INSERT INTO work_alias VALUES('river-copy','river');
         INSERT INTO ai_book_policy VALUES('ada','river',1,3),('ada','open',0,2);",
    );
    let listed = "SELECT book_id FROM ai_private_book WHERE principal_id='ada' ORDER BY book_id";
    assert_eq!(rows(&db, listed), [[t("river")], [t("river-copy")]]);
    let recent = "SELECT count(*) FROM ai_private_book WHERE abs(since - unixepoch() * 1000) < 600000";
    assert_eq!(rows(&db, recent), [[i(2)]]);
    db.execute_batch(
        "UPDATE ai_book_hidden SET since=5;
         UPDATE ai_book_policy SET revision=4 WHERE book_id='river';
         INSERT INTO ai_book_policy VALUES('ada','later',1,1);",
    )
    .unwrap();
    let old = "SELECT DISTINCT since FROM ai_private_book WHERE book_id IN ('river','river-copy')";
    assert_eq!(rows(&db, old), [[i(5)]]);
    db.execute_batch("UPDATE ai_book_policy SET private=0").unwrap();
    assert_eq!(rows(&db, listed), Vec::<Vec<Value>>::new());
    db.execute_batch("UPDATE ai_book_policy SET private=1 WHERE book_id='river'")
        .unwrap();
    assert_eq!(rows(&db, recent), [[i(2)]]);
    sound(&db);
}

const ADMIN_AT_V118: &str =
    "INSERT INTO library_connection(id, generation, base_url) VALUES('kavita', 1, 'https://library.test');
         INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES
             ('ann','kavita',7,'Ann',X'00',1),('bob','kavita',8,'Bob',X'00',1);
         INSERT INTO reader_session VALUES(X'01','ann',9999999999),(X'02','ann',9999999999),(X'03','bob',9999999999);
         INSERT INTO reader_permission(principal_id,download,updated_at) VALUES('bob',0,1);
         INSERT INTO admin_account VALUES(1,'ann',5);
         INSERT INTO admin_trusted_device(verifier,secret_verifier,trusted_at) VALUES(X'01',X'AA',6);
         INSERT INTO admin_session VALUES(X'0A',9999999999);
         INSERT INTO admin_session_device VALUES(X'0A',X'01');
         INSERT INTO plugin_storage VALUES
             ('depth','reader/owner/marks','mine',1),
             ('depth','reader/bob/marks','bobs',1),
             ('both','reader/owner/marks','opened',1),
             ('both','reader/ann/marks','closed',1),
             ('both','shared','all',1);";

#[test]
fn the_admin_keeps_the_role_their_trusted_phone_and_what_a_plugin_kept_for_them() {
    let (_dir, db) = upgraded("118", ADMIN_AT_V118);
    assert_eq!(
        rows(&db, "SELECT principal_id, linked_at FROM admin_account"),
        [[t("ann"), i(5)]]
    );
    assert_eq!(
        rows(
            &db,
            "SELECT hex(verifier), hex(secret_verifier), trusted_at FROM admin_trusted_device"
        ),
        [[t("01"), t("AA"), i(6)]]
    );
    assert_eq!(
        rows(
            &db,
            "SELECT hex(d.verifier), hex(d.device) FROM admin_session s JOIN admin_session_device d USING(verifier)"
        ),
        [[t("0A"), t("01")]]
    );
    assert_eq!(
        rows(&db, "SELECT principal_id, download FROM reader_permission"),
        [[t("bob"), i(0)]]
    );
    assert_eq!(
        rows(
            &db,
            "SELECT plugin_id, key, value FROM plugin_storage ORDER BY plugin_id, key"
        ),
        [
            [t("both"), t("reader/ann/marks"), t("closed")],
            [t("both"), t("reader/owner/marks"), t("opened")],
            [t("both"), t("shared"), t("all")],
            [t("depth"), t("reader/ann/marks"), t("mine")],
            [t("depth"), t("reader/bob/marks"), t("bobs")],
            [t("depth"), t("reader/owner/marks"), t("mine")],
        ]
    );
    sound(&db);
}

#[test]
fn a_server_without_an_admin_leaves_what_plugins_kept_where_it_was() {
    let nobody = format!("{ADMIN_AT_V118} DELETE FROM admin_account;");
    let (_dir, db) = upgraded("118", &nobody);
    assert_eq!(rows(&db, "SELECT count(*) FROM admin_account"), [[i(0)]]);
    assert_eq!(rows(&db, "SELECT count(*) FROM plugin_storage"), [[i(5)]]);
    sound(&db);
}

#[test]
fn trust_ends_only_for_the_person_who_stops_being_an_admin() {
    let (_dir, db) = upgraded("118", ADMIN_AT_V118);
    db.execute_batch(
        "INSERT INTO admin_account VALUES('bob',7);
         INSERT INTO admin_trusted_device(verifier,trusted_at) VALUES(X'03',8);
         DELETE FROM admin_account WHERE principal_id='bob';",
    )
    .unwrap();
    assert_eq!(rows(&db, "SELECT hex(verifier) FROM admin_trusted_device"), [[t("01")]]);
    db.execute_batch("DELETE FROM admin_account WHERE principal_id='ann';")
        .unwrap();
    for table in ["admin_trusted_device", "admin_session_device", "admin_session"] {
        assert_eq!(rows(&db, &format!("SELECT count(*) FROM {table}")), [[i(0)]], "{table}");
    }
    sound(&db);
}

const MUSIC: &str = "INSERT INTO library_connection(id, generation, base_url) VALUES('fixture', 1, 'https://fixture.test');
         INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES('ada','fixture',1,'Ada',X'00',1);
         INSERT INTO music_folder VALUES('f1','Sample',5,6,0,NULL);
         INSERT INTO music_track(id,folder_id,path,stamp,state,title,words) VALUES('t-1','f1','tide.flac','1:2:3','ready','Tide','tide'),
             ('t-2','f1','torn.mp3','4:5:6','unplayable','torn','torn');
         INSERT INTO music_playlist VALUES('p-1','f1','Evening.m3u','7:8:9','Evening');
         INSERT INTO music_access VALUES('ada','server',7),('ada','hello-remote',8);
         INSERT INTO reader_music VALUES('ada','harbor','','','playlist','server','p-1','Evening',9),
             ('ada','harbor','harbor-e','c1.xhtml','none','','','',9),('ada','lantern','','','album','hello-remote','a','A',9);
         INSERT INTO reader_music_book VALUES('ada','harbor',1,9);";

#[test]
fn a_music_folder_moves_to_the_music_files_plugin_with_who_may_listen_and_what_they_chose() {
    let (_dir, db) = upgraded("110", MUSIC);
    let files = "wordperch-music-files";
    let adopt = "SELECT name, value FROM server_setting WHERE name LIKE 'plugins.adopt.%'";
    assert_eq!(
        rows(&db, adopt),
        [[t("plugins.adopt.wordperch-music-files"), t("waiting")]]
    );
    let folders = "SELECT id, plugin_id, directory, added_at, asked_at, looked_at, ready FROM plugin_folder";
    let folder = [t("f1"), t(files), t("Sample"), i(5), i(5), Value::Null, i(0)];
    assert_eq!(rows(&db, folders), [folder]);
    assert_eq!(
        rows(&db, "SELECT source, given_at FROM music_access ORDER BY source"),
        [[t("hello-remote"), i(8)], [t(files), i(7)]]
    );
    let chosen = "SELECT book_id, kind, source, item, title FROM reader_music ORDER BY book_id, href";
    let nothing = [t("harbor"), t("none"), t(""), t(""), t("")];
    let evening = [t("harbor"), t("playlist"), t(files), t("p-1"), t("Evening")];
    let elsewhere = [t("lantern"), t("album"), t("hello-remote"), t("a"), t("A")];
    assert_eq!(rows(&db, chosen), [evening, nothing, elsewhere]);
    let known = "SELECT id, position, value FROM plugin_record WHERE list='waiting' ORDER BY id";
    let waiting = [
        [t("p-1"), t("f1/Evening.m3u"), t("new\n7:8:9")],
        [t("t-1"), t("f1/tide.flac"), t("new\n1:2:3")],
        [t("t-2"), t("f1/torn.mp3"), t("new\n4:5:6")],
    ];
    assert_eq!(rows(&db, known), waiting);
    sound(&db);
}

#[test]
fn what_the_server_knew_of_a_music_folder_goes_only_once_the_plugin_has_read_it_all() {
    let (_dir, db) = upgraded("110", MUSIC);
    let kept = "SELECT (SELECT count(*) FROM music_folder), (SELECT count(*) FROM music_track)";
    let tell = |report: &str| {
        db.execute_batch(&format!("UPDATE plugin_folder SET {report}")).unwrap();
        rows(&db, kept)
    };
    assert_eq!(tell("looked_at=10, waiting=2, problem=NULL"), [[i(1), i(2)]]);
    assert_eq!(
        tell("looked_at=11, waiting=0, problem='folder_unavailable'"),
        [[i(1), i(2)]]
    );
    assert_eq!(tell("looked_at=12, waiting=0, problem=NULL"), [[i(0), i(0)]]);
    sound(&db);
}

#[test]
fn a_server_without_a_music_folder_gets_no_plugin() {
    let (_dir, db) = upgraded("110", "");
    for table in ["server_setting", "plugin_folder", "plugin_record", "plugin_storage"] {
        let found = rows(&db, &format!("SELECT * FROM {table}"));
        assert_eq!(found, Vec::<Vec<Value>>::new(), "{table}");
    }
}
