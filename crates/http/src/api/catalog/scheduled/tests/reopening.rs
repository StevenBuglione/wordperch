use std::io::Write;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tracing_subscriber::fmt::MakeWriter;

use super::Shelves;
use crate::api::prepare::evict;

const TITLE: &str = "The Lantern Road";
const SOON: Duration = Duration::from_secs(20);
const A_MOMENT: Duration = Duration::from_millis(150);

#[derive(Clone, Default)]
struct Told(Arc<Mutex<Vec<u8>>>);

impl Told {
    fn says(&self, words: &str) -> bool {
        String::from_utf8_lossy(&self.0.lock().unwrap()).contains(words)
    }
}

impl Write for Told {
    fn write(&mut self, line: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().write(line)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl<'a> MakeWriter<'a> for Told {
    type Writer = Self;

    fn make_writer(&'a self) -> Self {
        self.clone()
    }
}

impl Shelves {
    async fn with_a_book_nobody_is_reading() -> (Self, String, String) {
        let home = Self::new();
        home.library("Attic", TITLE, None);
        let ada = home.enroll("ada").await;
        let book = home.starts("ada", &ada, TITLE).await;
        home.change("DELETE FROM reading_checkpoint", []);
        home.change("UPDATE reader_open_edition SET opened_at=0", []);
        (home, ada, book)
    }

    async fn opens_at_once(&self, cookie: &str, book: &str) {
        let opened = tokio::time::timeout(SOON, self.prepares(cookie, book)).await.unwrap();
        assert_eq!(opened.status, 200, "{}", opened.body);
    }

    fn saved_times(&self) -> i64 {
        self.house
            .count("SELECT (SELECT count(*) FROM reader_open_edition WHERE opened_at>0) + (SELECT count(*) FROM offline_original WHERE last_read_at>0)")
    }

    async fn until(&self, done: impl Fn() -> bool) {
        let waiting = async {
            while !done() {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        };
        tokio::time::timeout(SOON, waiting).await.unwrap();
    }
}

#[tokio::test]
async fn making_room_never_takes_the_file_of_a_book_just_opened() {
    let (home, ada, book) = Shelves::with_a_book_nobody_is_reading().await;
    home.change("BEGIN IMMEDIATE", []);
    home.opens_at_once(&ada, &book).await;
    assert_eq!(home.saved_times(), 0, "the times are still to be saved");
    let digest: String = home
        .house
        .db
        .query_row("SELECT sha256 FROM offline_original", [], |row| row.get(0))
        .unwrap();
    let openings = &home.house.server.prepare.openings;
    assert_eq!(openings.unless_opening(&digest, || ()), None);
    home.change("COMMIT", []);

    home.until(|| home.saved_times() == 2).await;
    home.until(|| openings.unless_opening(&digest, || ()).is_some()).await;
}

#[tokio::test]
async fn a_time_that_could_not_be_saved_is_logged_and_its_file_stays() {
    let told = Told::default();
    let _listening = tracing::subscriber::set_default(tracing_subscriber::fmt().with_writer(told.clone()).finish());
    let (home, ada, book) = Shelves::with_a_book_nobody_is_reading().await;
    home.house
        .db
        .execute_batch(
            "CREATE TRIGGER full BEFORE UPDATE ON reader_open_edition BEGIN SELECT RAISE(ABORT,'no room'); END",
        )
        .unwrap();
    home.opens_at_once(&ada, &book).await;
    home.until(|| told.says("When a book was last opened could not be kept"))
        .await;
    assert_eq!(home.saved_times(), 0);
    evict(&home.house.server, None).await;
    assert_eq!(home.let_go(), 0, "it may be on the screen right now");
}

#[tokio::test]
async fn a_book_nobody_opened_still_makes_room() {
    let (home, _, _) = Shelves::with_a_book_nobody_is_reading().await;
    evict(&home.house.server, None).await;
    assert_eq!(home.let_go(), 1);
}

#[tokio::test]
async fn stopping_waits_until_the_times_are_saved() {
    let (home, ada, book) = Shelves::with_a_book_nobody_is_reading().await;
    home.change("BEGIN IMMEDIATE", []);
    home.opens_at_once(&ada, &book).await;
    let server = Arc::clone(&home.house.server);
    let mut stopping = tokio::spawn(async move { server.close_openings().await });
    assert!(tokio::time::timeout(A_MOMENT, &mut stopping).await.is_err());
    home.change("COMMIT", []);
    tokio::time::timeout(SOON, stopping).await.unwrap().unwrap();
    assert_eq!(home.saved_times(), 2);

    home.change("UPDATE reader_open_edition SET opened_at=0", []);
    home.opens_at_once(&ada, &book).await;
    assert_eq!(home.saved_times(), 2, "a stopping server saves before it answers");
}
