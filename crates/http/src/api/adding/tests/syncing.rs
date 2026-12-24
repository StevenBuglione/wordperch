use axum::body::to_bytes;
use wordperch_testkit::library::FakeKavita;
use wordperch_testkit::library::data::{OWNER, Series};

use super::*;
use crate::api::browse::tests::linked;

struct Kept {
    book: String,
    edition: String,
    seen: [Value; 6],
}

impl Home {
    pub(super) async fn connected() -> (Self, FakeKavita) {
        let mut house = House::new();
        let kavita = linked::connect(&mut house);
        let home = Self::of(house).await;
        linked::bind(&home.house, &home.id("ada"), &OWNER);
        (home, kavita)
    }

    pub(super) async fn opens(&self, who: &str, book: &str) -> String {
        for _ in 0..200 {
            let path = format!("books/{book}/prepare");
            let reply = self.ask(who, "POST", &path, json!({})).await;
            if reply.status == 200 {
                return text(&reply.body, "editionId").to_owned();
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("{book} did not open");
    }

    async fn read_by_ada(&self, item: &Value, bytes: &[u8], note: &str) -> Kept {
        let book = text(&item["book"], "id").to_owned();
        let edition = self.opens(&self.ada, &book).await;
        let ada = self.id("ada");
        self.house
            .db
            .execute(
                "INSERT INTO reading_checkpoint(principal_id,edition_id,href,utf16_offset,revision)
                 VALUES(?,?,'one.xhtml',40,3)",
                [&ada, &edition],
            )
            .unwrap();
        self.house
            .db
            .execute(
                "INSERT INTO reader_note(id,principal_id,book_id,edition_id,href,start_offset,end_offset,quote,body,
                    created_at,updated_at) VALUES(?1,?2,?3,?4,'one.xhtml',1,9,'lamp',?1,1,1)",
                [note, &ada, &book, &edition],
            )
            .unwrap();
        let seen = self.kept_by_ada(&book, &edition).await;
        assert!(seen[0].to_string().contains("40"), "{}", seen[0]);
        assert_eq!(seen[1]["notes"][0]["body"], note, "{}", seen[1]);
        assert_eq!(seen[2]["href"], "one.xhtml", "{}", seen[2]);
        assert!(seen[4].to_string().contains("is lit at dusk"), "{}", seen[4]);
        assert_eq!(seen[5], digest(bytes));
        Kept { book, edition, seen }
    }

    async fn kept_by_ada(&self, book: &str, edition: &str) -> [Value; 6] {
        [
            self.get(&self.ada, &format!("editions/{edition}/progress")).await,
            self.get(&self.ada, &format!("books/{book}/notes")).await,
            self.get(&self.ada, &format!("editions/{edition}/markup?href=one.xhtml"))
                .await,
            self.get(&self.ada, &format!("books/{book}")).await,
            json!(self.words_of(edition)),
            json!(self.file_of(&self.ada, edition).await),
        ]
    }

    fn words_of(&self, edition: &str) -> String {
        self.house
            .db
            .query_row(
                "SELECT group_concat(text) FROM reading_resource WHERE edition_id=?",
                [edition],
                |row| row.get(0),
            )
            .unwrap()
    }

    pub(super) async fn file_of(&self, who: &str, edition: &str) -> String {
        let asked = Request::builder()
            .uri(format!("/api/v2/editions/{edition}/content"))
            .header(header::COOKIE, who)
            .body(Body::empty())
            .unwrap();
        let reply = Box::pin(self.house.server.serve(asked)).await.unwrap();
        assert_eq!(reply.status().as_u16(), 200);
        digest(&to_bytes(reply.into_body(), 1_000_000).await.unwrap())
    }
}

fn rearranged(library: &mut Vec<Series>) {
    library.retain(|series| series.name != "Riverside Tales");
    let lantern = library.iter_mut().find(|series| series.name == "The Lantern").unwrap();
    lantern.revision = "r2";
    let key = lantern.books.iter_mut().find(|book| book.id == 102).unwrap();
    key.title = "The Brass Key";
    let mut bell = key.clone();
    (bell.id, bell.title, bell.number) = (103, "The Copper Bell", Some(3.0));
    lantern.books.push(bell);
}

#[tokio::test]
async fn a_librarys_sync_leaves_added_books_alone_and_a_removed_one_gone() {
    let (home, kavita) = Home::connected().await;
    let harbour = volume("Harbour Lights", "Ines Moor", None, "");
    let tide = volume("Gone Tide", "Ines Moor", None, "");
    let shared = home.add(&home.ada, "road.epub", &lantern()).await;
    let private = home.add(&home.ada, "harbour.epub", &harbour).await;
    assert_eq!(home.show(&home.ada, &private, "private").await.status, 200);
    let gone = home.add(&home.ada, "tide.epub", &tide).await;
    let kept = [
        home.read_by_ada(&shared, &lantern(), "about the road").await,
        home.read_by_ada(&private, &harbour, "about the harbour").await,
    ];
    let left = home.read_by_ada(&gone, &tide, "about the tide").await;

    linked::sync(&home.house, &[&home.ada]).await;
    let mine = ["Harbour Lights", "The Lantern Road"];
    let first = home.titles(&home.ada).await;
    for title in mine.iter().chain(&["Gone Tide", "Riverside Tales", "The Iron Key"]) {
        assert!(first.iter().any(|known| known == title), "{title} in {first:?}");
    }
    let path = format!("{PATH}/{}", text(&gone, "id"));
    assert_eq!(home.ask(&home.ada, "DELETE", &path, Value::Null).await.status, 204);

    kavita.rearrange(rearranged);
    for _ in 0..2 {
        linked::sync(&home.house, &[&home.ada]).await;
        assert_eq!(
            home.titles(&home.ada).await,
            [
                "Harbour Lights",
                "Old Ledger",
                "The Brass Key",
                "The Copper Bell",
                "The Lantern",
                "The Lantern Road"
            ]
        );
        for one in &kept {
            assert_eq!(home.kept_by_ada(&one.book, &one.edition).await, one.seen);
            assert_eq!(home.opens(&home.ada, &one.book).await, one.edition);
        }
        assert_eq!(home.titles(&home.carl).await, ["The Lantern Road"]);
        for path in [
            path.clone(),
            format!("books/{}", left.book),
            format!("editions/{}/markup?href=one.xhtml", left.edition),
        ] {
            let reply = home.ask(&home.ada, "GET", &path, Value::Null).await;
            assert_eq!(reply.status, 404, "{path}: {}", reply.body);
        }
    }
    assert_eq!(home.originals(), 2, "the removed book's file did not come back");
}
