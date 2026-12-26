use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use rusqlite::Connection;
use wordperch_reading::prepared::{self, Contents as Stored};

use super::{Contents, Place, files, kept_file, of_edition, titles};
use crate::Services;
use crate::api::Api;
use crate::api::prepare::format::{self, Made};
use crate::api::served::tests::{api, migrated};

type Outcome<T> = Result<T, Box<dyn std::error::Error>>;
type Server = Arc<Api<crate::Tested>>;

pub(in crate::api) struct Prepared {
    pub(in crate::api) server: Server,
    pub(in crate::api) db: Connection,
    pub(in crate::api) edition: String,
    pub(in crate::api) digest: String,
    state: tempfile::TempDir,
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/contents")
        .join(name)
}

pub(in crate::api) fn keep<S: Services>(api: &Api<S>, digest: &str, contents: &Contents) {
    let bytes = serde_json::to_vec(contents).unwrap();
    assert!(files::write_atomically(&kept_file(api, digest), &bytes).is_ok());
}

fn reader_with_a_place(db: &Connection, edition: &str, href: &str) -> Outcome<()> {
    db.execute(
        "INSERT INTO library_connection(id,generation,base_url) VALUES('c1',1,'https://fixture.example')",
        [],
    )?;
    db.execute(
        "INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES('ann','c1',5,'ann',x'00',1)",
        [],
    )?;
    db.execute(
        "INSERT INTO reading_checkpoint(principal_id,edition_id,href,utf16_offset,revision,saved_at) VALUES('ann',?,?,1,3,7)",
        [edition, href],
    )?;
    db.execute(
        "INSERT INTO confirmed_reading_range VALUES('ann',?,?,0,2)",
        [edition, href],
    )?;
    Ok(())
}

impl Prepared {
    pub(in crate::api) fn earlier(name: &str) -> Outcome<Self> {
        use sha2::Digest as _;
        let state = tempfile::tempdir()?;
        let db = migrated(state.path());
        let server = api(state.path(), true, None);
        let bytes = std::fs::read(fixture(name))?;
        let digest = wordperch_content::blocks::hex(&sha2::Sha256::digest(&bytes));
        let original = server.prepare.dirs.originals().join(format!("{digest}.epub"));
        std::fs::create_dir_all(server.prepare.dirs.originals())?;
        std::fs::write(&original, bytes)?;
        let (converted, extracted) = (state.path().join("made.epub"), state.path().join("made"));
        let made = Made {
            converted: &converted,
            extracted: &extracted,
        };
        let kind = format::detect(&original)?;
        let read = format::read(kind, &original, made, None).map_err(|e| format!("{e:?}"))?;
        db.execute("INSERT INTO library_series(id) VALUES('book')", [])?;
        let contents = Stored {
            sections: &read.sections,
            blocks: &read.blocks,
            metadata: &read.metadata,
        };
        let edition = prepared::store(&db, "edition", "book", &digest, kind.text_version(), &contents)?;
        if let Some(href) = read.sections.last().map(|section| section.href.clone()) {
            reader_with_a_place(&db, &edition, &href)?;
        }
        Ok(Self {
            server: Arc::new(server),
            db,
            edition,
            digest,
            state,
        })
    }

