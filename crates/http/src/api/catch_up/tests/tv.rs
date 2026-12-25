use rusqlite::params;
use serde_json::{Value, json};
use wordperch_crypto::tokens::verifier;
use wordperch_store::now;

use super::super::super::ai::space::tests::script::Step;
use super::super::super::ai::space::tests::world::{ANN, BOB, BOOK, World, cookie_of, first_text};
use super::{RANG, returned};

const LEDGER: &str = "work-ledger";

fn tv_of(reader: &str) -> String {
    if reader == ANN { "T" } else { "U" }.repeat(43)
}

fn asking() -> Value {
    json!({"operationId": wordperch_store::uuid().unwrap()})
}

impl World {
    fn pair(&self, reader: &str, expires: i64) {
        self.db
            .execute(
                "INSERT INTO display_device(id,principal_id,name,verifier,expires_at,last_active_at) VALUES(?,?,?,?,?,5)",
                params![
                    wordperch_store::uuid().unwrap(),
                    reader,
                    "Living room",
                    verifier(&tv_of(reader)).as_slice(),
                    expires
                ],
            )
            .unwrap();
    }

    async fn on_tv(&self, reader: &str, book: &str, body: Option<Value>) -> (u16, Vec<Value>) {
        let cookie = format!("wordperch-display={}", tv_of(reader));
        self.called(&format!("display/books/{book}/catch-up"), cookie, body)
            .await
    }
}

#[tokio::test]
async fn a_tv_shows_the_same_page_and_asks_only_when_its_reader_chooses() {
    let world = returned();
    world.pair(ANN, now() + 100);
    let (status, before) = world.on_tv(ANN, BOOK, None).await;
    assert_eq!((status, &before), (200, &vec![world.shown().await]));
    assert_eq!(before[0]["state"], "unasked");
    assert_eq!(world.requests(), 0, "looking asks nothing");
    world.will(vec![Step::Fill(world.answer())]);
    let (status, lines) = world.on_tv(ANN, BOOK, Some(asking())).await;
    assert_eq!((status, lines.len()), (200, 2), "{lines:?}");
    assert_eq!(lines[0]["state"], "making");
    assert_eq!(lines[1]["told"]["now"]["from"][0]["quote"], RANG);
    let asked = world.script.asked.lock().unwrap()[0].whole.clone();
    assert!(!asked.contains("Corvane"), "past the place: {asked}");
    let (_, again) = world.on_tv(ANN, BOOK, Some(asking())).await;
    assert_eq!((again.len(), &again[0]["told"]), (1, &lines[1]["told"]));
    assert_eq!(world.shown().await["told"], lines[1]["told"], "the phone has it too");
    assert_eq!((world.requests(), world.kept()), (1, 1));
}

#[tokio::test]
async fn a_tv_and_a_phone_that_ask_at_once_share_one_answer() {
    let world = returned();
    world.pair(ANN, now() + 100);
    world.will(vec![Step::Fill(world.answer())]);
    let (phone, (status, tv)) = tokio::join!(world.asks(), world.on_tv(ANN, BOOK, Some(asking())));
    assert_eq!(status, 200);
    assert_eq!(phone.last().unwrap()["told"], tv.last().unwrap()["told"]);
    assert_eq!(tv.last().unwrap()["told"]["now"]["from"][0]["quote"], RANG);
    assert_eq!(world.requests(), 1);
}

#[tokio::test]
async fn a_tv_sees_only_its_own_readers_catch_up() {
    let world = returned();
    assert!(world.keeps());
    world.pair(ANN, now() + 100);
    world.pair(BOB, now() + 100);
    let (_, own) = world.on_tv(ANN, BOOK, None).await;
    assert_eq!(own[0]["state"], "ready");
    for body in [None, Some(asking())] {
        let (status, other) = world.on_tv(BOB, BOOK, body).await;
        assert_eq!((status, other[0]["state"].as_str()), (200, Some("none")));
        assert_eq!((&other[0]["told"], &other[0]["place"]), (&Value::Null, &Value::Null));
    }
    assert_eq!(world.requests(), 0);
}

#[tokio::test]
async fn a_tv_opens_only_books_its_reader_can_open() {
    let world = returned();
    world
        .db
        .execute_batch(&format!(
            "INSERT INTO library_series(id) VALUES('{LEDGER}');
             INSERT INTO library_copy VALUES('{LEDGER}','{LEDGER}','c1','12','121','origin',0,NULL);"
        ))
        .unwrap();
    world.edition("e3", LEDGER, &first_text());
    world.read(ANN, "e3", "one", 900);
    world.pair(ANN, now() + 100);
    world.pair(BOB, now() + 100);
    assert_eq!(world.on_tv(BOB, LEDGER, None).await.0, 200, "the owner can open it");
    for body in [None, Some(asking())] {
        let (status, refused) = world.on_tv(ANN, LEDGER, body).await;
        assert_eq!(
            (status, refused[0]["code"].as_str()),
            (404, Some("book_not_found")),
            "{refused:?}"
        );
    }
    assert_eq!(world.requests(), 0);
}

#[tokio::test]
async fn only_a_paired_tv_gets_in() {
    let world = returned();
    let local = format!("display/books/{BOOK}/catch-up");
    let phone = format!("wordperch-reader={}", cookie_of(ANN));
    for body in [None, Some(asking())] {
        assert_eq!(world.on_tv(ANN, BOOK, body.clone()).await.0, 401, "never paired");
        assert_eq!(
            world.called(&local, phone.clone(), body).await.0,
            401,
            "a phone's sign-in"
        );
    }
    world.pair(ANN, now() - 1);
    assert_eq!(world.on_tv(ANN, BOOK, None).await.0, 401, "expired");
    assert_eq!(world.requests(), 0);
}
