use serde_json::{Value, json};

use super::stocked::{PLAIN, Stocked, TV, Volume, one};

const EVENING: &str = "shelf-evening";

async fn paired() -> Stocked {
    let volumes = [(1, "one"), (2, "two")].map(|(series, id)| Volume {
        id,
        series: (series, id),
        ..PLAIN
    });
    let stocked = Stocked::with(&volumes).await;
    stocked.pair_a_tv();
    stocked.shelve(EVENING, "manual", &["one"]);
    stocked
}

impl Stocked {
    async fn tv_sends(&self, path: &str, body: Value) -> (u16, Value) {
        let cookie = format!("wordperch-display={TV}");
        let reply = self.linked.house.call("POST", path, &cookie, body).await;
        (reply.status, reply.body)
    }

    async fn holds(&self, book: &str) -> bool {
        let shelves = self.get(&format!("me/shelves?book={book}")).await["mine"].clone();
        one(&shelves, EVENING)["holds"] == json!(true)
    }
}

#[tokio::test]
async fn a_tv_puts_a_book_in_its_readers_collection_and_takes_it_out() {
    let stocked = paired().await;
    let path = format!("display/me/shelves/{EVENING}/books");
    for (change, held) in [("add", true), ("remove", false)] {
        let (status, body) = stocked.tv_sends(&path, json!({ change: ["two"] })).await;
        assert_eq!((status, stocked.holds("two").await), (200, held), "{body}");
    }
    assert!(stocked.holds("one").await);
}

#[tokio::test]
async fn a_tv_leaves_another_readers_collection_alone() {
    let stocked = paired().await;
    stocked.run(
        "INSERT INTO library_reader(id,name,key_ciphertext,key_in_vault,active) VALUES('ben','Ben',x'01',1,1)",
        [],
    );
    stocked.run(
        "INSERT INTO reader_shelf(id,principal_id,kind,name,sort,position,created_at,updated_at)
         VALUES('shelf-bens-own','ben','collection','Ben','manual',0,1,1)",
        [],
    );
    let path = "display/me/shelves/shelf-bens-own/books";
    let (status, body) = stocked.tv_sends(path, json!({ "add": ["two"] })).await;
    assert_eq!(status, 404, "{body}");
    let kept: i64 = stocked
        .linked
        .house
        .db
        .query_row(
            "SELECT count(*) FROM reader_shelf_book WHERE shelf_id='shelf-bens-own'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(kept, 0);
}