    pub(in crate::api) fn everything(&self) -> Outcome<Vec<String>> {
        let tables: Vec<String> = self
            .db
            .prepare("SELECT name FROM sqlite_master WHERE type='table' ORDER BY name")?
            .query_map([], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        let mut rows = Vec::new();
        for table in tables {
            let mut select = self.db.prepare(&format!("SELECT * FROM \"{table}\""))?;
            let columns = select.column_count();
            let mut found = select.query([])?;
            while let Some(row) = found.next()? {
                let values: Result<Vec<_>, _> = (0..columns).map(|c| row.get::<_, rusqlite::types::Value>(c)).collect();
                rows.push(format!("{table} {:?}", values?));
            }
        }
        Ok(rows)
    }

    fn place(&self, href: &str, offset: usize) -> Place {
        Place {
            edition: self.edition.clone(),
            href: href.to_owned(),
            offset,
        }
    }
}

#[tokio::test]
async fn a_book_prepared_earlier_gains_names_and_nothing_stored_changes() {
    let book = Prepared::earlier("harbour-nav.epub").unwrap();
    let before = book.everything().unwrap();
    for table in ["reading_resource ", "reading_checkpoint ", "confirmed_reading_range "] {
        assert!(before.iter().any(|row| row.starts_with(table)), "{table}");
    }
    let read = of_edition(&book.server, &book.edition).await.unwrap();
    assert_eq!(read.entries().len(), 9);
    let mut after = book.everything().unwrap();
    after.retain(|row| !row.starts_with("reading_chapter"));
    assert_eq!(after, before);

    let kept = kept_file(&book.server, &book.digest);
    assert!(kept.is_file());
    std::fs::remove_file(
        book.server
            .prepare
            .dirs
            .originals()
            .join(format!("{}.epub", book.digest)),
    )
    .unwrap();
    let restarted = Arc::new(api(book.state.path(), true, None));
    let again = of_edition(&restarted, &book.edition).await.unwrap();
    assert_eq!(again, read, "names outlive the original and a restart");
}

#[tokio::test]
async fn a_list_answers_at_once_and_has_names_the_next_time() {
    let book = Prepared::earlier("harbour-ncx.epub").unwrap();
    let ask = || {
        vec![
            Some(book.place("text/ch-4b.xhtml", 30)),
            None,
            Some(book.place("text/cover.xhtml", 0)),
        ]
    };
    assert_eq!(titles(&book.server, ask()).await, [None, None, None]);
    let mut found = Vec::new();
    for _ in 0..200 {
        tokio::time::sleep(Duration::from_millis(25)).await;
        found = titles(&book.server, ask()).await;
        if found.iter().any(Option::is_some) {
            break;
        }
    }
    assert_eq!(found, [Some("Night Watch".to_owned()), None, Some("Cover".to_owned())]);
}

#[tokio::test]
async fn a_damaged_kept_file_is_read_again_and_a_missing_book_has_no_names() {
    let book = Prepared::earlier("harbour-nav.epub").unwrap();
    let kept = kept_file(&book.server, &book.digest);
    std::fs::create_dir_all(kept.parent().unwrap()).unwrap();
    std::fs::write(&kept, b"{\"sections\":3}").unwrap();
    assert_eq!(
        of_edition(&book.server, &book.edition).await.unwrap().entries().len(),
        9
    );

    let gone = Prepared::earlier("harbour-nav.epub").unwrap();
    std::fs::remove_dir_all(gone.server.prepare.dirs.originals()).unwrap();
    assert!(of_edition(&gone.server, &gone.edition).await.is_none());
    assert!(!kept_file(&gone.server, &gone.digest).exists());
}

#[tokio::test]
async fn an_fb2_and_a_book_without_contents_answer_too() {
    let nested = Prepared::earlier("nested.fb2").unwrap();
    let read = of_edition(&nested.server, &nested.edition).await.unwrap();
    assert_eq!(read.entries().len(), 4);
    let plain = Prepared::earlier("plain.epub").unwrap();
    assert!(of_edition(&plain.server, &plain.edition).await.unwrap().is_empty());
    assert!(
        kept_file(&plain.server, &plain.digest).is_file(),
        "an empty answer is kept"
    );
}

#[tokio::test]
async fn a_kepub_gives_the_names_its_epub_does() {
    let mut read = Vec::new();
    for name in ["../ebooks/orchard.epub", "../ebooks/orchard.kepub.epub"] {
        let book = Prepared::earlier(name).unwrap();
        let contents = of_edition(&book.server, &book.edition).await.unwrap();
        read.push(contents.entries().to_vec());
    }
    let titles: Vec<&str> = read[1].iter().map(|entry| entry.title.as_str()).collect();
    assert_eq!(titles, ["The gate", "The well", "The ladder"]);
    assert_eq!(
        serde_json::to_value(&read[0]).unwrap(),
        serde_json::to_value(&read[1]).unwrap()
    );
}

mod kept;
mod named;
