#![expect(
    clippy::unwrap_used,
    reason = "the shared helpers fail the test the way a test would"
)]

use rusqlite::{Connection, params};
use serde_json::json;
use wordperch_core::language::Language;
use wordperch_core::zip;
use wordperch_reading::archive::{self, note_tags, pretty};
use wordperch_reading::export::{self, Options, file_name, tags};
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

fn entries(bytes: &[u8]) -> Vec<(String, String)> {
    zip::read(bytes)
        .unwrap()
        .into_iter()
        .map(|(name, data)| (name, String::from_utf8(data).unwrap()))
        .collect()
}

fn options(value: serde_json::Value) -> Options {
    serde_json::from_value(value).unwrap()
}

#[test]
fn choices_are_checked_and_the_folder_cleaned() {
    assert_eq!(
        export::options_checked(&Options::default()).unwrap().folder,
        "WordPerch"
    );
    let cleaned = export::options_checked(&options(json!({"folder": "  My/Notes:\t*here*\\ ..."}))).unwrap();
    assert_eq!(cleaned.folder, "My Notes here \\ ");
    assert_eq!(
        export::options_checked(&options(json!({"folder": "..."})))
            .unwrap()
            .folder,
        "WordPerch"
    );
    assert_eq!(
        export::options_checked(&options(json!({"folder": "a".repeat(70)})))
            .unwrap()
            .folder,
        "a".repeat(60)
    );
    for bad in [
        json!({"format": "pdf"}),
        json!({"book": ""}),
        json!({"book": "b".repeat(65)}),
    ] {
        assert!(matches!(
            export::options_checked(&options(bad)),
            Err(Error::Failure("invalid_export"))
        ));
    }
    assert!(serde_json::from_value::<Options>(json!({"extra": 1})).is_err());
}

#[test]
fn file_names_and_tags_are_cleaned() {
    assert_eq!(file_name("A #Tale: of [Two] Cities?"), "A Tale of Two Cities");
    assert_eq!(file_name("..."), "Untitled");
    assert_eq!(file_name(&"x".repeat(90)).len(), 80);
    assert_eq!(
        tags("#Idea and #idea, a#b, &#x, #2024, #to-do-- #caf\u{e9}"),
        ["idea", "to-do", "caf\u{e9}"]
    );
    assert_eq!(note_tags("#One #one x#two #3d #_no"), ["one", "3d"]);
    assert_eq!(note_tags(&format!("#{}", "a".repeat(45))), ["a".repeat(40)]);
}

#[test]
fn pretty_prints_with_four_spaces() {
    let value = json!({"a": [], "b": {}, "c": null, "d": [1, {"e": "f\u{1}"}]});
    assert_eq!(
        pretty(&value).unwrap(),
        "{\n    \"a\": [],\n    \"b\": {},\n    \"c\": null,\n    \"d\": [\n        1,\n        {\n            \"e\": \"f\\u0001\"\n        }\n    ]\n}"
    );
}

#[test]
fn a_zip_reads_back_in_order() {
    let files = vec![
        ("README.txt".to_owned(), b"hello".to_vec()),
        ("caf\u{e9}/n.md".to_owned(), vec![b'x'; 5000]),
    ];
    let bytes = zip::write(&files, NOW).unwrap();
    assert_eq!(&bytes[..4], b"PK\x03\x04");
    assert_eq!(zip::read(&bytes).unwrap(), files);
}

#[test]
fn an_empty_account_exports_every_file() {
    let (_dir, store) = store();
    let file = store
        .read(|db| {
            export::export::<wordperch_library::Library>(
                db,
                "ann",
                "Ann",
                NOW,
                &Options::default(),
                export::Others::default(),
            )
        })
        .unwrap();
    assert_eq!((file.name.as_str(), file.zip), ("wordperch-data.zip", true));
    let unzipped = entries(&file.bytes);
    let names: Vec<&str> = unzipped.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(
        names,
        [
            "README.txt",
            "notes.md",
            "reading.csv",
            "chapters.csv",
            "goodreads.csv",
            "ask.json",
            "wordperch.json"
        ]
    );
    assert!(
        unzipped[0]
            .1
            .starts_with("Your WordPerch data, exported 2026-03-04T12:00:00Z.\n\nnotes.md       Your highlights")
    );
    assert!(
        unzipped[0].1.ends_with(
            " Your data.\n\nEverything comes from your own server. WordPerch keeps no copy anywhere else.\n"
        )
    );
    assert_eq!(
        unzipped[1].1,
        "# Notes and highlights\n\nExported for Ann from your WordPerch server.\n"
    );
    assert_eq!(unzipped[5].1, "[]");
    assert!(
        unzipped[6]
            .1
            .starts_with("{\n    \"format\": \"wordperch-reader-archive\",\n    \"version\": 1,")
    );
    assert!(
        unzipped[6]
            .1
            .ends_with("    \"goals\": null,\n    \"shelves\": [],\n    \"music\": []\n}")
    );
}

