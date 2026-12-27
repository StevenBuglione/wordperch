#![cfg(test)]

use workspace_hack as _;

#[path = "common/readers.rs"]
mod readers;

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::Connection;
use wordperch_store::replace::{WITHOUT_WRITES, WentBack, prepare_going_back};
use wordperch_store::writes::import_writes;
use wordperch_store::{DATABASE_FILE, Migrator, Store, migrate, migrations, snapshot};

const FIRST_WRITES: u64 = 4;

const ACCESS_AND_ACCOUNTS: &[&str] = &[
    "AI agent activity",
    "AI agent tokens",
    "API key uses",
    "each provider account's groups",
    "independent accounts",
    "invitations",
    "metadata curators",
    "offline access",
    "reader passkeys",
    "readers' own accounts on other libraries",
    "reading app downloads",
    "reading app passwords",
    "scripts' API keys",
    "sign-in emails",
    "sign-in identities",
    "the owner's provider secret, sealed",
    "vault audit",
    "vault entries",
    "vault keys",
    "who may listen to which music",
    "who may watch",
];

const ASKED_AGAIN: &[&str] = &[
    "loans",
    "provider consents",
    "readers' automations",
    "readers' plugin choices",
    "what a reader agreed to before connecting an AI program",
    "where a reader lets book text be read aloud",
    "where a reader lets their voice be sent",
    "whether a reader knows their talks are saved",
];

const IMPORTED_LONG_AGO: &[&str] = &[
    "imported Markdown notes",
    "imported boards",
    "imported bookmark receipts",
    "imported note history",
    "imported outbox",
    "imported recordings",
];

const THE_SERVERS_OWN: &[&str] = &[
    "AI installs under way",
    "a book's identifiers",
    "folder queue",
    "libraries people add books to",
    "library progress",
    "metadata imports",
    "metadata occurrences",
    "metadata runs",
    "metadata schedule books",
    "metadata schedules",
    "plugin packages in OCI registries",
    "plugin registries",
    "plugin registry keys",
    "plugin storage",
    "plugins",
    "plugins from registries",
    "recent plugin updates",
    "reviewed plugins and the developer setting",
    "server settings",
    "source binding",
    "source order",
    "the author a book is shown under",
    "the folders the owner lets a plugin read",
    "the owner's music folders",
    "the series a book is shown in",
    "the version Go back returns to",
    "the video plugins that were asked",
    "versions the owner turned down",
    "what each source said about a book",
];

fn now() -> String {
    "2026-12-26T09:00:00Z".to_owned()
}

fn open(state: &Path) -> Connection {
    let db = Connection::open(state.join(DATABASE_FILE)).unwrap();
    db.pragma_update(None, "foreign_keys", true).unwrap();
    db
}

fn newest() -> u64 {
    migrations().last().unwrap().version.as_str().parse().unwrap()
}

const SET_UP: &[&str] = &[
    "library_connection",
    "library_member",
    "library_series",
    "library_copy",
    "folder_source",
    "folder_entry",
    "audiobook",
    "audiobook_recording",
    "source_state",
];

