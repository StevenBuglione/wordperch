use rusqlite::params;
use serde_json::{Value, json};
use wordperch_store::now;

use super::stocked::{PLAIN, Stocked, Volume};

const DAY: i64 = 86_400;
const SERIES: (i64, &str) = (10, "Harbour");

struct Desk {
    stocked: Stocked,
}

impl Desk {
    async fn new() -> Self {
        let volume = |id, number| Volume {
            id,
            series: SERIES,
            number: Some(number),
            ..PLAIN
        };
        let stocked = Stocked::with(&[
            volume("one", 1.0),
            volume("two", 2.0),
            volume("three", 3.0),
            Volume {
                id: "elsewhere",
                series: (30, "elsewhere"),
                section: 1,
                ..PLAIN
            },
        ])
        .await;
        for book in ["one", "two", "three", "elsewhere"] {
            stocked.run("INSERT INTO reading_edition VALUES(?1,?1,'sha','wp-text-1')", [book]);
            for section in ["a", "b"] {
                stocked.run(
                    "INSERT INTO reading_resource VALUES(?,?,?,'sha')",
                    [book, section, &"word ".repeat(400)],
                );
            }
            stocked.run(
                "INSERT INTO reading_chapter(edition_id, href, utf16_offset, ends, number, starts, listed, words)
                 VALUES(?,'a',0,2000,3,1,1,0)",
                [book],
            );
        }
        Self { stocked }
    }

    fn mark(&self, id: &str, book: &str, (section, start): (&str, i64), days: i64) {
        self.stocked.run(
            "INSERT INTO reader_note(id,principal_id,book_id,edition_id,href,start_offset,end_offset,quote,chapter,created_at,updated_at)
             VALUES(?1,?2,?3,?3,?4,?5,?5+9,'quote ' || ?1,2,?6,?6)",
            params![id, self.stocked.ada, book, section, start, now() - days * DAY],
        );
    }

    fn reach(&self, book: &str, section: &str, offset: i64) {
        self.stocked.run(
            "INSERT OR REPLACE INTO reading_checkpoint(principal_id,edition_id,href,utf16_offset,revision,saved_at) VALUES(?,?,?,?,1,1)",
            params![self.stocked.ada, book, section, offset],
        );
    }

    fn finish(&self, book: &str) {
        self.stocked.finish(&self.stocked.ada, book, 5);
    }

    async fn shown(&self) -> Value {
        self.stocked.get("home?utcOffset=0").await["highlight"].clone()
    }

    async fn afresh(&self) -> Value {
        self.stocked.run("DELETE FROM highlight_day", []);
        self.shown().await["id"].clone()
    }
}

#[tokio::test]
async fn home_brings_back_one_older_highlight_and_keeps_it_all_day() {
    let desk = Desk::new().await;
    desk.finish("one");
    desk.mark("fresh", "one", ("a", 5), 59);
    assert_eq!(desk.shown().await, Value::Null);
    desk.mark("old", "one", ("a", 5), 61);
    let shown = desk.shown().await;
    let created = shown["createdAt"].clone();
    assert_eq!(
        shown,
        json!({
            "id": "old", "quote": "quote old", "bookId": "one", "bookTitle": "one", "author": "Mae Linden",
            "chapter": 3, "href": "a#5", "createdAt": created
        })
    );
    for id in ["older", "oldest"] {
        desk.mark(id, "one", ("a", 5), 300);
    }
    assert_eq!(desk.shown().await["id"], "old");
    assert!(desk.stocked.get("home?query=one").await.get("highlight").is_none());
    let run = |sql: &str| desk.stocked.run(sql, []);
    for shown in ["older", "oldest"] {
        run("UPDATE highlight_day SET day=day-1");
        assert_ne!(desk.shown().await["id"], "old", "after {shown}");
    }
    run("UPDATE highlight_day SET day=day-1");
    assert_eq!(desk.shown().await, Value::Null, "all three were shown within 60 days");
    run("UPDATE highlight_day SET day=day-60");
    assert_ne!(desk.shown().await, Value::Null);
}

#[tokio::test]
async fn a_highlight_that_gives_something_away_stays_put() {
    let desk = Desk::new().await;
    desk.mark("later", "two", ("b", 100), 90);
    assert_eq!(desk.afresh().await, Value::Null, "not started");
    desk.reach("two", "b", 99);
    assert_eq!(desk.afresh().await, Value::Null, "after the place");
    desk.reach("two", "b", 100);
    assert_eq!(desk.afresh().await, "later");
    desk.finish("two");
    assert_eq!(desk.afresh().await, "later");
    desk.reach("one", "a", 9);
    assert_eq!(desk.afresh().await, Value::Null, "the series is being read again");
    desk.finish("one");
    desk.reach("three", "a", 9);
    assert_eq!(desk.afresh().await, "later");
}

#[tokio::test]
async fn hidden_closed_and_foreign_highlights_never_come_back() {
    let desk = Desk::new().await;
    desk.finish("one");
    desk.finish("elsewhere");
    desk.mark("closed", "elsewhere", ("a", 5), 90);
    assert_eq!(desk.shown().await["id"], "closed");
    desk.stocked.linked.allow_only("@north/1");
    assert_eq!(desk.shown().await, Value::Null, "closed during the day");
    assert_eq!(desk.afresh().await, Value::Null);
    desk.mark("mine", "one", ("a", 5), 90);
    assert_eq!(desk.afresh().await, "mine");
    desk.stocked.run(
        "INSERT OR REPLACE INTO reader_book_mark(principal_id,book_id,mark,at) VALUES(?,'one','hidden',1)",
        [&desk.stocked.ada],
    );
    assert_eq!(desk.shown().await, Value::Null, "hidden during the day");
    assert_eq!(desk.afresh().await, Value::Null);
    desk.stocked.run("DELETE FROM reader_book_mark WHERE mark='hidden'", []);
    desk.finish("one");
    desk.stocked
        .run("UPDATE reader_note SET author='An agent' WHERE id='mine'", []);
    assert_eq!(desk.afresh().await, Value::Null, "an agent's note");
    desk.stocked
        .run("UPDATE reader_note SET author=NULL,principal_id='someone-else'", []);
    assert_eq!(desk.afresh().await, Value::Null, "another reader's");
}
