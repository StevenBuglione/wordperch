use rusqlite::params;
use serde_json::{Value, json};
use wordperch_crypto::tokens::verifier;

use crate::api::catalog::tests::Shelves;

const CHAPTER: &str = "one.xhtml";
const HALFWAY: usize = 700;

struct Opened {
    home: Shelves,
    ada: String,
    tv: String,
    book: String,
    edition: String,
    length: usize,
}

impl Opened {
    async fn new() -> Self {
        let home = Shelves::new();
        home.library("Attic", "The Lantern Road", None);
        let ada = home.enroll("ada").await;
        let token = "t".repeat(43);
        home.change(
            "INSERT INTO display_device(id,principal_id,name,verifier,expires_at,last_active_at)
             VALUES('den',?,'Den',?,9999999999,5)",
            params![home.id("ada"), verifier(&token).as_slice()],
        );
        let book = home.books(&ada).await[0].1.clone();
        let edition = home.prepares(&ada, &book).await.body["editionId"]
            .as_str()
            .unwrap()
            .to_owned();
        let text: String = home
            .house
            .db
            .query_row(
                "SELECT text FROM reading_resource WHERE edition_id=? AND href=?",
                [&edition, CHAPTER],
                |row| row.get(0),
            )
            .unwrap();
        let length = text.encode_utf16().count();
        assert!(length > HALFWAY + 200, "{length}");
        Self {
            home,
            ada,
            tv: format!("wordperch-display={token}"),
            book,
            edition,
            length,
        }
    }

    async fn asks(&self, method: &str, cookie: &str, action: &str, body: Value) -> (u16, Value) {
        let display = if cookie == self.tv { "display/" } else { "" };
        let path = format!("{display}editions/{}/{action}", self.edition);
        let reply = self.home.house.call(method, &path, cookie, body).await;
        (reply.status, reply.body)
    }

    async fn completes(&self, cookie: &str, mode: &str) -> (u16, Value) {
        let asked = json!({ "href": CHAPTER, "mode": mode });
        self.asks("POST", cookie, "chapters/complete", asked).await
    }

    async fn is_refused(&self, cookie: &str, why: &str) {
        let (status, body) = self.completes(cookie, "page").await;
        assert_eq!((status, &body["code"]), (409, &json!("chapter_not_read")), "{why}");
        for (list, cookie) in [("books", &self.ada), ("display/books", &self.tv)] {
            assert!(!self.is_marked(list, cookie).await, "{why}: {list}");
        }
        let (_, chapters) = self.asks("GET", cookie, "chapters", Value::Null).await;
        assert_eq!(chapters["chapters"], json!([]), "{why}");
    }

    async fn is_marked(&self, list: &str, cookie: &str) -> bool {
        let path = format!("{list}/{}/detail", self.book);
        let page = self.home.house.call("GET", &path, cookie, Value::Null).await;
        assert_eq!(page.status, 200, "{path}: {}", page.body);
        let sections = page.body["sections"].as_array().unwrap();
        let chapter = sections.iter().find(|section| section["href"] == CHAPTER).unwrap();
        chapter["completed"] == json!(true)
    }

    async fn begins(&self, cookie: &str, revision: i32) -> String {
        let place = json!({ "href": CHAPTER, "offset": 0, "baseRevision": revision });
        let (status, writer) = self.asks("POST", cookie, "read-ranges/writer", place).await;
        assert_eq!(status, 200, "{writer}");
        writer["epoch"].as_str().unwrap().to_owned()
    }

    async fn reads(&self, cookie: &str, epoch: &str, sequence: i32, end: usize) -> (u16, Value) {
        let read = json!({
            "epoch": epoch, "sequence": sequence, "end": end,
            "operationId": format!("00000000-0000-4000-8000-00000000000{sequence}"),
        });
        self.asks("POST", cookie, "read-ranges", read).await
    }

    fn minutes_pass(&self) {
        self.home.change(
            "UPDATE reading_evidence_writer SET last_recorded_ms=last_recorded_ms-?",
            [600_000],
        );
    }
}

#[tokio::test]
async fn a_chapter_counts_only_once_it_was_read_to_its_end() {
    let open = Opened::new().await;
    open.is_refused(&open.ada, "nothing was read").await;

    let last = open.length - 1;
    let jump = json!({ "href": CHAPTER, "offset": last, "expectedRevision": 0 });
    let (status, moved) = open.asks("PUT", &open.tv, "progress", jump).await;
    assert_eq!(status, 200, "{moved}");
    open.is_refused(&open.ada, "a jump to the end is not reading").await;
    open.is_refused(&open.tv, "nor from the TV").await;

    let epoch = open.begins(&open.ada, 1).await;
    let (status, hasty) = open.reads(&open.ada, &epoch, 1, HALFWAY).await;
    assert_eq!((status, &hasty["code"]), (409, &json!("reading_batch_too_early")));
    open.minutes_pass();
    assert_eq!(open.reads(&open.ada, &epoch, 1, HALFWAY).await.0, 200);
    open.is_refused(&open.ada, "half of it was read").await;

    open.minutes_pass();
    assert_eq!(open.reads(&open.ada, &epoch, 2, open.length).await.0, 200);
    let (status, done) = open.completes(&open.ada, "page").await;
    assert_eq!(status, 200, "{done}");
    assert_eq!(done["chapters"][0]["href"], CHAPTER);
    assert_eq!(done["chapters"][0]["mode"], "page");
    for (list, cookie) in [("books", &open.ada), ("display/books", &open.tv)] {
        assert!(open.is_marked(list, cookie).await, "{list}");
    }
    let (_, on_tv) = open.asks("GET", &open.tv, "chapters", Value::Null).await;
    assert_eq!(on_tv, done);
}

#[tokio::test]
async fn a_chapter_read_on_the_tv_counts_as_read_there_and_for_its_reader_only() {
    let open = Opened::new().await;
    let bea = open.home.enroll("bea").await;
    open.home.prepares(&bea, &open.book).await;
    let epoch = open.begins(&open.tv, 0).await;
    open.minutes_pass();
    assert_eq!(open.reads(&open.tv, &epoch, 1, open.length).await.0, 200);
    let (status, done) = open.completes(&open.tv, "page").await;
    assert_eq!((status, &done["chapters"][0]["mode"]), (200, &json!("tv")));
    assert!(open.is_marked("books", &open.ada).await);
    let (status, refused) = open.completes(&bea, "page").await;
    assert_eq!((status, &refused["code"]), (409, &json!("chapter_not_read")));
    assert!(!open.is_marked("books", &bea).await);
}
