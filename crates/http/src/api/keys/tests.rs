use std::sync::Arc;
use std::time::Duration;

use axum::body::{Body, to_bytes};
use axum::http::{Request, header};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};

use crate::api::catalog::tests::Shelves;
use crate::api::catalog_sync;

mod inside;
mod limited;
mod noted;
mod opened;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Script,
    App,
    Agent,
}

const EVERY_KIND: [Kind; 3] = [Kind::Script, Kind::App, Kind::Agent];

#[derive(Debug)]
struct Key {
    kind: Kind,
    id: String,
    sent: String,
}

const KEPT_OUT: u16 = 404;

impl Shelves {
    async fn sends(&self, method: &str, path: &str, key: &str, body: Value) -> (u16, String) {
        let sent = Request::builder()
            .method(method)
            .uri(path)
            .header(header::AUTHORIZATION, key)
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()))
            .unwrap();
        let reply = Box::pin(self.house.server.serve(sent)).await.unwrap();
        let status = reply.status().as_u16();
        let bytes = to_bytes(reply.into_body(), usize::MAX).await.unwrap();
        (status, String::from_utf8_lossy(&bytes).into_owned())
    }

    async fn makes(&self, cookie: &str, kind: Kind) -> Key {
        let (path, asked) = match kind {
            Kind::Script => ("me/keys", json!({ "label": "Script", "scopes": ["library:read"] })),
            Kind::App => ("me/reading-apps", json!({ "label": "Reader" })),
            Kind::Agent => ("me/agents", json!({ "label": "Agent" })),
        };
        self.made(cookie, kind, path, asked).await
    }

    async fn made(&self, cookie: &str, kind: Kind, path: &str, asked: Value) -> Key {
        let reply = self.house.call("POST", path, cookie, asked).await;
        assert_eq!(reply.status, 201, "{kind:?}: {}", reply.body);
        let text = |value: &Value| value.as_str().unwrap().to_owned();
        let secret = text(&reply.body["secret"]);
        let (about, sent) = match kind {
            Kind::Script => (&reply.body["key"], format!("Bearer {secret}")),
            Kind::Agent => (&reply.body["token"], format!("Bearer {secret}")),
            Kind::App => {
                let login = text(&reply.body["password"]["login"]);
                let both = STANDARD.encode(format!("{login}:{secret}"));
                (&reply.body["password"], format!("Basic {both}"))
            }
        };
        Key {
            kind,
            id: text(&about["id"]),
            sent,
        }
    }

    async fn drops(&self, cookie: &str, key: &Key) {
        let list = match key.kind {
            Kind::Script => "me/keys",
            Kind::App => "me/reading-apps",
            Kind::Agent => "me/agents",
        };
        let path = format!("{list}/{}", key.id);
        let reply = self.house.call("DELETE", &path, cookie, Value::Null).await;
        assert_eq!(reply.status, 204, "{:?}: {}", key.kind, reply.body);
    }

    async fn agent_calls(&self, key: &Key, tool: &str, arguments: Value) -> Result<Value, u16> {
        let message = json!({
            "jsonrpc": "2.0", "id": 1, "method": "tools/call",
            "params": { "name": tool, "arguments": arguments },
        });
        let (status, body) = self.sends("POST", "/mcp", &key.sent, message).await;
        if status != 200 {
            return Err(status);
        }
        Ok(serde_json::from_str::<Value>(&body).unwrap()["result"]["structuredContent"].take())
    }

    async fn finds(&self, key: &Key) -> Result<Vec<String>, u16> {
        let mut titles = match key.kind {
            Kind::Script => titles_in(&answered(
                self.sends("GET", "/api/v2/books", &key.sent, Value::Null).await,
            )?),
            Kind::Agent => titles_in(&self.agent_calls(key, "search_library", json!({})).await?),
            Kind::App => {
                let (status, feed) = self.sends("GET", "/opds/recent", &key.sent, Value::Null).await;
                if status != 200 {
                    return Err(status);
                }
                let entries = feed.split("<entry>").skip(1);
                entries
                    .map(|entry| entry.split_once("<title>").unwrap().1.split_once("</title>").unwrap().0)
                    .map(str::to_owned)
                    .collect()
            }
        };
        titles.sort();
        Ok(titles)
    }

    async fn opens(&self, key: &Key, book: &str) -> u16 {
        match key.kind {
            Kind::Script => {
                let path = format!("/api/v2/books/{book}/detail");
                self.sends("GET", &path, &key.sent, Value::Null).await.0
            }
            Kind::App => {
                let path = format!("/opds/books/{book}/file");
                self.sends("GET", &path, &key.sent, Value::Null).await.0
            }
            Kind::Agent => {
                let told = self.agent_calls(key, "get_book", json!({ "book_id": book })).await;
                match told {
                    Ok(told) if told["error"] == "book_not_found" => KEPT_OUT,
                    Ok(told) => {
                        assert_eq!(told["id"], book, "{told}");
                        200
                    }
                    Err(status) => status,
                }
            }
        }
    }

    async fn waits_for(&self, cookie: &str, wanted: &str) {
        for _ in 0..200 {
            catalog_sync::round(&self.house.server, &Arc::default()).await.unwrap();
            let unfinished = "SELECT count(*) FROM catalog_sync WHERE finished_at IS NULL OR finished_at<started_at";
            let shown = self.shown(cookie).await;
            if shown.iter().any(|title| title == wanted) && self.house.count(unfinished) == 0 {
                return;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("{wanted} isn't in the catalog");
    }

    async fn shown(&self, cookie: &str) -> Vec<String> {
        let mut titles: Vec<String> = self.books(cookie).await.into_iter().map(|(title, _)| title).collect();
        titles.sort();
        titles
    }

    async fn book(&self, cookie: &str, wanted: &str) -> String {
        let books = self.books(cookie).await;
        books.into_iter().find(|(title, _)| title == wanted).unwrap().1
    }
}

fn answered((status, body): (u16, String)) -> Result<Value, u16> {
    if status == 200 {
        Ok(serde_json::from_str(&body).unwrap())
    } else {
        Err(status)
    }
}

fn titles_in(listed: &Value) -> Vec<String> {
    let books = listed["books"].as_array().unwrap();
    books.iter().map(|b| b["title"].as_str().unwrap().to_owned()).collect()
}

#[tokio::test]
async fn a_key_in_the_sign_in_cookie_makes_no_keys() {
    let home = Shelves::new();
    home.library("Attic", "The Lantern Road", None);
    let ada = home.enroll("ada").await;
    let key = home.makes(&ada, Kind::Script).await;
    let cookie = format!("wordperch-reader={}", key.sent.trim_start_matches("Bearer "));
    let asked = json!({ "label": "More", "scopes": ["library:read"] });
    let sent = home.house.call("POST", "me/keys", &cookie, asked).await;
    assert_eq!(sent.status, 401, "{}", sent.body);
    assert_eq!(home.house.count("SELECT count(*) FROM api_key"), 1);
}
