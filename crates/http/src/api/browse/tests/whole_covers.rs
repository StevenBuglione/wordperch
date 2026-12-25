use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use axum::body::{Body, to_bytes};
use axum::http::{Request, header};
use sha2::{Digest as _, Sha256};
use wordperch_content::blocks::hex;
use wordperch_content::helper::{Helper, Limits};
use wordperch_kavita_api::cover::Cover;
use wordperch_testkit::book::covered;

use super::linked::Linked;
use crate::api::prepare::covers::whole_cover;
use crate::api::prepare::evict;

const DRAWS: &str = r#"#!/bin/sh
read -r asked
case $asked in *\"book-cover\"*) ;; *) exit 1 ;; esac
output=${asked##*\"output\":\"}; output=${output%%\"*}
echo run >> "$0.runs"
if [ -e "$0.breaks" ]; then exit 1; fi
if [ -e "$0.refuses" ]; then
  printf '{"status":"done","result":{"kind":"book-cover","whole":false}}'
  exit
fi
printf 'the whole cover' > "$output"
printf '{"status":"done","result":{"kind":"book-cover","whole":true}}'
"#;

struct Shelf {
    ada: Linked,
    book: String,
    digest: String,
    helper: PathBuf,
    _folder: tempfile::TempDir,
}

impl Shelf {
    async fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let helper = folder.path().join("draws");
        fs::write(&helper, DRAWS).unwrap();
        fs::set_permissions(&helper, fs::Permissions::from_mode(0o755)).unwrap();
        let mut ada = Linked::new().await;
        let server = Arc::get_mut(&mut ada.house.server).unwrap();
        server.prepare.helper = Some(Helper::new(&helper, Limits::default()));
        let book = ada.id_of("books", "The Lantern").await;
        let file = covered(b"\x89PNG\r\n\x1a\n made up");
        let digest = hex(&Sha256::digest(&file));
        let shelf = Self {
            ada,
            book,
            digest,
            helper,
            _folder: folder,
        };
        let original = shelf.original();
        fs::create_dir_all(original.parent().unwrap()).unwrap();
        fs::write(original, file).unwrap();
        shelf
    }

    fn original(&self) -> PathBuf {
        let originals = self.ada.house.server.prepare.dirs.originals();
        originals.join(format!("{}.epub", self.digest))
    }

    fn kept(&self) -> PathBuf {
        self.ada.house.server.prepare.dirs.whole_covers(&self.digest)
    }

    fn prepared(&self) {
        let db = &self.ada.house.db;
        db.execute("INSERT OR IGNORE INTO library_series(id) VALUES(?)", [&self.book])
            .unwrap();
        db.execute(
            "INSERT INTO reading_edition(id,series_id,source_sha256,text_version) VALUES('e1',?,?,'v')",
            [&self.book, &self.digest],
        )
        .unwrap();
    }

    fn told(&self, what: &str) {
        fs::write(self.helper.with_extension(what), []).unwrap();
    }

    fn runs(&self) -> usize {
        fs::read_to_string(self.helper.with_extension("runs")).map_or(0, |said| said.lines().count())
    }

    async fn cover(&self) -> (String, Vec<u8>) {
        self.asked("").await
    }

    async fn asked(&self, size: &str) -> (String, Vec<u8>) {
        let asked = Request::get(format!("/api/v2/books/{}/cover{size}", self.book))
            .header(header::COOKIE, &self.ada.cookie)
            .body(Body::empty())
            .unwrap();
        let reply = Box::pin(self.ada.house.server.serve(asked)).await.unwrap();
        assert_eq!(reply.status().as_u16(), 200);
        let kind = reply.headers()[header::CONTENT_TYPE].to_str().unwrap().to_owned();
        let bytes = to_bytes(reply.into_body(), 65_536).await.unwrap();
        (kind, bytes.to_vec())
    }

    async fn of_library(&self) -> bool {
        self.cover().await.1.windows(6).any(|part| part == b"series")
    }
}

fn files(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[tokio::test]
async fn a_kept_file_gives_the_whole_cover_and_is_looked_into_once() {
    let shelf = Shelf::new().await;
    assert!(shelf.of_library().await, "the server hasn't got the file yet");
    assert_eq!(shelf.runs(), 0);
    shelf.prepared();
    for _ in 0..3 {
        let (kind, bytes) = shelf.cover().await;
        assert_eq!(
            (kind.as_str(), bytes.as_slice()),
            ("image/jpeg", &b"the whole cover"[..])
        );
    }
    assert_eq!(shelf.runs(), 1);
    assert_eq!(files(&shelf.kept()).len(), 1);
}

#[tokio::test]
async fn a_refused_picture_leaves_the_librarys_and_is_not_tried_again() {
    for told in ["refuses", "breaks"] {
        let shelf = Shelf::new().await;
        shelf.prepared();
        shelf.told(told);
        assert!(shelf.of_library().await, "{told}");
        assert!(shelf.of_library().await, "{told}");
        assert_eq!(shelf.runs(), 1, "{told}");
    }
}

#[tokio::test]
async fn another_cover_in_the_library_is_compared_anew() {
    let shelf = Shelf::new().await;
    shelf.prepared();
    shelf.cover().await;
    shelf.told("refuses");
    let chosen = Cover {
        content_type: "image/png",
        bytes: b"chosen by hand".to_vec(),
    };
    for _ in 0..2 {
        let served = whole_cover(&shelf.ada.house.server, &shelf.book, chosen.clone()).await;
        assert_eq!(served.bytes, b"chosen by hand");
        assert_eq!(served.content_type, "image/png");
    }
    assert_eq!(shelf.runs(), 2);
}

#[tokio::test]
async fn the_kept_cover_leaves_with_the_books_file() {
    let shelf = Shelf::new().await;
    shelf.prepared();
    shelf.cover().await;
    assert!(shelf.kept().exists());
    shelf
        .ada
        .house
        .db
        .execute(
            "INSERT INTO offline_original(sha256,bytes,last_read_at,evicted_at) VALUES(?,9000000000000,0,NULL)",
            [&shelf.digest],
        )
        .unwrap();
    evict(&shelf.ada.house.server, None).await;
    assert!(!shelf.original().exists());
    assert!(!shelf.kept().exists());
    assert!(shelf.of_library().await);
}

#[tokio::test]
async fn a_missing_helper_leaves_the_librarys_cover() {
    let shelf = Shelf::new().await;
    shelf.prepared();
    fs::remove_file(&shelf.helper).unwrap();
    assert!(shelf.of_library().await);
    assert!(!shelf.kept().exists(), "nothing is decided without it");
}

#[tokio::test]
async fn a_size_follows_the_whole_cover_and_goes_back_with_the_file() {
    let shelf = Shelf::new().await;
    let small = || shelf.asked("?size=small");
    let library = shelf.cover().await;
    assert_eq!(small().await, library);
    shelf.prepared();
    assert_eq!(small().await, ("image/jpeg".to_owned(), b"the whole cover".to_vec()));
    fs::remove_file(shelf.original()).unwrap();
    assert_eq!(small().await, library);
}
