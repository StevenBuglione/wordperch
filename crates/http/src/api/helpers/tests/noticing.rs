use serde_json::{Value, json};
use wordperch_library::events::{BOOK_ADDED, BOOK_FINISHED, Event, emit, emit_to_all};
use wordperch_store::now;

use super::{PATH, Shelves, ids, turned, words};
use crate::api::browse::tests::stocked::{PLAIN, Stocked, Volume};

const LIST: &str = "ghost-stories";

fn on_the_list() -> Value {
    json!([{ "place": "choices.shelf", "value": LIST }])
}

impl Shelves {
    async fn with_a_list() -> Self {
        let shelves = Self::new().await;
        let books = ["carmilla", "the-lifted-veil", "persuasion"];
        shelves.stocked.shelve(LIST, "manual", &books);
        shelves
    }

    pub(super) fn finishes(&self, book: &str) {
        let stocked = &self.stocked;
        stocked.finish(&stocked.ada, book, now());
        let subject = format!("{book}@{}", wordperch_store::uuid().unwrap());
        let event = Event {
            principal: &stocked.ada,
            kind: BOOK_FINISHED,
            subject: &subject,
            book,
            data: "{}",
        };
        emit(&stocked.linked.house.db, event, now()).unwrap();
    }

    fn arrives(&self, book: &str) {
        emit_to_all(&self.stocked.linked.house.db, BOOK_ADDED, book, book, now()).unwrap();
    }
}

#[tokio::test]
async fn finishing_a_book_from_the_list_brings_the_next_one() {
    let shelves = Shelves::with_a_list().await;
    let page = shelves.keep("reading-order", on_the_list(), 1).await;
    assert_eq!(ids(&page["card"]), ["carmilla", "the-lifted-veil", "persuasion"]);
    shelves.finishes("middlemarch");
    shelves.at(now()).await;
    assert_eq!(shelves.count("helper_run"), 0);
    shelves.finishes("carmilla");
    shelves.at(now()).await;
    shelves.at(now()).await;
    let told = shelves.messages().await;
    assert_eq!(told.len(), 1);
    assert_eq!(told[0]["body"], "Next in your collection: the lifted veil.");
    assert_eq!(told[0]["bookId"], "the-lifted-veil");
    let own = format!("{PATH}/{}", page["id"].as_str().unwrap());
    let page = shelves.done("GET", &own, Value::Null).await;
    assert_eq!(ids(&page["card"]), ["the-lifted-veil", "persuasion"]);
    let history = shelves.done("GET", &format!("{own}/history"), Value::Null).await;
    let runs = history["runs"].as_array().unwrap();
    assert_eq!(runs.len(), 1);
    assert_eq!(
        (&runs[0]["pressed"], &runs[0]["told"], &runs[0]["message"]),
        (&json!(false), &json!(true), &told[0]["body"])
    );
}

#[tokio::test]
async fn a_list_is_asked_for_before_it_is_kept_and_again_once_it_is_gone() {
    let shelves = Shelves::with_a_list().await;
    shelves.stocked.run(
        "INSERT INTO reader_shelf(id,principal_id,kind,name,rules,sort,position,created_at,updated_at)
         SELECT 'smart-list',principal_id,'smart','Smart','{}','title',2,1,1 FROM reader_shelf",
        [],
    );
    let preview = shelves.preview("reading-order", json!([])).await;
    let turn = turned(&preview, "choices.shelf");
    assert_eq!(turn["lost"], true);
    assert_eq!(preview["card"].get("empty"), None);
    assert!(words(&preview["sentences"][0]).contains("Which collection?"));
    let options = turn["options"].as_array().unwrap();
    assert_eq!(options.len(), 1);
    assert_eq!((&options[0]["value"], &options[0]["count"]), (&json!(LIST), &json!(3)));
    let asked = json!({
        "operationId": "00000000-0000-4000-8000-000000000009", "example": "reading-order", "changes": [],
        "fingerprint": preview["fingerprint"], "zone": super::ZONE,
    });
    assert_eq!(shelves.ask("POST", PATH, asked).await.0, 422);
    let page = shelves.keep("reading-order", on_the_list(), 1).await;
    assert_eq!(page["state"], "on");
    let own = format!("{PATH}/{}", page["id"].as_str().unwrap());
    shelves.stocked.run("DELETE FROM reader_shelf_book", []);
    shelves.stocked.run("DELETE FROM reader_shelf WHERE id=?", [LIST]);
    let page = shelves.done("GET", &own, Value::Null).await;
    assert_eq!(page["state"], "waiting");
    shelves.finishes("carmilla");
    shelves.finishes("persuasion");
    shelves.at(now()).await;
    assert_eq!(shelves.messages().await.len(), 1);
}

