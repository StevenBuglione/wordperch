use rusqlite::params;
use serde_json::{Value, json};
use wordperch_testkit::library::data::SECTIONS;

use super::linked::{LIBRARY, Linked};

pub(in crate::api) struct Volume<'a> {
    pub(in crate::api) id: &'a str,
    pub(in crate::api) series: (i64, &'a str),
    pub(in crate::api) number: Option<f64>,
    pub(in crate::api) writers: &'a [(i64, &'a str)],
    pub(in crate::api) words: i64,
    pub(in crate::api) genres: &'a [&'a str],
    pub(in crate::api) year: Option<i32>,
    pub(in crate::api) section: usize,
}

pub(in crate::api) const TV: &str = "ttttttttttttttttttttttttttttttttttttttttttt";

pub(in crate::api) const PLAIN: Volume<'static> = Volume {
    id: "",
    series: (0, ""),
    number: None,
    writers: &[(7, "Mae Linden")],
    words: 0,
    genres: &[],
    year: None,
    section: 0,
};

pub(in crate::api) struct Stocked {
    pub(in crate::api) linked: Linked,
    pub(in crate::api) ada: String,
}

impl Stocked {
    pub(in crate::api) async fn with(volumes: &[Volume<'_>]) -> Self {
        let linked = Linked::new().await;
        let db = &linked.house.db;
        let ada: String = db
            .query_row("SELECT principal_id FROM reader_account", [], |row| row.get(0))
            .unwrap();
        db.execute(
            "INSERT INTO catalog_sync(principal_id,connection_id,started_at,finished_at,series_total,series_done)
             VALUES(?,?,4000000000,4000000000,1,1)",
            [&ada, LIBRARY],
        )
        .unwrap();
        let stocked = Self { linked, ada };
        for (chapter, volume) in (100_i64..).zip(volumes) {
            stocked.stock(chapter, volume);
        }
        stocked
    }

    pub(in crate::api) fn run(&self, sql: &str, args: impl rusqlite::Params) {
        self.linked.house.db.execute(sql, args).unwrap();
    }

    fn stock(&self, chapter: i64, volume: &Volume<'_>) {
        let (series, name) = volume.series;
        let title = volume.id.replace('-', " ");
        let section = SECTIONS[volume.section].id;
        let lead = volume.writers.first().map(|(_, writer)| *writer);
        self.run("INSERT INTO library_series(id) VALUES(?)", [volume.id]);
        self.run(
            "INSERT INTO library_copy(id,work_id,connection_id,upstream_series,upstream_chapter,link,linked_at)
             VALUES(?1,?1,?2,?3,?4,'origin',0)",
            params![volume.id, LIBRARY, series, chapter],
        );
        self.run(
            "INSERT INTO catalog_series(connection_id,upstream_id,library_id,name,sort_name,added_at,changed_at,book_count,seen,
                 first_book,author)
             VALUES(?1,?2,?3,?4,lower(?4),'2026-04-01','2026-04-01',1,1,?5,?6)
             ON CONFLICT(connection_id,upstream_id) DO UPDATE SET book_count=book_count+1",
            params![LIBRARY, series, section, name, volume.id, lead],
        );
        self.run(
            "INSERT INTO catalog_book(connection_id,upstream_series,upstream_chapter,copy_id,book_id,position,number,title,
                 sort_title,added_at,word_count,pages,genres,release_year)
             VALUES(?1,?2,?3,?4,?4,?3,?5,?6,lower(?6),'2026-04-01',?7,100,?8,?9)",
            params![
                LIBRARY,
                series,
                chapter,
                volume.id,
                volume.number,
                title,
                volume.words,
                json!(volume.genres).to_string(),
                volume.year
            ],
        );
        for (position, (person, writer)) in (0_i64..).zip(volume.writers) {
            self.run(
                "INSERT INTO catalog_writer VALUES(?,?,?,?,?,?)",
                params![LIBRARY, series, chapter, person, writer, position],
            );
        }
    }

    pub(in crate::api) fn read_elsewhere(&self, book: &str, pages: i64, at: &str) {
        self.run(
            "INSERT INTO catalog_progress(principal_id,connection_id,upstream_series,upstream_chapter,pages_read,last_read_at)
             SELECT ?,connection_id,upstream_series,upstream_chapter,?,? FROM catalog_book WHERE book_id=?",
            params![self.ada, pages, at, book],
        );
    }

    pub(in crate::api) fn finish(&self, reader: &str, book: &str, at: i64) {
        self.run(
            "INSERT OR REPLACE INTO reader_book_mark(principal_id,book_id,mark,at) VALUES(?,?,'finished',?)",
            params![reader, book, at],
        );
        self.run(
            "INSERT OR IGNORE INTO reader_finish_event(principal_id,book_id,at,source) VALUES(?,?,?,'mark')",
            params![reader, book, at],
        );
    }

    pub(in crate::api) fn rate(&self, reader: &str, book: &str, rating: &str) {
        self.run(
            "INSERT INTO reader_book_rating(principal_id,book_id,rating,at) VALUES(?,?,?,1)",
            [reader, book, rating],
        );
    }

    pub(in crate::api) fn shelve(&self, id: &str, sort: &str, books: &[&str]) {
        self.run(
            "INSERT INTO reader_shelf(id,principal_id,kind,name,sort,position,created_at,updated_at)
             VALUES(?1,?2,'collection',?1,?3,1,1,1)",
            [id, &self.ada, sort],
        );
        for (position, book) in (0_i64..).zip(books) {
            self.run(
                "INSERT INTO reader_shelf_book(principal_id,shelf_id,book_id,position,added_at) VALUES(?,?,?,?,1)",
                params![self.ada, id, book, position],
            );
        }
    }

    pub(in crate::api) fn pair_a_tv(&self) {
        self.run(
            "INSERT INTO display_device(id,principal_id,name,verifier,expires_at,last_active_at)
             VALUES('6f1c0000-0000-4000-8000-000000000001',?,'Den',?,9999999999,5)",
            rusqlite::params![self.ada, wordperch_crypto::tokens::verifier(TV).as_slice()],
        );
    }

    pub(in crate::api) async fn get(&self, path: &str) -> Value {
        let reply = self
            .linked
            .house
            .call("GET", path, &self.linked.cookie, Value::Null)
            .await;
        assert_eq!(reply.status, 200, "{path}: {}", reply.body);
        reply.body
    }

    pub(in crate::api) async fn refused(&self, path: &str) -> (u16, Value) {
        let reply = self
            .linked
            .house
            .call("GET", path, &self.linked.cookie, Value::Null)
            .await;
        (reply.status, reply.body["code"].clone())
    }
}

pub(in crate::api) fn one<'a>(list: &'a Value, id: &str) -> &'a Value {
    let mut entries = list.as_array().unwrap().iter();
    entries
        .find(|entry| entry["id"] == id)
        .unwrap_or_else(|| panic!("{id} is not in {list}"))
}
