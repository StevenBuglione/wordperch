#![expect(
    clippy::unwrap_used,
    reason = "the shared helpers fail the test the way a test would"
)]

use std::collections::HashSet;

use rusqlite::{Connection, params};
use wordperch_core::language::Language;
use wordperch_reading::inbox::{self, Inbox};
use wordperch_store::Error;
use wordperch_store::{DATABASE_FILE, Store, migrations};

const NOW: i64 = 1_772_625_600;
const DAY: i64 = 86_400;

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

fn iso(at: i64) -> String {
    let days = at.div_euclid(DAY);
    let seconds = at.rem_euclid(DAY);
    let (month, day) = if days >= 20_513 {
        (3, days - 20_513 + 1)
    } else {
        (2, days - 20_485 + 1)
    };
    format!(
        "2026-{month:02}-{day:02}T{:02}:{:02}:00",
        seconds / 3600,
        seconds % 3600 / 60
    )
}

fn book(db: &Connection, id: &str, title: &str, at: i64, readable: bool) {
    db.execute("INSERT INTO library_series(id) VALUES(?)", [id]).unwrap();
    db.execute(
        "INSERT INTO library_copy(id, work_id, connection_id, upstream_series, link, linked_at) VALUES(?, ?, 'c1', ?, 'origin', 0)",
        [id, id, id],
    )
    .unwrap();
    db.execute(
        "INSERT INTO catalog_series(connection_id, upstream_id, library_id, name, sort_name, added_at, changed_at, seen)
         VALUES('c1', ?, '1', ?, ?, '', '', 1)",
        [id, title, title],
    )
    .unwrap();
    db.execute(
        "INSERT INTO catalog_book(connection_id, upstream_series, upstream_chapter, copy_id, book_id, position, title, sort_title, added_at, readable)
         VALUES('c1', ?, ?, ?, ?, 1, ?, ?, ?, ?)",
        params![id, id, id, id, title, title, iso(at), readable],
    )
    .unwrap();
}

fn edition(db: &Connection, id: &str, book: &str, sections: &[i64]) {
    db.execute("INSERT OR IGNORE INTO library_series(id) VALUES(?)", [book])
        .unwrap();
    db.execute(
        "INSERT INTO reading_edition(id, series_id, source_sha256, text_version) VALUES(?, ?, 'h', 'text-v1')",
        [id, book],
    )
    .unwrap();
    for (n, length) in sections.iter().enumerate() {
        let href = format!("s{n}.xhtml");
        db.execute(
            "INSERT INTO reading_resource(edition_id, href, text, sha256) VALUES(?, ?, ?, 'h')",
            params![id, href, "w ".repeat(usize::try_from(length / 2).unwrap())],
        )
        .unwrap();
        db.execute(
            "INSERT INTO reading_block(edition_id, id, href, spine_index, start_utf16, end_utf16, sha256) VALUES(?, ?, ?, ?, 0, ?, 'h')",
            params![id, format!("b{n}"), href, i64::try_from(n).unwrap(), length],
        )
        .unwrap();
    }
}

fn kept(db: &Connection, id: &str, kind: &str, book: Option<&str>, chapter: Option<i32>, at: i64) {
    db.execute(
        "INSERT INTO reader_inbox_item(id, principal_id, kind, title, body, source, book_id, spoiler_chapter, created_at)
         VALUES(?, 'ann', ?, ?, 'The words', ?, ?, ?, ?)",
        params![id, kind, format!("Kept {id}"), format!("source:{id}"), book, chapter, at],
    )
    .unwrap();
}

fn read(db: &Connection, hidden: &[&str]) -> Inbox {
    let mut visible = |ids: &[String]| -> wordperch_store::Result<HashSet<String>> {
        Ok(ids
            .iter()
            .filter(|id| !hidden.contains(&id.as_str()))
            .cloned()
            .collect())
    };
    inbox::inbox::<wordperch_library::Library>(db, "ann", None, Language::English, NOW, &mut visible).unwrap()
}