fn print_two_chapters_in_one_file(db: &Connection) -> rusqlite::Result<()> {
    db.execute_batch(
        "INSERT INTO library_series(id) VALUES('tide');
         INSERT INTO reading_edition(id, series_id, source_sha256, text_version) VALUES('e1', 'tide', 'x', 'v1');
         INSERT INTO reading_resource(edition_id, href, text, sha256) VALUES('e1', 'c1.xhtml', 'One Two', 'h');
         INSERT INTO reading_chapter(edition_id, href, utf16_offset, ends, number, title, starts, listed, words)
         VALUES('e1', 'c1.xhtml', 0, 8, 5, 'Chapter 5: The Oiled Gate', 1, 1, 0), ('e1', 'c1.xhtml', 8, 99, 6, 'VI.', 1, 1, 0);
         INSERT INTO reader_chapter_completion(principal_id, edition_id, href, completed_at, mode)
         VALUES('ann', 'e1', 'c1.xhtml', 1772625600, 'listen');",
    )
}

fn two_notes(db: &Connection) -> rusqlite::Result<()> {
    for (id, start, body) in [("n1", 5, "Lovely #Quote"), ("n2", 9, " ")] {
        db.execute(
            "INSERT INTO reader_note(id, principal_id, book_id, edition_id, href, start_offset, end_offset, quote, body,
               chapter, created_at, updated_at, author)
             VALUES(?, 'ann', 'b1', 'e1', 'c1.xhtml', ?, ?, 'One\nTwo', ?, 2, ?, ?, ?)",
            params![id, start, start + 3, body, NOW, NOW + 86_400, (id == "n1").then_some("Desk helper")],
        )?;
    }
    Ok(())
}

#[test]
fn notes_export_as_markdown_and_json() {
    let (_dir, store) = store();
    store
        .write(|db| {
            two_notes(db)?;
            print_two_chapters_in_one_file(db)?;
            db.execute(
                "INSERT INTO ask_history(id, principal_id, book_id, question, up_to, created_at) VALUES('q', 'ann', 'b1', 'Who?', NULL, ?)",
                [NOW],
            )?;
            Ok::<_, Error>(())
        })
        .unwrap();
    let file = store
        .read(|db| {
            export::export::<wordperch_library::Library>(
                db,
                "ann",
                "Ann",
                NOW,
                &Options::default(),
                export::Others::default(),
            )
        })
        .unwrap();
    let unzipped = entries(&file.bytes);
    assert_eq!(
        unzipped[1].1,
        "# Notes and highlights\n\nExported for Ann from your WordPerch server.\n\n## A book no longer on the server\n\
         \n> One\n> Two\n<!-- wordperch note n1 c1.xhtml 5-8 -->\n\nChapter 5: The Oiled Gate. 2026-03-04. Added by Desk helper\n\nLovely #Quote\n\
         \n> One\n> Two\n<!-- wordperch note n2 c1.xhtml 9-12 -->\n\nChapter 6. 2026-03-04\n"
    );
    let completed = &unzipped.iter().find(|(n, _)| n == "chapters.csv").unwrap().1;
    assert!(completed.starts_with("book,chapter_file,completed,how,chapter\n"));
    assert!(
        completed.ends_with(",Listen,\"Chapter 5: The Oiled Gate; Chapter 6\"\n"),
        "{completed}"
    );
    assert_eq!(
        unzipped.iter().find(|(n, _)| n == "ask.json").unwrap().1,
        "[\n    {\n        \"book\": \"A book no longer on the server\",\n        \"question\": \"Who?\",\n        \"askedAt\": \"2026-03-04T12:00:00Z\"\n    }\n]"
    );
    let archive = store
        .read(|db| Ok::<_, Error>(archive::archive::<wordperch_library::Library>(db, "ann", NOW)?))
        .unwrap();
    assert_eq!(archive.notes[0].tags, ["quote"]);
    let authors = archive.notes.iter().map(|note| note.author.as_deref());
    assert!(authors.eq([Some("Desk helper"), None]));
    let chapters: Vec<_> = archive.notes.iter().map(|note| note.chapter).collect();
    assert_eq!(chapters, [Some(5), Some(6)], "by place, not the number that was stored");
    let markdown = options(json!({"format": "markdown", "folder": "Vault"}));
    let file = store
        .read(|db| {
            export::export::<wordperch_library::Library>(db, "ann", "Ann", NOW, &markdown, export::Others::default())
        })
        .unwrap();
    assert_eq!(file.name, "wordperch-data-markdown.zip");
    let unzipped = entries(&file.bytes);
    let names: Vec<&str> = unzipped.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(
        names,
        [
            "Vault/A book no longer on the server/Chapter 5 - Lovely.md",
            "Vault/A book no longer on the server/Chapter 6 - One Two.md",
            "Vault/A book no longer on the server.md"
        ]
    );
    assert_eq!(
        unzipped[0].1,
        "---\nwordperch_id: n1\nwordperch_revision: 1\nbook: \"A book no longer on the server\"\nchapter: 5\nchapter_name: \"Chapter 5: The Oiled Gate\"\nauthor: \"Desk helper\"\ntags: [quote]\n\
         created: 2026-03-04\nupdated: 2026-03-05\n---\n\n> One\n> Two\n\nLovely #Quote\n"
    );

    let one = options(json!({"format": "json", "book": "b1"}));
    let file = store
        .read(|db| export::export::<wordperch_library::Library>(db, "ann", "Ann", NOW, &one, export::Others::default()))
        .unwrap();
    assert_eq!(
        (file.name.as_str(), file.zip),
        ("wordperch-a-book-no-longer-on-the-server.json", false)
    );
}

