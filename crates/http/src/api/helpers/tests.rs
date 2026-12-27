mod bounds;
mod diary;
mod keeping;
mod noticing;
mod sharing;
mod timing;

use serde_json::{Value, json};

use crate::api::browse::tests::stocked::{PLAIN, Stocked, TV, Volume};

const PATH: &str = "me/helpers";
const ZONE: &str = "America/New_York";
const OPERATION: &str = "00000000-0000-4000-8000-00000000000";

const SHELF: [(&str, i64); 6] = [
    ("the-time-machine", 32_500),
    ("the-lifted-veil", 16_000),
    ("carmilla", 28_000),
    ("middlemarch", 316_000),
    ("persuasion", 83_000),
    ("no-count", 0),
];

pub(super) struct Shelves {
    pub(super) stocked: Stocked,
}

impl Shelves {
    pub(super) async fn new() -> Self {
        let volumes: Vec<Volume<'_>> = (1..)
            .zip(SHELF)
            .map(|(series, (id, words))| Volume {
                id,
                series: (series, id),
                words,
                ..PLAIN
            })
            .collect();
        Self {
            stocked: Stocked::with(&volumes).await,
        }
    }

    pub(super) async fn ask(&self, method: &str, path: &str, body: Value) -> (u16, Value) {
        let linked = &self.stocked.linked;
        let reply = linked.house.call(method, path, &linked.cookie, body).await;
        (reply.status, reply.body)
    }

    pub(super) async fn done(&self, method: &str, path: &str, body: Value) -> Value {
        let (status, body) = self.ask(method, path, body).await;
        assert!((200..300).contains(&status), "{method} {path}: {status} {body}");
        body
    }

    pub(super) async fn on_the_tv(&self, method: &str, path: &str, body: Value) -> (u16, Value) {
        let cookie = format!("wordperch-display={TV}");
        let reply = self.stocked.linked.house.call(method, path, &cookie, body).await;
        (reply.status, reply.body)
    }

    pub(super) async fn as_reader(&self, cookie: &str, method: &str, path: &str) -> (u16, Value) {
        let reply = self.stocked.linked.house.call(method, path, cookie, Value::Null).await;
        (reply.status, reply.body)
    }

    pub(super) async fn preview(&self, example: &str, changes: Value) -> Value {
        let asked = json!({ "example": example, "changes": changes, "zone": ZONE });
        self.done("POST", "me/helpers/preview", asked).await
    }

    pub(super) async fn keep(&self, example: &str, changes: Value, nth: u8) -> Value {
        let preview = self.preview(example, changes.clone()).await;
        let asked = json!({
            "operationId": format!("{OPERATION}{nth}"), "example": example, "changes": changes,
            "fingerprint": preview["fingerprint"], "zone": ZONE,
        });
        self.done("POST", PATH, asked).await
    }

    pub(super) fn count(&self, table: &str) -> i64 {
        let sql = format!("SELECT COUNT(*) FROM {table}");
        let db = &self.stocked.linked.house.db;
        db.query_row(&sql, [], |row| row.get(0)).unwrap()
    }
}

pub(super) fn words(sentence: &Value) -> String {
    let words = sentence["words"].as_array().unwrap().iter();
    words.map(|word| word["text"].as_str().unwrap()).collect()
}

pub(super) fn ids(card: &Value) -> Vec<&str> {
    let books = card["books"].as_array().unwrap().iter();
    books.map(|book| book["id"].as_str().unwrap()).collect()
}

pub(super) fn turned<'a>(page: &'a Value, place: &str) -> &'a Value {
    let sentences = page["sentences"].as_array().unwrap().iter();
    let mut words = sentences.flat_map(|sentence| sentence["words"].as_array().unwrap());
    let found = words.find(|word| word["turn"]["place"] == place);
    &found.unwrap_or_else(|| panic!("{place} can't be turned in {page}"))["turn"]
}
