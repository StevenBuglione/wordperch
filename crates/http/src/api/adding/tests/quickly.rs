use std::time::Duration;

use super::*;

const LONG_AGO: i64 = 5;
const SOON: Duration = Duration::from_secs(20);

impl Home {
    fn opened_at(&self, book: &str) -> i64 {
        self.house
            .db
            .query_row(
                "SELECT opened_at FROM reader_open_edition WHERE principal_id=?1 AND book_id=?2",
                [&self.id("ada"), book],
                |row| row.get(0),
            )
            .unwrap()
    }

    fn put_in_the_database(&self, statement: &str) {
        self.house.db.execute_batch(statement).unwrap();
    }

    async fn with_an_opened_book() -> (Self, String, String) {
        let home = Self::new().await;
        let book = volume("The Lantern Road", "Mara Ellison", None, "");
        let item = home.add(&home.ada, "one.epub", &book).await;
        let book = text(&item["book"], "id").to_owned();
        let edition = home.opens(&home.ada, &book).await;
        home.put_in_the_database(
            "UPDATE reader_open_edition SET opened_at=5; UPDATE offline_original SET last_read_at=5;",
        );
        (home, book, edition)
    }
}

#[tokio::test]
async fn a_book_opens_again_without_waiting_for_a_save_and_the_time_is_kept_afterwards() {
    let (home, book, edition) = Home::with_an_opened_book().await;
    home.put_in_the_database("BEGIN IMMEDIATE");
    let again = tokio::time::timeout(SOON, home.opens(&home.ada, &book)).await;
    assert_eq!(again.ok(), Some(edition));
    assert_eq!(home.opened_at(&book), LONG_AGO);
    home.put_in_the_database("COMMIT");

    let kept = async {
        while home.opened_at(&book) == LONG_AGO {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    };
    tokio::time::timeout(SOON, kept).await.unwrap();
    let read_at: i64 = home
        .house
        .db
        .query_row("SELECT min(last_read_at) FROM offline_original", [], |row| row.get(0))
        .unwrap();
    assert!(read_at > LONG_AGO, "the file counts as used");
}

#[tokio::test]
async fn a_book_with_something_to_put_right_is_saved_before_it_opens() {
    for left in [
        "DELETE FROM reader_open_edition",
        "DELETE FROM library_copy_edition",
        "UPDATE offline_original SET evicted_at=1",
    ] {
        let (home, book, edition) = Home::with_an_opened_book().await;
        home.put_in_the_database(left);
        assert_eq!(home.opens(&home.ada, &book).await, edition, "{left}");
        let whole: bool = home
            .house
            .db
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM reader_open_edition WHERE edition_id=?1 AND opened_at>5)
                    AND EXISTS(SELECT 1 FROM library_copy_edition WHERE edition_id=?1)
                    AND NOT EXISTS(SELECT 1 FROM offline_original WHERE evicted_at IS NOT NULL)",
                [&edition],
                |row| row.get(0),
            )
            .unwrap();
        assert!(whole, "{left}");
    }
}