#[tokio::test]
async fn a_new_book_by_a_writer_they_finished_is_noticed_and_shown_beforehand() {
    let gaskell: &[(i64, &str)] = &[(1, "Elizabeth Gaskell")];
    let eliot: &[(i64, &str)] = &[(2, "George Eliot")];
    let volumes: Vec<Volume<'_>> = [("cranford", gaskell), ("ruth", gaskell), ("romola", eliot)]
        .into_iter()
        .zip(1..)
        .map(|((id, writers), series)| Volume {
            id,
            series: (series, id),
            writers,
            ..PLAIN
        })
        .collect();
    let shelves = Shelves {
        stocked: Stocked::with(&volumes).await,
    };
    let before = shelves.preview("writers-i-like", json!([])).await;
    assert_eq!((&before["title"], ids(&before["card"]).len()), (&json!("Right now"), 0));
    assert!(before["card"]["empty"].is_string());
    shelves.finishes("cranford");
    let preview = shelves.preview("writers-i-like", json!([])).await;
    assert_eq!(preview["title"], "It would have found");
    assert_eq!(ids(&preview["card"]).len(), 1);
    assert_eq!(
        words(&preview["sentences"][0]),
        "When a book is added by the same author as one you’ve finished, it sends you a message."
    );
    let page = shelves.keep("writers-i-like", json!([]), 1).await;
    assert_eq!(ids(&page["card"]).len(), 0);
    let list = shelves.done("GET", PATH, Value::Null).await;
    assert_eq!(list["helpers"][0]["line"], "When a book is added");
    for book in ["ruth", "romola", "not-theirs"] {
        shelves.arrives(book);
    }
    shelves.at(now()).await;
    let told = shelves.messages().await;
    assert_eq!(told.len(), 1);
    assert_eq!(told[0]["body"], "New from Elizabeth Gaskell: ruth.");
    assert_eq!(shelves.count("helper_run"), 1);
    assert_eq!(shelves.count("helper_event"), 0);
}

impl Shelves {
    fn on_it(&self) -> Vec<String> {
        let db = &self.stocked.linked.house.db;
        let mut found = db
            .prepare("SELECT book_id FROM reader_shelf_book WHERE shelf_id=? ORDER BY position")
            .unwrap();
        let all = found.query_map([LIST], |row| row.get(0)).unwrap();
        all.map(Result::unwrap).collect()
    }
}

#[tokio::test]
async fn a_finished_book_goes_into_the_collection_and_can_be_taken_back() {
    let shelves = Shelves::with_a_list().await;
    let page = shelves.keep("keep-finished", on_the_list(), 1).await;
    assert_eq!(ids(&page["card"]), ["persuasion", "the-lifted-veil", "carmilla"]);
    let own = format!("{PATH}/{}", page["id"].as_str().unwrap());
    shelves.finishes("carmilla");
    shelves.at(now()).await;
    assert_eq!((shelves.count("helper_run"), shelves.on_it().len()), (0, 3));
    shelves.finishes("middlemarch");
    shelves.at(now()).await;
    shelves.at(now()).await;
    assert_eq!(
        shelves.on_it(),
        ["carmilla", "the-lifted-veil", "persuasion", "middlemarch"]
    );
    assert_eq!(shelves.messages().await.len(), 0);
    let history = shelves.done("GET", &format!("{own}/history"), Value::Null).await;
    let run = &history["runs"][0];
    assert_eq!((&run["undo"], ids(run)), (&json!("possible"), vec!["middlemarch"]));
    let undo = format!("{own}/runs/{}/undo", run["id"].as_str().unwrap());
    let page = shelves.done("POST", &undo, json!({})).await;
    assert_eq!(ids(&page["card"]), ["persuasion", "the-lifted-veil", "carmilla"]);
    shelves.done("POST", &undo, json!({})).await;
    assert_eq!(shelves.on_it(), ["carmilla", "the-lifted-veil", "persuasion"]);
}