fn seed(db: &Connection) {
    for (n, hour) in [9, 10, 12, 11].into_iter().enumerate() {
        book(
            db,
            &format!("day-{n}"),
            &format!("Day {n}"),
            NOW - 2 * DAY - 12 * 3600 + hour * 3600,
            true,
        );
    }
    book(db, "lone", "Lone", NOW - 5 * DAY, true);
    book(db, "old", "Old", NOW - 31 * DAY, true);
    book(db, "hidden", "Hidden", NOW - DAY, true);
    book(db, "unreadable", "Unreadable", NOW - DAY, false);
    book(db, "wide", "Wide", NOW - 20 * DAY, true);
    book(db, "near", "Near", NOW - 20 * DAY, true);
    edition(db, "e-wide", "wide", &[40, 1200, 1200]);
    edition(db, "e-near", "near", &[1200]);
    db.execute_batch(
        "INSERT INTO reading_chapter(edition_id, href, utf16_offset, ends, number, title, starts, listed, words)
         VALUES('e-wide', 's1.xhtml', 0, 1200, 1, 'Chapter 1', 1, 1, 0),
               ('e-wide', 's2.xhtml', 0, 1200, 2, 'Chapter 2: The Far Quay', 1, 1, 0);
         INSERT INTO confirmed_reading_range VALUES('ann', 'e-wide', 's1.xhtml', 0, 1200);
         INSERT INTO reading_checkpoint(principal_id, edition_id, href, utf16_offset, revision, saved_at) VALUES('ann', 'e-wide', 's2.xhtml', 10, 1, 1);
         INSERT INTO reading_checkpoint(principal_id, edition_id, href, utf16_offset, revision, saved_at) VALUES('ann', 'e-near', 's0.xhtml', 600, 1, 1);",
    )
    .unwrap();
    edition(db, "e-lone", "lone", &[10]);
    for (id, edition, audience, owner, at) in [
        ("x1", "e-wide", "shared", "", NOW - 3 * DAY),
        ("x2", "e-wide", "shared", "", NOW - 4 * DAY),
        ("x3", "e-near", "private", "bob", NOW - 3 * DAY),
        ("x4", "e-lone", "shared", "", NOW - 3 * DAY),
    ] {
        db.execute(
            "INSERT INTO enrichment_field_revision(id, edition_id, audience, owner_principal_id, field_key, revision, origin, value_text, review_state, created_at)
             VALUES(?, ?, ?, ?, ?, 1, 'generated', 'v', 'published', ?)",
            params![id, edition, audience, owner, format!("k{id}"), at],
        )
        .unwrap();
    }
    let long = format!("{}\u{1F600} and more", "x".repeat(119));
    for (id, kind, body, state, at, reply) in [
        ("f-read", "idea", "Night mode", "read", NOW - 6 * DAY, None),
        ("f-done", "problem", long.as_str(), "done", NOW - 7 * DAY, None),
        ("f-new", "book", "Typo", "new", NOW - 7 * DAY, None),
        ("f-replied", "idea", "Fonts", "read", NOW - 7 * DAY, Some("Soon")),
    ] {
        db.execute(
            "INSERT INTO reader_feedback(id, principal_id, reader_name, kind, body, state, created_at, updated_at, reply)
             VALUES(?, 'ann', 'Ann', ?, ?, ?, ?, ?, ?)",
            params![id, kind, body, state, at - 60, at, reply],
        )
        .unwrap();
    }
    kept(db, "opened", "reply", Some("wide"), Some(1), NOW - 8 * DAY);
    kept(db, "waits", "reply", Some("wide"), Some(3), NOW - 9 * DAY);
    kept(db, "past", "reply", Some("near"), Some(1), NOW - 10 * DAY);
    kept(db, "unseen-book", "reply", Some("hidden"), None, NOW - 11 * DAY);
    kept(db, "loan-gone", "loan", Some("hidden"), None, NOW - 12 * DAY);
    kept(db, "loan", "loan", Some("wide"), None, NOW - 13 * DAY);
    let note = "Jory's promise ".repeat(12);
    for (id, book, chapter, body, device, at) in [
        ("d-blank", "wide", Some(2), "  ", Some("Den TV"), NOW - 14 * DAY),
        ("d-long", "near", None, note.as_str(), None, NOW - 15 * DAY),
        ("d-hidden", "hidden", None, "x", None, NOW - 16 * DAY),
    ] {
        db.execute(
            "INSERT INTO note_draft(id, principal_id, book_id, edition_id, href, start_offset, end_offset, quote, body, chapter, from_device, created_at)
             VALUES(?, 'ann', ?, 'e-'||?2, iif(?2='wide', 's2.xhtml', 's0.xhtml'), 0, 4, 'w w', ?, ?, ?, ?)",
            params![id, book, body, chapter, device, at],
        )
        .unwrap();
    }
    db.execute(
        "INSERT INTO reader_preference(principal_id, name, value, updated_at) VALUES('ann', 'inbox.seenAt', ?, 0)",
        [(NOW - 6 * DAY).to_string()],
    )
    .unwrap();
}

