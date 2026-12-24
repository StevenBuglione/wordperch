use std::collections::{HashMap, HashSet};
use std::fmt::Debug;

use wordperch_core::db::Db;

use super::{BOOK, DIGEST, EDITION, FIRST, NOW, OTHER, READER, SECOND, SECOND_BOOK, held, place, refused, some};
use crate::account::Account;
use crate::export::{Export, Options};
use crate::forget::Forget;
use crate::marks::{Change, MarksCalls};
use crate::position::Position;
use crate::restore::{Here, Restore, Unpacked};

fn options(format: &str) -> Options {
    Options {
        format: format.to_owned(),
        ..Options::default()
    }
}

fn queue() -> Change {
    Change {
        next: Some(true),
        ..Change::default()
    }
}

fn text(unpacked: Unpacked) -> Result<String, String> {
    let Unpacked::Text(text) = unpacked else {
        return Err(format!("the export holds no archive: {unpacked:?}"));
    };
    Ok(text)
}

pub fn an_export_restores_into_another_reader_once<D, R>(db: &D::Conn) -> Result<(), String>
where
    D: Db,
    D::Failure: Debug,
    D::Error: Debug,
    R: Export<D> + Restore<D> + Position<D> + MarksCalls<D>,
{
    refused("export as a pdf", R::options_checked(&options("pdf")), "invalid_export")?;
    let checked = held("check the options", R::options_checked(&Options::default()))?;
    assert_eq!((checked.format.as_str(), checked.folder.as_str()), ("zip", "WordPerch"));
    held(
        "save a place",
        R::save(db, READER, EDITION, "operation-0000001", 0, &place(SECOND, 4, None)),
    )?;
    held("queue the book", R::mark(db, READER, BOOK, &queue(), NOW))?;
    let file = held(
        "export",
        R::export(db, READER, "Ada", NOW, &checked, crate::export::Notebook::default()),
    )?;
    assert!(file.zip);
    assert_eq!(file.name, "wordperch-data.zip");
    assert!(file.bytes.starts_with(b"PK"));
    let json = held(
        "export as json",
        R::export(
            db,
            READER,
            "Ada",
            NOW,
            &options("json"),
            crate::export::Notebook::default(),
        ),
    )?;
    assert!(!json.zip);
    assert_eq!(json.name, "wordperch-data.json");
    let unpacked = text(R::unpack(&file.bytes))?;
    assert_eq!(unpacked.as_bytes(), json.bytes.as_slice());
    refused(
        "parse another format",
        R::parse(r#"{"format":"someone-elses-archive","version":1}"#),
        "invalid_archive",
    )?;
    refused("parse a later version", R::parse(r#"{"version":2}"#), "invalid_archive")?;
    refused("parse what is not json", R::parse("not json"), "invalid_archive")?;
    let archive = held("parse", R::parse(&unpacked))?;
    assert_eq!((archive.places.len(), archive.marks.len()), (1, 1));
    assert_eq!(archive.books(), [BOOK]);
    let visible: HashSet<String> = [BOOK.to_owned()].into();
    let editions: HashMap<String, (String, String)> =
        [(BOOK.to_owned(), (EDITION.to_owned(), DIGEST.to_owned()))].into();
    let here = Here {
        visible: &visible,
        editions: &editions,
    };
    let report = held("restore", R::restore(db, OTHER, &archive, &here, NOW + 1))?;
    assert_eq!((report.places, report.marks, report.already_here), (1, 1, 0));
    assert!(report.missing_books.is_empty() && report.unplaced.is_empty());
    let restored = some(
        "restored place",
        held("restored place", R::checkpoint(db, OTHER, EDITION))?,
    )?;
    assert_eq!((restored.href.as_str(), restored.offset), (SECOND, 4));
    assert_eq!(held("restored marks", R::marked(db, OTHER, "next"))?, [BOOK]);
    let again = held("restore again", R::restore(db, OTHER, &archive, &here, NOW + 2))?;
    assert_eq!((again.places, again.marks, again.already_here), (0, 0, 2));
    let nowhere = Here {
        visible: &HashSet::new(),
        editions: &HashMap::new(),
    };
    let missing = held(
        "restore where nothing is",
        R::restore(db, READER, &archive, &nowhere, NOW + 3),
    )?;
    assert_eq!((missing.places, missing.marks), (0, 0));
    assert_eq!(missing.missing_books.len(), 1);
    Ok(())
}

pub fn forgetting_a_book_keeps_the_rest_of_the_account<D, R>(db: &D::Conn) -> Result<(), String>
where
    D: Db,
    D::Failure: Debug,
    D::Error: Debug,
    R: Forget<D> + Position<D> + MarksCalls<D> + Account<D>,
{
    held(
        "save a place",
        R::save(db, READER, EDITION, "operation-0000001", 0, &place(FIRST, 4, None)),
    )?;
    held(
        "another reader's place",
        R::save(db, OTHER, EDITION, "operation-0000002", 0, &place(FIRST, 8, None)),
    )?;
    held("queue the book", R::mark(db, READER, BOOK, &queue(), NOW))?;
    held(
        "queue another book",
        R::mark(db, READER, SECOND_BOOK, &queue(), NOW + 1),
    )?;
    held("queue as another reader", R::mark(db, OTHER, BOOK, &queue(), NOW))?;
    assert_eq!(held("asks", R::data(db, READER))?.asks, 2);
    held("forget", R::forget_book(db, READER, BOOK))?;
    assert_eq!(held("forgotten place", R::checkpoint(db, READER, EDITION))?, None);
    assert_eq!(held("up next", R::marked(db, READER, "next"))?, [SECOND_BOOK]);
    assert_eq!(held("asks after forgetting", R::data(db, READER))?.asks, 1);
    let theirs = some(
        "another reader's place",
        held("theirs", R::checkpoint(db, OTHER, EDITION))?,
    )?;
    assert_eq!(theirs.offset, 8);
    assert_eq!(held("their up next", R::marked(db, OTHER, "next"))?, [BOOK]);
    held(
        "change a setting",
        R::change(db, READER, &[("notify.quiet".to_owned(), "23-8".to_owned())], NOW),
    )?;
    held("delete the profile", R::delete_profile(db, READER))?;
    assert_eq!(
        held("up next after deleting", R::marked(db, READER, "next"))?,
        Vec::<String>::new()
    );
    assert_eq!(held("asks after deleting", R::data(db, READER))?.asks, 0);
    assert_eq!(
        held("settings after deleting", R::preferences(db, READER))?.value("notify.quiet"),
        "22-7"
    );
    assert_eq!(
        held("their up next after deleting", R::marked(db, OTHER, "next"))?,
        [BOOK]
    );
    Ok(())
}
