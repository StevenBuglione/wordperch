#![expect(
    clippy::unwrap_used,
    reason = "the shared helpers fail the test the way a test would"
)]

use std::path::Path;

use rusqlite::{Connection, params};
use wordperch_core::language::Language;
use wordperch_library::highlights::{file, page};
use wordperch_library_api::highlights::{ExportRequest, Filter};
use wordperch_store::migrations;

const NOW: i64 = 4_000_000;

fn kept() -> Connection {
    let db = Connection::open_in_memory().unwrap();
    for migration in migrations() {
        db.execute_batch(migration.sql).unwrap();
    }
    db.execute_batch(
        "PRAGMA foreign_keys=OFF;
         INSERT INTO library_reader(id, connection_id, upstream_id, name, key_ciphertext, active) VALUES('ann','c1',1,'Ann',x'01',1);
         INSERT INTO library_reader(id, connection_id, upstream_id, name, key_ciphertext, active) VALUES('bob','c1',2,'Bob',x'01',1);",
    )
    .unwrap();
    for (id, reader, book, quote, body, at) in [
        ("n1", "ann", "b1", "The lantern burned", "Why? #promise", 1_000_000),
        ("n2", "ann", "b1", "Jory kept the key", "", 2_000_000),
        (
            "n3",
            "ann",
            "b2",
            "Another river",
            "=SUM(1), said Jory #promise",
            3_000_000,
        ),
        ("n4", "bob", "b1", "Jory rowed for Bob", "#promise", 2_500_000),
    ] {
        db.execute(
            "INSERT INTO reader_note(id,principal_id,book_id,edition_id,href,start_offset,end_offset,quote,body,created_at,updated_at)
             VALUES(?1,?2,?3,'e','c.xhtml',0,9,?4,?5,?6,?6)",
            params![id, reader, book, quote, body, at],
        )
        .unwrap();
    }
    db
}

fn shown(filter: &Filter) -> Vec<String> {
    let page = page(&kept(), "ann", filter, None, None).unwrap();
    page.highlights.into_iter().map(|one| one.id).collect()
}

fn saved(format: &str, filter: Filter) -> (String, String) {
    saved_in(Language::English, format, filter)
}

fn saved_in(language: Language, format: &str, filter: Filter) -> (String, String) {
    let request = ExportRequest {
        language,
        format: format.into(),
        filter,
    };
    let (bytes, name) = file(&kept(), "ann", &request, NOW, None).unwrap();
    (String::from_utf8(bytes).unwrap(), name)
}

fn in_book(book: &str) -> Filter {
    Filter {
        book: Some(book.into()),
        ..Filter::default()
    }
}

#[test]
fn one_list_holds_every_book_and_each_filter_narrows_it() {
    assert_eq!(shown(&Filter::default()), ["n3", "n2", "n1"]);
    let search = Filter {
        q: "jory".into(),
        ..Filter::default()
    };
    assert_eq!(shown(&search), ["n3", "n2"]);
    assert_eq!(shown(&in_book("b1")), ["n2", "n1"]);
    let tag = Filter {
        tag: Some("promise".into()),
        ..Filter::default()
    };
    assert_eq!(shown(&tag), ["n3", "n1"]);
    let dates = Filter {
        from: Some(1_500_000),
        to: Some(2_600_000),
        ..Filter::default()
    };
    assert_eq!(shown(&dates), ["n2"]);
}

#[test]
fn a_saved_file_is_written_in_the_readers_language() {
    let filter = || Filter {
        tag: Some("promise".into()),
        ..Filter::default()
    };
    let (markdown, name) = saved_in(Language::Spanish, "markdown", filter());
    assert!(name.starts_with("Resaltados de WordPerch "), "{name}");
    assert!(
        markdown.starts_with("# Resaltados\n\n2 resaltados, con la etiqueta #promise. Exportado desde WordPerch el "),
        "{markdown}"
    );
    let (csv, _) = saved_in(Language::Spanish, "csv", filter());
    assert!(
        csv.starts_with("Libro,Capítulo,Resaltado,Nota,Etiquetas,Creado,Actualizado\r\n"),
        "{csv}"
    );
}

#[test]
fn markdown_holds_the_whole_library_or_one_book() {
    let (whole, name) = saved("markdown", Filter::default());
    assert_eq!(Path::new(&name).extension(), Some("md".as_ref()), "{name}");
    for quote in ["> The lantern burned", "> Jory kept the key", "> Another river"] {
        assert!(whole.contains(quote), "{whole}");
    }
    assert!(!whole.contains("Bob"), "{whole}");
    let (one, _) = saved("markdown", in_book("b1"));
    assert!(one.contains("> Jory kept the key"), "{one}");
    assert!(!one.contains("Another river"), "{one}");
}

#[test]
fn csv_holds_a_row_for_each_and_no_formula() {
    let (whole, name) = saved("csv", Filter::default());
    assert_eq!(Path::new(&name).extension(), Some("csv".as_ref()), "{name}");
    assert_eq!(whole.lines().count(), 4, "{whole}");
    assert!(whole.contains("\"'=SUM(1)"), "{whole}");
    let (one, _) = saved("csv", in_book("b2"));
    assert_eq!(one.lines().count(), 2, "{one}");
}