fn the_news_reads_as_sent(news: &inbox::Item, xray: &inbox::Item, idea: &inbox::Item, report: &inbox::Item) {
    assert_eq!(news.title, "4 new books on your server");
    assert_eq!(news.body, "Including Day 2. Added by your server's admin.");
    assert_eq!(news.book_id.as_deref(), Some("day-2"));
    assert_eq!(xray.title, "Wide's X-Ray is ready");
    assert_eq!(xray.at, NOW - 4 * DAY);
    assert_eq!(idea.title, "Your admin read your idea");
    assert_eq!(report.title, "Your admin dealt with your problem report");
    assert_eq!(report.body, format!("\u{201c}{}?\u{201d}", "x".repeat(119)));
}

fn kept_replies_wait_for_their_chapter(opened: &inbox::Item, waits: &inbox::Item, past: &inbox::Item) {
    assert_eq!((opened.title.as_str(), opened.waits_for), ("Kept opened", None));
    assert_eq!(waits.title, "A reply waits for Chapter 3");
    assert_eq!(waits.waits_for, Some(3));
    assert_eq!(
        waits.body,
        "It talks about Wide up to Chapter 3, so it opens when you get there."
    );
    assert!(past.body.starts_with("Your place is past Chapter 1, but WordPerch"));
}

fn drafts_name_their_device(den: &inbox::Item, other: &inbox::Item) {
    assert_eq!(den.title, "Finish your note from Den TV");
    assert_eq!(den.body, "A note at Chapter 2: The Far Quay in Wide, still to write.");
    assert_eq!(other.title, "Finish your note from another device");
    let promise: String = "Jory's promise ".repeat(12).chars().take(160).collect();
    assert_eq!(other.body, format!("\u{201c}{promise}\u{201d}, at Near."));
}

#[test]
fn every_kind_in_order() {
    let (_dir, store) = store();
    store
        .write(|db| {
            seed(db);
            let inbox = read(db, &["hidden"]);
            let ids: Vec<&str> = inbox.items.iter().map(|i| i.id.as_str()).collect();
            let day = (NOW - 2 * DAY) / DAY;
            assert_eq!(
                ids,
                [
                    format!("books-{day}").as_str(),
                    "xray-wide",
                    "book-lone",
                    "admin-f-read",
                    "admin-f-done",
                    "kept-opened",
                    "kept-waits",
                    "kept-past",
                    "kept-loan-gone",
                    "kept-loan",
                    "draft-d-blank",
                    "draft-d-long",
                    "book-wide",
                    "book-near",
                ]
            );
            let [
                news,
                xray,
                lone,
                idea,
                report,
                opened,
                waits,
                past,
                gone,
                loan,
                den,
                other,
                ..,
            ] = &inbox.items[..]
            else {
                panic!("{} items", inbox.items.len());
            };
            the_news_reads_as_sent(news, xray, idea, report);
            kept_replies_wait_for_their_chapter(opened, waits, past);
            assert_eq!(gone.book_id, None);
            assert_eq!(loan.book_id.as_deref(), Some("wide"));
            drafts_name_their_device(den, other);
            assert_eq!(inbox.unread, 3);
            assert!(news.unread && xray.unread && lone.unread && !idea.unread);
            Ok::<_, Error>(())
        })
        .unwrap();
}

#[test]
fn notifications_turn_kinds_off() {
    let (_dir, store) = store();
    store
        .write(|db| {
            seed(db);
            db.execute_batch(
                "INSERT INTO reader_preference(principal_id, name, value, updated_at) VALUES
                   ('ann', 'notify.newBooks', 'off', 0), ('ann', 'notify.xray', 'off', 0), ('ann', 'notify.admin', 'off', 0);",
            )?;
            let ids: Vec<String> = read(db, &["hidden"]).items.into_iter().map(|i| i.id).collect();
            assert_eq!(ids, ["kept-loan-gone", "kept-loan", "draft-d-blank", "draft-d-long"]);
            db.execute(
                "UPDATE reader_preference SET value='maybe' WHERE name='notify.admin' OR name='notify.xray'",
                [],
            )?;
            let inbox = read(db, &["hidden"]);
            assert_eq!(inbox.items.len(), 10);
            db.execute(
                "INSERT INTO confirmed_reading_range VALUES('ann', 'e-near', 's0.xhtml', 0, 1200)",
                [],
            )?;
            let inbox = read(db, &["hidden"]);
            let past = inbox.items.iter().find(|i| i.id == "kept-past").unwrap();
            assert_eq!((past.title.as_str(), past.waits_for), ("Kept past", None));
            Ok::<_, Error>(())
        })
        .unwrap();
}

