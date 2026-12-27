use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use axum::body::{Body, to_bytes};
use axum::http::{Request, header};
use serde_json::Value;
use wordperch_content::helper::{Helper, Limits};
use wordperch_testkit::library::data::Zip;

use super::linked::Linked;
use crate::api::{catalog_sync, cover_checks, jobs};

const DRAWS: &str = r#"#!/bin/sh
read -r asked
case $asked in
*\"book-cover\"*) ;;
*\"cover\"*) printf '{"status":"done","result":{"kind":"cover","verdict":"cover","print":[1,2,3,4]}}'; exit ;;
*) exit 1 ;;
esac
output=${asked##*\"output\":\"}; output=${output%%\"*}
echo run >> "$0.runs"
if [ -e "$0.refuses" ]; then
  printf '{"status":"done","result":{"kind":"book-cover","whole":false}}'
  exit
fi
printf 'the whole cover' > "$output"
printf '{"status":"done","result":{"kind":"book-cover","whole":true}}'
"#;
const FILLER: usize = 2_000_000;
const RAN: &str = "SELECT count(*) FROM server_job WHERE kind='whole_covers' AND state='done'";

fn with_its_cover() -> Vec<u8> {
    let mut zip = Zip::default();
    zip.entry("mimetype", "application/epub+zip");
    zip.entry(
        "META-INF/container.xml",
        r#"<container xmlns="urn:oasis:names:tc:opendocument:xmlns:container" version="1.0"><rootfiles><rootfile full-path="book.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#,
    );
    zip.entry(
        "book.opf",
        r#"<package xmlns="http://www.idpf.org/2007/opf" version="3.0"><metadata/><manifest><item id="one" href="one.xhtml" media-type="application/xhtml+xml"/><item id="c" href="cover.png" media-type="image/png" properties="cover-image"/></manifest><spine><itemref idref="one"/></spine></package>"#,
    );
    zip.file("cover.png", b"\x89PNG\r\n\x1a\n made up");
    zip.file("filler.bin", &vec![7; FILLER]);
    zip.entry("one.xhtml", "<p>One.</p>");
    zip.finish()
}

struct Shelf {
    ada: Linked,
    helper: PathBuf,
    _folder: tempfile::TempDir,
}

impl Shelf {
    async fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let helper = folder.path().join("draws");
        fs::write(&helper, DRAWS).unwrap();
        fs::set_permissions(&helper, fs::Permissions::from_mode(0o755)).unwrap();
        let ada = Linked::checked_by(Some(Helper::new(&helper, Limits::default()))).await;
        ada.kavita.rearrange(|all| {
            for (series, at) in all.iter_mut().zip(0..) {
                series.cover.push(at);
                series.books.iter_mut().for_each(|book| book.content = with_its_cover());
            }
        });
        Self {
            ada,
            helper,
            _folder: folder,
        }
    }

    async fn started(&self) {
        let server = &self.ada.house.server;
        jobs::recover(server).await;
        catalog_sync::spawn(server);
        cover_checks::spawn(server);
        let books = self.ada.house.call("GET", "books", &self.ada.cookie, Value::Null).await;
        assert_eq!(books.status, 200, "{}", books.body);
    }

    async fn until(&self, what: &str, there: impl Fn(&Self) -> bool) {
        for _ in 0..300 {
            if there(self) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        let jobs: Vec<(String, String, Option<String>)> = self
            .ada
            .house
            .db
            .prepare("SELECT kind, state, failure FROM server_job")
            .unwrap()
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        panic!("{what}: {jobs:?}");
    }

    async fn fetched(&self) {
        self.started().await;
        self.until("the covers were not fetched", |shelf| shelf.ada.house.count(RAN) > 0)
            .await;
    }

    fn again(&self) {
        let queued = "UPDATE server_job SET state='queued', failure=NULL, finished_at=NULL WHERE kind='whole_covers'";
        self.ada.house.db.execute(queued, []).unwrap();
    }

    fn runs(&self) -> usize {
        fs::read_to_string(self.helper.with_extension("runs")).map_or(0, |said| said.lines().count())
    }

    fn kept(&self, kind: &str) -> usize {
        let folder = self.ada.house.server.prepare.dirs.fetched_covers();
        fs::read_dir(folder).map_or(0, |files| {
            files
                .filter(|file| {
                    file.as_ref()
                        .unwrap()
                        .path()
                        .extension()
                        .is_some_and(|found| found == kind)
                })
                .count()
        })
    }

    async fn cover(&self, title: &str, size: &str) -> Vec<u8> {
        let book = self.ada.id_of("books", title).await;
        let asked = Request::get(format!("/api/v2/books/{book}/cover{size}"))
            .header(header::COOKIE, &self.ada.cookie)
            .body(Body::empty())
            .unwrap();
        let reply = Box::pin(self.ada.house.server.serve(asked)).await.unwrap();
        assert_eq!(reply.status().as_u16(), 200);
        to_bytes(reply.into_body(), 65_536).await.unwrap().to_vec()
    }
}

#[tokio::test]
async fn a_book_without_a_file_here_gets_its_whole_cover_from_a_few_parts_of_it() {
    let shelf = Shelf::new().await;
    let before = shelf.cover("Riverside Tales", "?size=small").await;
    assert_ne!(before, b"the whole cover");
    shelf.fetched().await;
    for title in ["The Lantern", "Riverside Tales", "Old Ledger"] {
        assert_eq!(shelf.cover(title, "").await, b"the whole cover", "{title}");
    }
    assert_eq!(shelf.cover("Riverside Tales", "?size=small").await, b"the whole cover");
    let sent = shelf.ada.kavita.book_bytes_sent();
    let one_book = u64::try_from(FILLER).unwrap();
    assert!(
        sent > 0 && sent < one_book,
        "{sent} bytes of all the books were fetched"
    );
    let staging = shelf.ada.house.server.prepare.dirs.originals();
    assert!(!staging.exists() || fs::read_dir(staging).unwrap().next().is_none());
    assert_eq!((shelf.kept("jpg"), shelf.kept("none")), (3, 0));
}

#[tokio::test]
async fn what_was_fetched_or_refused_is_not_asked_for_again_after_a_restart() {
    for refuses in [false, true] {
        let shelf = Shelf::new().await;
        if refuses {
            fs::write(shelf.helper.with_extension("refuses"), []).unwrap();
        }
        shelf.fetched().await;
        let (sent, runs) = (shelf.ada.kavita.book_bytes_sent(), shelf.runs());
        shelf.again();
        shelf
            .until("the job did not run again", |shelf| shelf.ada.house.count(RAN) > 0)
            .await;
        assert_eq!((shelf.ada.kavita.book_bytes_sent(), shelf.runs()), (sent, runs));
        assert_eq!(shelf.cover("Old Ledger", "").await == b"the whole cover", !refuses);
    }
}

#[tokio::test]
async fn a_cover_that_could_not_be_had_is_tried_again_only_once_its_book_changes() {
    let shelf = Shelf::new().await;
    shelf.ada.kavita.answer_downloads(404);
    shelf.fetched().await;
    let asked = shelf.ada.kavita.downloads_asked();
    assert_eq!((asked, shelf.kept("none")), (4, 4));
    shelf.ada.kavita.answer_downloads(200);
    shelf.ada.kavita.rearrange(|all| {
        for series in all.iter_mut().filter(|series| series.name == "Old Ledger") {
            series.revision = "r2";
        }
    });
    let old = "UPDATE catalog_sync SET started_at=started_at-7200,finished_at=finished_at-7200";
    shelf.ada.house.db.execute(old, []).unwrap();
    shelf.ada.id_of("books", "Old Ledger").await;
    shelf
        .until("the changed book was not looked at", |shelf| shelf.kept("jpg") > 0)
        .await;
    shelf
        .until("the job did not end", |shelf| shelf.ada.house.count(RAN) > 1)
        .await;
    assert_eq!(shelf.cover("Old Ledger", "").await, b"the whole cover");
    assert_eq!((shelf.kept("jpg"), shelf.kept("none")), (1, 3));
    assert_ne!(shelf.cover("The Lantern", "").await, b"the whole cover");
}

#[tokio::test]
async fn one_request_without_an_answer_ends_the_round_and_a_silent_library_is_not_asked_at_all() {
    const FAILED: &str = "SELECT count(*) FROM server_job WHERE kind='whole_covers' AND state='failed'";
    let shelf = Shelf::new().await;
    shelf.ada.kavita.answer_downloads(500);
    shelf.started().await;
    shelf
        .until("the job did not stop", |shelf| shelf.ada.house.count(FAILED) > 0)
        .await;
    assert_eq!((shelf.ada.kavita.downloads_asked(), shelf.kept("none")), (1, 0));

    shelf.ada.kavita.answer_downloads(200);
    let subject: String = shelf
        .ada
        .house
        .db
        .query_row("SELECT subject FROM server_job WHERE kind='whole_covers'", [], |row| {
            row.get(0)
        })
        .unwrap();
    let (connection, _) = subject.rsplit_once('/').unwrap();
    let server = &shelf.ada.house.server;
    server.reached.failed(connection, Instant::now(), Instant::now());
    shelf.again();
    shelf
        .until("the job did not stop again", |shelf| shelf.ada.house.count(FAILED) > 0)
        .await;
    assert_eq!(shelf.ada.kavita.downloads_asked(), 1);

    server.reached.answered(connection, Duration::ZERO);
    shelf.again();
    shelf
        .until("the job did not go on", |shelf| shelf.ada.house.count(RAN) > 0)
        .await;
    assert_eq!(shelf.kept("jpg"), 3);
}

#[tokio::test]
async fn nothing_is_fetched_while_someone_prepares_a_book() {
    let shelf = Shelf::new().await;
    let reading = shelf.ada.house.server.prepare.busy.reading();
    shelf.started().await;
    let running = "SELECT count(*) FROM server_job WHERE kind='whole_covers' AND state='running'";
    shelf
        .until("the job did not start", |shelf| shelf.ada.house.count(running) > 0)
        .await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(shelf.ada.kavita.book_bytes_sent(), 0);
    let shown = tokio::time::timeout(Duration::from_secs(5), shelf.cover("Old Ledger", "")).await;
    assert_ne!(shown.expect("a cover never waits for the job"), b"the whole cover");
    drop(reading);
    shelf
        .until("the job did not go on", |shelf| shelf.ada.house.count(RAN) > 0)
        .await;
    assert_eq!(shelf.cover("Old Ledger", "").await, b"the whole cover");
}

#[tokio::test]
async fn a_library_that_gives_no_parts_or_no_files_keeps_its_covers_and_is_left_alone() {
    for whole_only in [true, false] {
        let shelf = Shelf::new().await;
        if whole_only {
            shelf.ada.kavita.send_only_whole_books();
        } else {
            shelf.ada.kavita.answer_downloads(403);
        }
        shelf.fetched().await;
        let covers = shelf.cover("Old Ledger", "").await;
        assert_ne!(covers, b"the whole cover");
        assert_eq!((shelf.kept("jpg"), shelf.kept("none"), shelf.runs()), (0, 0, 0));
        assert_eq!(
            shelf
                .ada
                .house
                .count("SELECT count(*) FROM server_job WHERE kind='whole_covers'"),
            1
        );
    }
}

#[tokio::test]
async fn a_cover_changed_in_the_library_or_chosen_here_stays() {
    let shelf = Shelf::new().await;
    shelf.fetched().await;
    let chosen = b"chosen by hand in the library";
    shelf.ada.kavita.rearrange(|all| {
        for series in all.iter_mut().filter(|series| series.name == "Old Ledger") {
            series.cover = chosen.to_vec();
        }
    });
    assert_eq!(shelf.cover("Old Ledger", "").await, chosen);

    let book = shelf.ada.id_of("books", "Riverside Tales").await;
    let db = &shelf.ada.house.db;
    db.execute(
        "INSERT INTO own_cover(copy_id,version,picture,chosen_at) SELECT copy_id,'v1',?,0 FROM catalog_book WHERE book_id=?",
        rusqlite::params![b"chosen here", book],
    )
    .unwrap();
    assert_eq!(shelf.cover("Riverside Tales", "").await, b"chosen here");
}