#[test]
fn markdown_without_notes_says_so() {
    let (_dir, store) = store();
    let markdown = options(json!({"format": "markdown"}));
    let file = store
        .read(|db| {
            export::export::<wordperch_library::Library>(db, "ann", "Ann", NOW, &markdown, export::Others::default())
        })
        .unwrap();
    assert_eq!(
        entries(&file.bytes),
        [("WordPerch/README.md".to_owned(), "No notes to export yet.\n".to_owned())]
    );
}

#[test]
fn an_export_is_written_in_the_readers_language() {
    let (_dir, store) = store();
    let said = |format: &str| {
        let chosen = Options {
            language: Language::Spanish,
            ..options(json!({"format": format}))
        };
        let file = store
            .read(|db| {
                export::export::<wordperch_library::Library>(db, "ann", "Ann", NOW, &chosen, export::Others::default())
            })
            .unwrap();
        entries(&file.bytes)
    };
    assert_eq!(said("markdown")[0].1, "Todavía no hay notas que exportar.\n");
    let zip = said("zip");
    assert!(
        zip[0]
            .1
            .starts_with("Tus datos de WordPerch, exportados 2026-03-04T12:00:00Z.\n\nnotes.md       Tus resaltados"),
        "{}",
        zip[0].1
    );
    assert_eq!(
        zip[1].1,
        "# Notas y resaltados\n\nExportadas para Ann desde tu servidor WordPerch.\n"
    );
    assert!(zip[6].1.starts_with("{\n    \"format\": \"wordperch-reader-archive\""));
}

#[test]
fn a_book_whose_contents_were_not_read_says_no_chapter() {
    let (_dir, store) = store();
    store
        .write(|db| {
            two_notes(db)?;
            db.execute_batch(
                "INSERT INTO library_series(id) VALUES('tide');
                 INSERT INTO reading_edition(id, series_id, source_sha256, text_version) VALUES('e1', 'tide', 'x', 'v1');",
            )?;
            for (href, length) in [("cover.xhtml", 20), ("c0.xhtml", 2000), ("c1.xhtml", 2000)] {
                db.execute(
                    "INSERT INTO reading_resource(edition_id, href, text, sha256) VALUES('e1', ?, ?, 'h')",
                    params![href, "x".repeat(length)],
                )?;
            }
            Ok::<_, Error>(())
        })
        .unwrap();
    let file = |options: Options| {
        store
            .read(|db| {
                export::export::<wordperch_library::Library>(db, "ann", "Ann", NOW, &options, export::Others::default())
            })
            .unwrap()
    };
    let notes = &entries(&file(Options::default()).bytes)[1].1;
    assert_eq!(notes.matches("\n2026-03-04").count(), 2, "{notes}");
    assert!(!notes.contains("Chapter"), "{notes}");
    let vault = entries(&file(options(json!({"format": "markdown"}))).bytes);
    assert_eq!(
        vault[0].0, "WordPerch/A book no longer on the server/Lovely.md",
        "the file keeps the name it had, so exporting again adds no copy"
    );
    assert!(!vault[0].1.contains("chapter"), "{}", vault[0].1);
}
