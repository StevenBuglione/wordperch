use std::time::Duration;

use axum::body::Body;
use axum::http::{Request, header};
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use wordperch_crypto::tokens::to_hex;
use wordperch_testkit::book;

use crate::api::served::tests::api;
use crate::api::signed_in::tests::{From, House, ORIGIN, Reply};

mod copies;
mod covers;
mod details;
mod drawn;
mod elsewhere;
mod fitting;
mod helped;
mod keeping;
mod later;
mod looking;
mod moving;
mod namesakes;
mod pages;
mod places;
mod quickly;
mod reopened;
mod seeing;
mod sending;
mod sizes;
mod syncing;
mod telling;
mod twice;

const PATH: &str = "me/added-books";

struct Home {
    house: House,
    ada: String,
    bea: String,
    carl: String,
}

fn volume(title: &str, author: &str, series: Option<(&str, &str)>, more: &str) -> Vec<u8> {
    let series = series.map_or_else(String::new, |(name, number)| {
        format!(
            r#"<meta name="calibre:series" content="{name}"/><meta name="calibre:series_index" content="{number}"/>"#
        )
    });
    book::epub(
        &format!(
            "<dc:title>{title}</dc:title><dc:creator>{author}</dc:creator><dc:language>en</dc:language>{series}{more}"
        ),
        &format!("The lamp of {title} is lit at dusk. ").repeat(40),
    )
}

fn lantern() -> Vec<u8> {
    volume("The Lantern Road", "Mara Ellison", Some(("The River Gate", "3")), "")
}

impl Home {
    async fn new() -> Self {
        Self::of(House::new()).await
    }

    async fn of(house: House) -> Self {
        let ada = house.enroll("ada", From::OldApp).await;
        let bea = house.enroll("bea", From::OldApp).await;
        let carl = house.enroll("carl", From::OldApp).await;
        let home = Self { house, ada, bea, carl };
        home.house
            .db
            .execute(
                "INSERT INTO admin_account(principal_id,linked_at) VALUES(?,1)",
                [home.id("ada")],
            )
            .unwrap();
        home
    }

    fn id(&self, name: &str) -> String {
        self.house
            .db
            .query_row("SELECT id FROM library_reader WHERE name=?", [name], |r| r.get(0))
            .unwrap()
    }

    fn permit(&self, name: &str, upload: bool, metadata: bool, libraries: Option<&str>) {
        self.house
            .db
            .execute(
                "INSERT INTO reader_permission(principal_id,upload,metadata,libraries,updated_at) VALUES(?,?,?,?,1)
                 ON CONFLICT(principal_id) DO UPDATE SET upload=excluded.upload,metadata=excluded.metadata,
                    libraries=excluded.libraries",
                rusqlite::params![self.id(name), upload, metadata, libraries],
            )
            .unwrap();
    }

    fn restarts(&mut self) {
        let mut server = api(&self.house.server.config.state, true, None);
        server.config.origins.push(ORIGIN.to_owned());
        self.house.server = std::sync::Arc::new(server);
    }

    async fn ask(&self, who: &str, method: &str, path: &str, body: Value) -> Reply {
        self.house.call_from(From::OldApp, (method, path), who, body).await
    }

    async fn get(&self, who: &str, path: &str) -> Value {
        let reply = self.ask(who, "GET", path, Value::Null).await;
        assert_eq!(reply.status, 200, "{path}: {}", reply.body);
        reply.body
    }

    async fn announce(&self, who: &str, name: &str, bytes: &[u8]) -> Reply {
        let key = format!("test-{}", wordperch_store::uuid().unwrap());
        self.ask(
            who,
            "POST",
            PATH,
            json!({ "key": key, "name": name, "bytes": bytes.len() }),
        )
        .await
    }

    async fn part(&self, who: &str, id: &str, from: usize, bytes: &[u8]) -> Reply {
        let sent = Request::builder()
            .method("PUT")
            .uri(format!("/api/v2/{PATH}/{id}/file?from={from}"))
            .header(header::ORIGIN, ORIGIN)
            .header(header::CONTENT_TYPE, "application/octet-stream")
            .header(header::COOKIE, who)
            .body(Body::from(bytes.to_vec()))
            .unwrap();
        self.house.send(sent).await
    }

    async fn settled(&self, who: &str, id: &str) -> Value {
        for _ in 0..200 {
            let item = self.get(who, &format!("{PATH}/{id}")).await;
            if item["state"] != "checking" {
                return item;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("{id} is still being checked");
    }

    async fn add(&self, who: &str, name: &str, bytes: &[u8]) -> Value {
        let announced = self.announce(who, name, bytes).await;
        assert_eq!(announced.status, 200, "{}", announced.body);
        let id = announced.body["id"].as_str().unwrap();
        let sent = self.part(who, id, 0, bytes).await;
        assert_eq!(sent.status, 200, "{}", sent.body);
        self.settled(who, id).await
    }

    async fn show(&self, who: &str, item: &Value, audience: &str) -> Reply {
        let path = format!("{PATH}/{}/audience", text(item, "id"));
        self.ask(who, "PUT", &path, json!({ "audience": audience })).await
    }

    async fn titles(&self, who: &str) -> Vec<String> {
        let books = self.get(who, "books").await;
        let mut titles = books["books"]
            .as_array()
            .unwrap()
            .iter()
            .map(|book| text(book, "title").to_owned())
            .collect::<Vec<_>>();
        titles.sort();
        titles
    }

    fn originals(&self) -> usize {
        std::fs::read_dir(self.house.server.prepare.dirs.originals()).map_or(0, Iterator::count)
    }
}

fn text<'a>(value: &'a Value, name: &str) -> &'a str {
    value[name].as_str().unwrap_or_else(|| panic!("{name} in {value}"))
}

fn digest(bytes: &[u8]) -> String {
    to_hex(&Sha256::digest(bytes))
}