fn sets_up(sql: &str) -> bool {
    let table = sql.trim_start().strip_prefix("INSERT INTO ").unwrap_or_default();
    let end = table.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'));
    SET_UP.contains(&table.split_at(end.unwrap_or(0)).0)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Written {
    Everything,
    SetUp,
}

fn build(state: &Path, schema: u64, written: Written) {
    let assets = state.with_extension("assets");
    for (version, statements) in readers::history().filter(|(version, _)| *version <= schema) {
        up_to(state, &assets, *version);
        let db = open(state);
        if written == Written::Everything {
            readers::write(&db, *version);
            continue;
        }
        for sql in *statements {
            if *version < FIRST_WRITES || sets_up(sql) {
                db.execute_batch(sql)
                    .unwrap_or_else(|error| panic!("V{version}: {sql}: {error}"));
            }
        }
    }
    up_to(state, &assets, schema);
}

fn up_to(state: &Path, assets: &Path, version: u64) {
    let migration = migrations()
        .iter()
        .find(|migration| migration.version.as_str() == version.to_string())
        .unwrap();
    Migrator::new(state, assets).target(&migration.version).run().unwrap();
}

struct Trip {
    root: tempfile::TempDir,
}

impl Trip {
    fn new(schema: u64, written: Written) -> Self {
        Self::filled(schema, written, |_| {})
    }

    fn filled(schema: u64, written: Written, more: fn(&Connection)) -> Self {
        let trip = Self {
            root: tempfile::tempdir().unwrap(),
        };
        build(&trip.at("older"), schema, written);
        more(&open(&trip.at("older")));
        let store = Store::open(trip.at("older").join(DATABASE_FILE)).unwrap();
        snapshot::write(&store, &trip.at("backup"), None, &mut |_, _| true, &now).unwrap();
        trip
    }

    fn at(&self, name: &str) -> PathBuf {
        self.root.path().join(name)
    }

    fn upgraded(self) -> Self {
        fs::create_dir_all(self.at("live")).unwrap();
        fs::copy(
            self.at("older").join(DATABASE_FILE),
            self.at("live").join(DATABASE_FILE),
        )
        .unwrap();
        migrate(&self.at("live"), &self.at("live.assets")).unwrap();
        self
    }

    fn back(&self) -> WentBack {
        self.back_saving_to(&self.at("writes.json"))
    }

    fn back_saving_to(&self, file: &Path) -> WentBack {
        prepare_going_back(
            &self.at("live"),
            &self.at("live.assets"),
            &self.at("backup"),
            &self.at("ready"),
            file,
            &now,
        )
        .unwrap()
    }
}

fn told(name: &str, rows: &readers::Rows) -> readers::Rows {
    let numbered = ["notebook pages", "what notebook pages say"].contains(&name);
    rows.iter()
        .map(|row| row.iter().skip(usize::from(numbered)).cloned().collect())
        .collect()
}

fn everything_comes_back_to(schema: u64) -> Vec<String> {
    let trip = Trip::new(schema, Written::SetUp);
    build(&trip.at("live"), newest(), Written::Everything);
    build(&trip.at("whole"), schema, Written::Everything);
    let brought = trip.back().writes.unwrap();
    let wanted = readers::read(&open(&trip.at("whole")), schema);
    let found = readers::read(&open(&trip.at("ready")), schema);
    let missing: BTreeSet<&str> = wanted
        .iter()
        .filter(|(name, rows)| found.get(*name).map(|found| told(name, found)) != Some(told(name, rows)))
        .map(|(name, _)| *name)
        .collect();
    let left: BTreeSet<&str> = [ACCESS_AND_ACCOUNTS, ASKED_AGAIN, IMPORTED_LONG_AGO, THE_SERVERS_OWN]
        .concat()
        .into_iter()
        .filter(|name| wanted.contains_key(name))
        .collect();
    assert_eq!(missing, left, "from {schema}: {brought:#?}");
    brought.left_out
}

const SINCE_THE_UPDATE: &[&str] = &[
    "UPDATE notebook_page SET title='What the tide returns', revision=3, title_revision=3, updated_at=1800000000000 WHERE id='page-tide'",
    "UPDATE notebook_block SET text='The tide returns what Kay forgets.', revision=3 WHERE page_id='page-tide' AND id='b1'",
    "INSERT INTO notebook_block(page_id,id,sort,kind,text,author,revision,content_change,order_change)
         VALUES('page-tide','b2','j','paragraph','A second line.','reader',3,'change-3','change-3')",
    "INSERT INTO notebook_source VALUES('page-tide','b2',0,'passage',NULL,1)",
    "INSERT INTO notebook_change VALUES('change-3','alice','operation-3','6666','reader',NULL,NULL,'{}',1800000000000,NULL,NULL)",
    "INSERT INTO notebook_change_page VALUES('change-3','page-tide',0,3,'{}')",
    "UPDATE notebook_page SET deleted_at=1800000001000, revision=2, updated_at=1800000001000 WHERE id='page-kay'",
    "INSERT INTO notebook_page(id,principal_id,kind,author,title,title_by,title_revision,title_change,layout,layout_by,layout_change,revision,created_at,updated_at,state_change)
         VALUES('page-new','alice','page','reader','Gulls','reader',1,'change-4','plain','reader','change-4',1,1800000002000,1800000002000,'change-4')",
    "INSERT INTO notebook_block(page_id,id,sort,kind,text,author,revision,content_change,order_change)
         VALUES('page-new','b1','i','paragraph','Gulls keep watch.','reader',1,'change-4','change-4')",
    "INSERT INTO notebook_link VALUES('page-new','b1','page-tide')",
    "INSERT INTO ai_message(id,thread_id,principal_id,role,parts,text,created_at,seq)
         VALUES('message-new','thread-1','alice','reader','[]','And the lighthouse?',1800000003000,90)",
    "UPDATE ai_thread SET updated_at=1800000003000, last_line='And the lighthouse?' WHERE id='thread-1'",
    "INSERT INTO ai_thread(id,principal_id,title,mode,created_at,updated_at) VALUES('thread-new','alice','Lamps','book',1800000004000,1800000004000)",
    "INSERT INTO ai_book_policy VALUES('alice','harbor',1,1)",
    "DELETE FROM voice_consent WHERE principal_id='alice'",
    "UPDATE reader_spend_consent SET daily=per_task, revision=revision+1 WHERE principal_id='alice'",
    "DELETE FROM music_access WHERE principal_id='alice'",
    "INSERT INTO music_access VALUES('bob','server',1800000005)",
    "UPDATE automation SET paused=1, updated_at=1800000006 WHERE principal_id='alice'",
    "UPDATE library_reader SET active=0 WHERE id='bob'",
    "DELETE FROM reader_font",
    "INSERT INTO library_series VALUES('storm')",
    "INSERT INTO library_copy(id,work_id,connection_id,upstream_series,upstream_chapter,link,linked_at) VALUES('storm','storm','kavita','3','0','origin',1800000007)",
    "INSERT INTO reading_edition VALUES('storm-e','storm','cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc','epub-text-v1')",
    "INSERT INTO reader_note(id,principal_id,book_id,edition_id,href,start_offset,end_offset,quote,body,chapter,created_at,updated_at)
         VALUES('note-storm','alice','storm','storm-e','s1.xhtml',0,4,'Wind','New book.',1,1800000008,1800000008)",
    "INSERT INTO reader_font VALUES('font-new-one','alice','Gull','Regular',400,0,0,'ttf','gull.ttf','Latin',3,'dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd',x'00FF10',1800000009)",
];

fn asked(db: &Connection, sql: &str) -> String {
    let rows = readers::rows(db, sql);
    let words = rows.into_iter().map(|row| {
        let row: Vec<String> = row
            .into_iter()
            .map(|value| value.unwrap_or_else(|| "-".to_owned()))
            .collect();
        row.join("|")
    });
    words.collect::<Vec<_>>().join("\n")
}

fn everything_in(database: &Path) -> Vec<(String, readers::Rows)> {
    let db = Connection::open(database).unwrap();
    let tables = readers::rows(
        &db,
        "SELECT name FROM sqlite_schema WHERE type='table' AND name NOT LIKE '%\\_search%' ESCAPE '\\' ORDER BY 1",
    );
    tables
        .into_iter()
        .filter_map(|mut row| row.remove(0))
        .map(|table| {
            let rows = readers::rows(&db, &format!("SELECT * FROM \"{table}\""));
            (table, rows)
        })
        .collect()
}

#[test]
fn what_changed_since_the_update_comes_back_once_and_nothing_else_opens() {
    let trip = Trip::new(newest(), Written::Everything).upgraded();
    let live = open(&trip.at("live"));
    for sql in SINCE_THE_UPDATE {
        live.execute_batch(sql).unwrap_or_else(|error| panic!("{sql}: {error}"));
    }
    drop(live);
    let went = trip.back();
    let brought = went.writes.unwrap();
    assert!(went.access_kept);
    let ready = open(&trip.at("ready"));
    for (sql, wanted) in [
        (
            "SELECT id,title,revision,deleted_at IS NULL FROM notebook_page ORDER BY id",
            "page-kay|Kay|2|0\npage-new|Gulls|1|1\npage-tide|What the tide returns|3|1",
        ),
        (
            "SELECT page_id,id,text FROM notebook_block WHERE page_id<>'page-kay' ORDER BY 1,2",
            "page-new|b1|Gulls keep watch.\npage-tide|b1|The tide returns what Kay forgets.\npage-tide|b2|A second line.",
        ),
        (
            "SELECT p.id FROM notebook_page p JOIN notebook_page_search s ON s.rowid=p.row WHERE notebook_page_search MATCH 'returns'",
            "page-tide",
        ),
        (
            "SELECT target_id FROM notebook_link WHERE page_id='page-new'",
            "page-tide",
        ),
        ("SELECT kind FROM notebook_source WHERE block_id='b2'", "passage"),
        (
            "SELECT page_id FROM notebook_change_page WHERE change_id='change-3'",
            "page-tide",
        ),
        (
            "SELECT text FROM ai_message WHERE id='message-new'",
            "And the lighthouse?",
        ),
        ("SELECT title FROM ai_thread WHERE id='thread-new'", "Lamps"),
        (
            "SELECT last_line FROM ai_thread WHERE id='thread-1'",
            "And the lighthouse?",
        ),
        ("SELECT private FROM ai_book_policy WHERE book_id='harbor'", "1"),
        ("SELECT count(*) FROM voice_consent WHERE principal_id='alice'", "0"),
        (
            "SELECT count(*) FROM reader_spend_consent WHERE principal_id='alice'",
            "0",
        ),
        ("SELECT count(*) FROM music_access", "0"),
        (
            "SELECT paused, secret IS NOT NULL FROM automation WHERE principal_id='alice'",
            "1|1",
        ),
        ("SELECT active FROM library_reader WHERE id='bob'", "0"),
        ("SELECT body FROM reader_note WHERE id='note-storm'", "New book."),
        ("SELECT id, hex(data) FROM reader_font", "font-new-one|00FF10"),
        ("PRAGMA foreign_key_check", ""),
    ] {
        assert_eq!(asked(&ready, sql), wanted, "{sql}");
    }
    assert_eq!(
        brought.left_out,
        [
            "spending limits: given or changed since, so it has to be given again (1)",
            "who may use music: given or changed since, so it has to be given again (1)",
        ]
    );
    let older = open_file(&trip.at("ready").join(WITHOUT_WRITES));
    assert_eq!(
        asked(&older, "SELECT title FROM notebook_page WHERE id='page-tide'"),
        "What the tide keeps"
    );
    drop((ready, older));

    let before = everything_in(&trip.at("ready").join(DATABASE_FILE));
    let store = Store::open(trip.at("ready").join(DATABASE_FILE)).unwrap();
    let again = import_writes(&store, &trip.at("writes.json")).unwrap();
    assert_eq!((again.applied, again.removed, again.replaced), (vec![], vec![], None));
    assert_eq!(before, everything_in(&trip.at("ready").join(DATABASE_FILE)));
}

fn open_file(file: &Path) -> Connection {
    Connection::open(file).unwrap()
}

#[test]
fn a_choice_about_a_tv_that_the_older_version_lacks_is_named() {
    let trip = Trip::new(newest(), Written::Everything).upgraded();
    let live = open(&trip.at("live"));
    live.execute_batch(
        "ALTER TABLE display_device ADD COLUMN later INTEGER NOT NULL DEFAULT 1;
         INSERT INTO display_device(id,principal_id,name,verifier,expires_at,later)
             VALUES('tv-off','alice','Den','verifier-1',9999999999,0),('tv-on','alice','Hall','verifier-2',9999999999,1)",
    )
    .unwrap();
    drop(live);
    let brought = trip.back().writes.unwrap();
    assert_eq!(
        brought.left_out,
        ["TVs: a choice made for them has no place in this version, so check what they may do (1)"]
    );
    assert_eq!(
        asked(&open(&trip.at("ready")), "SELECT count(*) FROM display_device"),
        "2"
    );
}

const EDITED_BOOK: &str = "
    CREATE TABLE wider(copy_id TEXT NOT NULL, field TEXT NOT NULL CHECK (field IN
        ('title','authors','series','number','description','date','language')), value TEXT NOT NULL,
        edited_by TEXT, edited_at INTEGER NOT NULL, PRIMARY KEY (copy_id, field)) STRICT;
    INSERT INTO wider SELECT * FROM own_detail;
    DROP TABLE own_detail;
    ALTER TABLE wider RENAME TO own_detail;
    INSERT OR REPLACE INTO own_detail VALUES('diary','title','\"A Quiet Diary\"','alice',1800000000),
        ('diary','series','\"Harbour Diaries\"','alice',1800000000),('diary','number','2','alice',1800000000)";

#[test]
fn details_of_a_book_that_the_older_version_can_hold_come_along_and_the_others_are_named() {
    for schema in [146, 144] {
        let trip = Trip::new(schema, Written::Everything).upgraded();
        open(&trip.at("live")).execute_batch(EDITED_BOOK).unwrap();
        let brought = trip.back().writes.unwrap();
        assert_eq!(
            brought.left_out,
            ["own book details: this version can't store what was chosen (2)"],
            "{schema}"
        );
        let edits = "SELECT field,value FROM own_detail WHERE copy_id='diary' AND edited_at=1800000000";
        assert_eq!(
            asked(&open(&trip.at("ready")), edits),
            "title|\"A Quiet Diary\"",
            "{schema}"
        );
        let file = fs::read_to_string(trip.at("writes.json")).unwrap();
        assert!(file.contains("Harbour Diaries"), "{schema}");
    }
}

const TVS: &str = "INSERT INTO display_device(id,principal_id,name,verifier,expires_at,own_ai)
    VALUES('tv-no','alice','Den','verifier-1',9999999999,0),('tv-plans','alice','Hall','verifier-2',9999999999,2),
          ('tv-all','alice','Loft','verifier-3',9999999999,1)";

#[test]
fn a_tv_that_may_not_use_all_ai_is_signed_out_where_the_older_version_cannot_stop_it() {
    for (schema, file, signed_out, left) in [
        (145, "writes.json", 2, "tv-all"),
        (145, "no such folder/writes.json", 2, "tv-all"),
        (138, "writes.json", 2, "tv-all"),
        (newest(), "writes.json", 0, "tv-all\ntv-no\ntv-plans"),
    ] {
        let trip = Trip::new(schema, Written::SetUp).upgraded();
        open(&trip.at("live")).execute_batch(TVS).unwrap();
        let went = trip.back_saving_to(&trip.at(file));
        assert_eq!(
            (went.tvs_signed_out, went.writes.is_ok()),
            (signed_out, file == "writes.json"),
            "{schema}"
        );
        for database in [DATABASE_FILE, WITHOUT_WRITES] {
            let db = open_file(&trip.at("ready").join(database));
            assert_eq!(
                asked(&db, "SELECT id FROM display_device ORDER BY id"),
                left,
                "{schema} {database}"
            );
        }
        if let Ok(brought) = went.writes {
            assert_eq!(brought.left_out, Vec::<String>::new());
        }
    }
}

#[test]
fn a_consent_withdrawn_since_is_withdrawn_when_the_file_is_added_by_hand() {
    let trip = Trip::new(newest(), Written::Everything).upgraded();
    open(&trip.at("live"))
        .execute_batch("DELETE FROM voice_consent WHERE principal_id='alice'")
        .unwrap();
    trip.back().writes.unwrap();
    let older = trip.at("ready").join(WITHOUT_WRITES);
    let consents = "SELECT count(*) FROM voice_consent WHERE principal_id='alice'";
    let imported = import_writes(&Store::open(older.clone()).unwrap(), &trip.at("writes.json")).unwrap();
    assert_eq!(asked(&open_file(&older), consents), "0", "{imported:?}");
}

#[test]
fn when_it_fails_the_older_data_is_as_it_was_and_the_way_back_goes_on() {
    let trip = Trip::new(newest(), Written::Everything).upgraded();
    open(&trip.at("live")).execute_batch(SINCE_THE_UPDATE[0]).unwrap();
    let went = trip.back_saving_to(&trip.at("no such folder/writes.json"));
    assert!(went.writes.is_err(), "{went:?}");
    let ready = trip.at("ready");
    assert_eq!(
        everything_in(&ready.join(DATABASE_FILE)),
        everything_in(&ready.join(WITHOUT_WRITES))
    );
    let title = "SELECT title FROM notebook_page WHERE id='page-tide'";
    assert_eq!(asked(&open(&ready), title), "What the tide keeps");
    let files: BTreeSet<_> = fs::read_dir(&ready)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(files, [DATABASE_FILE, WITHOUT_WRITES].map(Into::into).into());
}

#[test]
fn a_text_changed_on_both_sides_is_set_aside_and_named() {
    let trip = Trip::new(newest(), Written::Everything).upgraded();
    let live = open(&trip.at("live"));
    live.execute_batch(SINCE_THE_UPDATE[0]).unwrap();
    live.execute_batch(
        "UPDATE reader_note SET body='Written on the newer one.', revision=8, updated_at=1800000000 WHERE id='note-1'",
    )
    .unwrap();
    drop(live);
    trip.back().writes.unwrap();
    let older = trip.at("ready").join(WITHOUT_WRITES);
    let store = Store::open(older.clone()).unwrap();
    open_file(&older)
        .execute_batch(
            "UPDATE notebook_page SET title='Written after going back', revision=3, updated_at=1700009999999 WHERE id='page-tide';
             UPDATE reader_note SET body='Newest of all.', revision=4, updated_at=1900000000 WHERE id='note-1'",
        )
        .unwrap();
    let imported = import_writes(&store, &trip.at("writes.json")).unwrap();
    assert_eq!(imported.kept_newer, [("notes".to_owned(), 1)]);
    let aside = fs::read_to_string(imported.replaced.unwrap()).unwrap();
    assert!(aside.contains("Written after going back"), "{aside}");
    let db = open_file(&older);
    assert_eq!(
        asked(&db, "SELECT body FROM reader_note WHERE id='note-1'"),
        "Newest of all."
    );
    assert_eq!(
        asked(&db, "SELECT title FROM notebook_page WHERE id='page-tide'"),
        "What the tide returns"
    );
    let again = import_writes(&store, &trip.at("writes.json")).unwrap();
    assert_eq!((again.applied, again.replaced), (vec![], None));
}

const WATCHED: &str = "
    INSERT INTO screen_works(id,kind,parent,number,title,name,added_at,filed) VALUES('series','SERIES',NULL,NULL,'The Coast','the coast',1800000000,'coast');
    INSERT INTO screen_works(id,kind,parent,number,title,name,added_at) VALUES('season','SEASON',NULL,1,'Season 1','season 1',1800000000),
        ('unseen','FILM',NULL,NULL,'Unseen','unseen',1800000000);
    INSERT INTO screen_works(rowid,id,kind,parent,number,title,name,added_at) VALUES(-2,'episode','EPISODE','season',1,'Low Water','low water',1800000000);
    UPDATE screen_works SET rowid=-1, parent='series' WHERE id='season';
    INSERT INTO screen_identifiers VALUES('series','name','the coast|');
    INSERT INTO watch_places VALUES('alice','episode',600000,1800000,NULL,1,1800000000000,'Tablet'),
        ('bob','episode',0,1800000,1800000000000,0,1800000000000,NULL);
    UPDATE watch_places SET at_ms=0, going=0, finished_at=1800000000000, changed_at=1800000000000 WHERE principal_id='alice' AND work='film-1';
    INSERT INTO watch_history VALUES('play-2','alice','episode',1799999000000,1800000000000);
    DELETE FROM watch_off_tv;
    INSERT INTO watch_off_tv VALUES('alice','series');
    UPDATE screen_works SET filed='harbour again' WHERE id='film-1';
    INSERT INTO video_access VALUES('bob','video.example','',1800000000);
    DELETE FROM video_access WHERE principal_id='alice'";

const ACCESS_TO_FILMS: &str = "who may see films: given or changed since, so it has to be given again (1)";

#[test]
fn places_in_films_come_back_with_their_series_and_who_may_watch_never_does() {
    let trip = Trip::new(newest(), Written::Everything).upgraded();
    open(&trip.at("live")).execute_batch(WATCHED).unwrap();
    let brought = trip.back().writes.unwrap();
    let ready = open(&trip.at("ready"));
    for (sql, wanted) in [
        (
            "SELECT principal_id,work,at_ms,going,finished_at IS NOT NULL FROM watch_places ORDER BY 1,2",
            "alice|episode|600000|1|0\nalice|film-1|0|0|1\nbob|episode|0|0|1",
        ),
        (
            "SELECT id,work FROM watch_history ORDER BY id",
            "play-1|film-1\nplay-2|episode",
        ),
        ("SELECT work FROM watch_off_tv", "series"),
        (
            "SELECT id,parent,filed FROM screen_works WHERE id<>'film-1' ORDER BY id",
            "episode|season|-\nseason|series|-\nseries|-|coast",
        ),
        ("SELECT value FROM screen_identifiers WHERE work='series'", "the coast|"),
        ("SELECT count(*) FROM video_access", "0"),
        ("PRAGMA foreign_key_check", ""),
    ] {
        assert_eq!(asked(&ready, sql), wanted, "{sql}");
    }
    assert_eq!(brought.left_out, [ACCESS_TO_FILMS]);
    drop(ready);
    let before = everything_in(&trip.at("ready").join(DATABASE_FILE));
    let store = Store::open(trip.at("ready").join(DATABASE_FILE)).unwrap();
    let again = import_writes(&store, &trip.at("writes.json")).unwrap();
    assert_eq!((again.applied, again.removed, again.replaced), (vec![], vec![], None));
    assert_eq!(before, everything_in(&trip.at("ready").join(DATABASE_FILE)));
}

const OWN_DATES: &str = r#"
    INSERT INTO home_date(id,title,starts,ends,words,created_at,yearly) VALUES
        ('date-new','Winter club','2027-01-04','2027-01-05','["snow"]',1800000000,0),
        ('date-year','Ada''s birthday','1990-05-04','1990-05-04','[]',1800000000,1);
    UPDATE home_setting SET body='{"holidays":false,"frozen":null,"off":["summer"],"pinned":null}'"#;

#[test]
fn places_in_films_and_yearly_dates_are_named_where_the_older_version_has_no_place_for_them() {
    let trip = Trip::new(147, Written::Everything).upgraded();
    let live = open(&trip.at("live"));
    readers::write(&live, readers::WATCHING);
    live.execute_batch(WATCHED).unwrap();
    live.execute_batch(OWN_DATES).unwrap();
    drop(live);
    let brought = trip.back().writes.unwrap();
    let mut left_out = brought.left_out;
    left_out.sort();
    assert_eq!(
        left_out,
        [
            "dates on the home page: a part of them has no place in this version (1)",
            "dates on the home page: this version shows no books for a date without words (1)",
            "films kept off shared screens: this build has nowhere to keep them (1)",
            "films watched: this build has nowhere to keep them (2)",
            "places in films: this build has nowhere to keep them (3)",
            "the home page: this version can't leave out holidays, so they show again (1)",
            ACCESS_TO_FILMS,
        ]
    );
    let ready = open(&trip.at("ready"));
    assert_eq!(
        asked(
            &ready,
            "SELECT id,starts,words FROM home_date WHERE created_at=1800000000 ORDER BY id"
        ),
        "date-new|2027-01-04|[\"snow\"]\ndate-year|1990-05-04|[]"
    );
    assert_eq!(asked(&ready, "SELECT count(*) FROM video_access"), "0");
    let file = fs::read_to_string(trip.at("writes.json")).unwrap();
    assert!(file.contains("\"at_ms\": 600000") && file.contains("\"yearly\": 1"));
}

#[test]
fn own_dates_and_the_holidays_switch_come_back_whole() {
    let trip = Trip::new(newest(), Written::Everything).upgraded();
    open(&trip.at("live")).execute_batch(OWN_DATES).unwrap();
    let brought = trip.back().writes.unwrap();
    assert_eq!(brought.left_out, Vec::<String>::new());
    let ready = open(&trip.at("ready"));
    assert_eq!(
        asked(&ready, "SELECT yearly,words FROM home_date WHERE id='date-year'"),
        "1|[]"
    );
    assert_eq!(
        asked(&ready, "SELECT json_extract(body,'$.holidays') FROM home_setting"),
        "0"
    );
}

const HELPED: &str = r#"
    UPDATE helper SET state='stopped' WHERE id='helper-1';
    INSERT INTO helper_row VALUES('helper-1','alice','picks',1,'tides','{"values":{"book":{"book":"tides"}},"reached":[]}');
    UPDATE helper_due SET next_day=19686, next_at=1701000000, look_at=1701000000 WHERE helper_id='helper-1';
    INSERT INTO helper_run VALUES('run-2','helper-1','alice',1,'pick','time','time:pick:0:1701000000',19679,1701000000,9,'done','Today.',1,'gone-book',NULL);
    INSERT INTO helper_run_row VALUES('run-2','alice',0,'picks','tides',NULL,'{}');
    INSERT INTO helper SELECT 'helper-2',principal_id,example,'Paused one',icon,file,chosen,1,'paused',0,1,'request-9',1800000000,1800000000 FROM helper;
    INSERT INTO helper_reader VALUES('bob','Europe/Madrid','es',NULL,NULL,1);
    UPDATE helper_reader SET zone='Europe/Madrid' WHERE principal_id='alice';
    UPDATE helper_server SET off=1"#;

#[test]
fn helpers_come_back_with_what_they_collected_and_none_that_was_stopped_runs_again() {
    let trip = Trip::new(newest(), Written::Everything).upgraded();
    open(&trip.at("live")).execute_batch(HELPED).unwrap();
    let brought = trip.back().writes.unwrap();
    assert_eq!(brought.left_out, Vec::<String>::new());
    let ready = open(&trip.at("ready"));
    for (sql, wanted) in [
        (
            "SELECT id,state FROM helper ORDER BY id",
            "helper-1|stopped\nhelper-2|paused",
        ),
        ("SELECT book_id FROM helper_row ORDER BY position", "harbor\ntides"),
        ("SELECT helper_id,next_day FROM helper_due", "helper-1|19686"),
        (
            "SELECT id,book_id FROM helper_run ORDER BY id",
            "run-1|harbor\nrun-2|gone-book",
        ),
        ("SELECT count(*) FROM helper_run_row WHERE run_id='run-2'", "1"),
        (
            "SELECT principal_id,zone,off FROM helper_reader ORDER BY 1",
            "alice|Europe/Madrid|0\nbob|Europe/Madrid|1",
        ),
        ("SELECT off FROM helper_server", "1"),
    ] {
        assert_eq!(asked(&ready, sql), wanted, "{sql}");
    }
    drop(ready);
    let database = trip.at("ready").join(DATABASE_FILE);
    let before = everything_in(&database);
    let store = Store::open(&database).unwrap();
    let again = import_writes(&store, &trip.at("writes.json")).unwrap();
    assert_eq!((again.applied, again.kept_newer), (vec![], vec![]));
    drop(store);
    assert_eq!(before, everything_in(&database));

    let older = trip.at("ready").join(WITHOUT_WRITES);
    let store = Store::open(&older).unwrap();
    let by_hand = import_writes(&store, &trip.at("writes.json")).unwrap();
    assert!(by_hand.kept_newer.contains(&("helpers".to_owned(), 1)), "{by_hand:?}");
    drop(store);
    assert_eq!(asked(&open_file(&older), "SELECT off FROM helper_server"), "1");
}

#[test]
fn a_helper_removed_since_does_not_come_back() {
    let trip = Trip::new(newest(), Written::Everything).upgraded();
    open(&trip.at("live"))
        .execute_batch("DELETE FROM helper WHERE id='helper-1'")
        .unwrap();
    trip.back();
    let ready = open(&trip.at("ready"));
    for table in [
        "helper",
        "helper_version",
        "helper_row",
        "helper_due",
        "helper_run",
        "helper_run_row",
    ] {
        assert_eq!(asked(&ready, &format!("SELECT count(*) FROM {table}")), "0", "{table}");
    }
}

#[test]
fn helpers_an_admin_allowed_again_since_stay_off_and_that_is_named() {
    let trip = Trip::filled(newest(), Written::Everything, |db| {
        db.execute_batch("UPDATE helper_server SET off=1; UPDATE helper_reader SET off=1")
            .unwrap();
    })
    .upgraded();
    open(&trip.at("live"))
        .execute_batch("UPDATE helper_server SET off=0; UPDATE helper_reader SET off=0")
        .unwrap();
    let brought = trip.back().writes.unwrap();
    assert_eq!(
        brought.left_out,
        [
            "readers' settings for helpers: allowed again since, so it has to be allowed again (1)",
            "whether anybody may use helpers: allowed again since, so it has to be allowed again (1)",
        ]
    );
    let ready = open(&trip.at("ready"));
    let sql = "SELECT off FROM helper_server UNION ALL SELECT off FROM helper_reader";
    assert_eq!(asked(&ready, sql), "1\n1");
}

#[test]
fn a_version_without_helpers_names_them() {
    let trip = Trip::new(readers::WATCHING, Written::Everything).upgraded();
    let live = open(&trip.at("live"));
    readers::write(&live, newest());
    live.execute_batch(HELPED).unwrap();
    drop(live);
    let left_out = trip.back().writes.unwrap().left_out;
    let helpers = "helpers: this build has nowhere to keep them (2)";
    assert!(left_out.iter().any(|named| named == helpers), "{left_out:?}");
}

#[test]
fn everything_a_reader_wrote_comes_back() {
    everything_comes_back_to(newest());
}

#[test]
fn everything_a_released_version_can_store_comes_back_to_it() {
    let left_out = everything_comes_back_to(138);
    for named in [
        "questions about a chapter",
        "audiobook places",
        "links between books and films",
    ] {
        let named = format!("{named}: this build has nowhere to keep them");
        assert!(
            left_out.iter().any(|line| line.starts_with(&named)),
            "{named}: {left_out:#?}"
        );
    }
}

const BOOKS: u32 = 6_000;
const NOTES: u32 = 20_000;

fn fill(db: &Connection) {
    db.execute_batch(&format!(
        "CREATE TEMP TABLE n AS WITH RECURSIVE c(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM c WHERE i<{NOTES}) SELECT i FROM c;
         INSERT INTO library_series(id) SELECT 'large-'||i FROM n WHERE i<={BOOKS};
         INSERT INTO library_copy(id,work_id,connection_id,upstream_series,upstream_chapter,link,linked_at)
             SELECT 'large-'||i,'large-'||i,'kavita','large-'||i,'0','origin',1700000000 FROM n WHERE i<={BOOKS};
         INSERT INTO reading_edition SELECT 'large-e-'||i,'large-'||i,printf('%064d',i),'epub-text-v1' FROM n WHERE i<={BOOKS};
         INSERT INTO reader_note(id,principal_id,book_id,edition_id,href,start_offset,end_offset,quote,body,chapter,created_at,updated_at)
             SELECT 'large-n-'||i,'alice','large-'||(i%{BOOKS}+1),'large-e-'||(i%{BOOKS}+1),'c1.xhtml',i,i+40,
                 'A sentence that somebody marked while reading.','What it made them think of, in a line or two.',1,1700000000+i,1700000000+i FROM n;"
    ))
    .unwrap();
}

#[test]
#[ignore = "takes long: run it to measure how long a large library needs"]
fn a_large_library_goes_back() {
    for (changed, what) in [("i%40=0", "500 notes"), ("1", "every note")] {
        let trip = Trip::filled(newest(), Written::Everything, fill).upgraded();
        open(&trip.at("live"))
            .execute_batch(&format!(
                "CREATE TEMP TABLE n AS WITH RECURSIVE c(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM c WHERE i<{NOTES}) SELECT i FROM c;
                 UPDATE reader_note SET body='Thought about again.', revision=revision+1, updated_at=1800000000
                     WHERE id IN (SELECT 'large-n-'||i FROM n WHERE {changed})"
            ))
            .unwrap();
        let size = fs::metadata(trip.at("live").join(DATABASE_FILE)).unwrap().len() / 1_000_000;
        let started = std::time::Instant::now();
        let brought = trip.back().writes.unwrap();
        let took = started.elapsed();
        assert_eq!((brought.brought, brought.left_out), (brought.written, vec![]));
        println!(
            "{BOOKS} books, {NOTES} notes, {size} MB, {what} changed: {took:.1?} for {}",
            brought.written
        );
    }
}