#[tokio::test]
async fn a_collection_someone_shares_is_read_and_never_written_to() {
    let shelves = Shelves::with_a_list().await;
    shelves.stocked.run(
        "INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,key_in_vault,active)
         SELECT 'someone-else',connection_id,upstream_id+900,'Mae',key_ciphertext,key_in_vault,1 FROM library_reader WHERE id=?",
        [&shelves.stocked.ada],
    );
    shelves.stocked.run(
        "INSERT INTO reader_account(principal_id,username,password_hash,recovery_verifier,changed_at,legacy_sign_in)
         VALUES('someone-else','mae','made-up',randomblob(32),1,0)",
        [],
    );
    shelves.stocked.run(
        "INSERT INTO reader_shelf(id,principal_id,kind,name,shared,position,created_at,updated_at)
         VALUES('maes-books','someone-else','collection','Mae',1,1,1,1)",
        [],
    );
    let offered = async |example: &str| {
        let preview = shelves.preview(example, json!([])).await;
        turned(&preview, "choices.shelf")["options"].as_array().unwrap().len()
    };
    assert_eq!((offered("reading-order").await, offered("keep-finished").await), (2, 1));
    let theirs = json!([{ "place": "choices.shelf", "value": "maes-books" }]);
    let asked = json!({ "example": "keep-finished", "changes": theirs, "zone": super::ZONE });
    let (status, body) = shelves.ask("POST", &format!("{PATH}/preview"), asked).await;
    assert_eq!((status, &body["code"]), (422, &json!("invalid_helper")));
}

#[tokio::test]
async fn what_happened_before_a_pause_is_never_told_and_holds_up_nobody() {
    let shelves = Shelves::with_a_list().await;
    let paused = shelves.keep("reading-order", on_the_list(), 1).await;
    let own = format!("{PATH}/{}", paused["id"].as_str().unwrap());
    shelves.done("PATCH", &own, json!({ "on": false })).await;
    shelves.stocked.run(
        "WITH RECURSIVE many(n) AS (SELECT 1 UNION ALL SELECT n+1 FROM many WHERE n<250)
         INSERT INTO helper_event(helper_id, principal_id, rule, kind, subject, book_id, at, look_at)
         SELECT id, principal_id, 'next', 'book.finished', 'old-'||n, 'carmilla', 1, 1 FROM helper, many",
        [],
    );
    shelves.keep("reading-order", on_the_list(), 2).await;
    shelves.finishes("carmilla");
    shelves.at(now()).await;
    assert_eq!(shelves.count("helper_run"), 1);
    assert_eq!(shelves.messages().await.len(), 1);
    assert_eq!(shelves.count("helper_event"), 250);
    shelves.done("PATCH", &own, json!({ "on": true })).await;
    assert_eq!(shelves.count("helper_event"), 0);
    shelves.at(now()).await;
    assert_eq!(shelves.count("helper_run"), 1);
}

#[tokio::test]
async fn a_change_to_a_running_helper_keeps_what_just_happened() {
    let shelves = Shelves::with_a_list().await;
    let page = shelves.keep("reading-order", on_the_list(), 1).await;
    let own = format!("{PATH}/{}", page["id"].as_str().unwrap());
    shelves.finishes("carmilla");
    shelves.done("PATCH", &own, json!({ "messages": 1 })).await;
    shelves.done("PATCH", &own, json!({ "onTv": true })).await;
    assert_eq!(shelves.count("helper_event"), 1);
    shelves.at(now()).await;
    assert_eq!(shelves.count("helper_run"), 1);
}