#[test]
fn at_most_sixty() {
    let (_dir, store) = store();
    store
        .write(|db| {
            for n in 0..70 {
                kept(db, &format!("k{n:02}"), "loan", None, None, NOW - i64::from(n));
            }
            let inbox = read(db, &[]);
            assert_eq!(inbox.items.len(), 60);
            assert_eq!(inbox.items[0].id, "kept-k00");
            assert_eq!(inbox.unread, 60);
            Ok::<_, Error>(())
        })
        .unwrap();
}

#[test]
fn what_came_in_the_same_second_reads_newest_first() {
    let (_dir, store) = store();
    store
        .write(|db| {
            kept(db, "lent", "loan", None, None, NOW);
            kept(db, "returned", "loan", None, None, NOW);
            kept(db, "earlier", "loan", None, None, NOW - 1);
            let inbox = read(db, &[]);
            let ids: Vec<&str> = inbox.items.iter().map(|item| item.id.as_str()).collect();
            assert_eq!(ids, ["kept-returned", "kept-lent", "kept-earlier"]);
            Ok::<_, Error>(())
        })
        .unwrap();
}

#[test]
fn a_reply_never_says_a_number_the_book_doesnt_print() {
    let (_dir, store) = store();
    store
        .write(|db| {
            seed(db);
            db.execute(
                "UPDATE reading_chapter SET number=NULL, title='The Far Quay' WHERE edition_id='e-wide'",
                [],
            )?;
            let inbox = read(db, &["hidden"]);
            let told = |id: &str| inbox.items.iter().find(|item| item.id == id).unwrap();
            let waits = told("kept-waits");
            assert_eq!(waits.title, "A reply waits for a later chapter");
            assert_eq!(waits.waits_for, Some(3));
            assert_eq!(
                waits.body,
                "It talks about Wide up to a later chapter, so it opens when you get there."
            );
            db.execute("DELETE FROM confirmed_reading_range WHERE edition_id='e-wide'", [])?;
            db.execute("UPDATE reader_inbox_item SET spoiler_chapter=2 WHERE id='waits'", [])?;
            let inbox = read(db, &["hidden"]);
            let past = inbox.items.iter().find(|item| item.id == "kept-waits").unwrap();
            assert_eq!(past.title, "A reply waits for a later chapter");
            assert!(
                past.body.starts_with("Your place is past that chapter, but WordPerch"),
                "{}",
                past.body
            );
            Ok::<_, Error>(())
        })
        .unwrap();
}

#[test]
fn a_reply_waits_for_the_printed_chapter() {
    let (_dir, store) = store();
    store
        .write(|db| {
            edition(db, "e-long", "long", &[1200, 1200]);
            let reached = |db: &Connection| inbox::chapters(db, "ann", "long").unwrap();
            db.execute(
                "INSERT INTO confirmed_reading_range VALUES('ann', 'e-long', 's0.xhtml', 0, 700)",
                [],
            )?;
            db.execute(
                "INSERT INTO reading_checkpoint(principal_id, edition_id, href, utf16_offset, revision, saved_at)
                 VALUES('ann', 'e-long', 's0.xhtml', 1100, 1, 1)",
                [],
            )?;
            assert_eq!(reached(db), Some((1, 1)), "files count until the contents were read");
            db.execute_batch(
                "INSERT INTO reading_chapter(edition_id, href, utf16_offset, ends, number, starts, listed, words)
                 VALUES('e-long', 's0.xhtml', 0, 100, NULL, 1, 1, 0), ('e-long', 's0.xhtml', 100, 600, 1, 1, 1, 0),
                       ('e-long', 's0.xhtml', 600, 1000, 2, 1, 1, 0), ('e-long', 's0.xhtml', 1000, 1200, 3, 1, 1, 0),
                       ('e-long', 's1.xhtml', 0, 50, 3, 0, 1, 0), ('e-long', 's1.xhtml', 50, 1200, NULL, 1, 1, 0);",
            )?;
            assert_eq!(reached(db), Some((2, 3)));
            for (place, chapter) in [(50, 2), (1000, 3)] {
                db.execute(
                    "UPDATE reading_checkpoint SET utf16_offset=? WHERE edition_id='e-long'",
                    [place],
                )?;
                assert_eq!(reached(db), Some((2, chapter)), "{place}");
            }
            db.execute("DELETE FROM confirmed_reading_range WHERE edition_id='e-long'", [])?;
            db.execute(
                "UPDATE reading_checkpoint SET utf16_offset=50 WHERE edition_id='e-long'",
                [],
            )?;
            assert_eq!(reached(db), Some((0, 0)), "nothing with a number has begun");
            Ok::<_, Error>(())
        })
        .unwrap();
}
