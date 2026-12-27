use axum::body::{Body, to_bytes};
use axum::http::{Request, header};
use rusqlite::params;
use serde_json::{Value, json};
use wordperch_core::zip;
use wordperch_crypto::tokens::verifier;
use wordperch_reading_api::forget::Forget as _;

use crate::api::signed_in::tests::{From, House, ORIGIN};
use crate::{Services, Tested};

const HAN: &[u8] = include_bytes!("../../../../../../tests/fixtures/fonts/test-han.ttf");
const SLOPED: &[u8] = include_bytes!("../../../../../../tests/fixtures/fonts/test-cff.otf");
const NOT_FOUND: u16 = 404;

struct Reader {
    id: String,
    phone: String,
    tv: String,
}

struct Two {
    house: House,
    ada: Reader,
    bea: Reader,
}

struct Reply {
    status: u16,
    private: bool,
    bytes: Vec<u8>,
}

impl Reply {
    fn json(&self) -> Value {
        serde_json::from_slice(&self.bytes).unwrap_or(Value::Null)
    }
}

impl Two {
    async fn readers() -> Self {
        let house = House::new();
        house.library();
        let ada = Reader::with_a_tv(&house, "ada", 1).await;
        let bea = Reader::with_a_tv(&house, "bea", 2).await;
        Self { house, ada, bea }
    }

    async fn sends(&self, method: &str, path: &str, cookie: &str, body: Vec<u8>) -> Reply {
        let sent = Request::builder()
            .method(method)
            .uri(format!("/api/v2/{path}"))
            .header(header::ORIGIN, ORIGIN)
            .header(header::COOKIE, cookie)
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body))
            .unwrap();
        let reply = Box::pin(self.house.server.serve(sent)).await.unwrap();
        Reply {
            status: reply.status().as_u16(),
            private: reply
                .headers()
                .get(header::CACHE_CONTROL)
                .is_some_and(|kept| kept == "no-store"),
            bytes: to_bytes(reply.into_body(), usize::MAX).await.unwrap().to_vec(),
        }
    }

    async fn adds(&self, reader: &Reader, font: &[u8]) -> String {
        let added = self
            .sends("POST", "me/fonts?name=mine", &reader.phone, font.to_vec())
            .await;
        assert_eq!(added.status, 200, "{}", added.json());
        added.json()["id"].as_str().unwrap().to_owned()
    }

    async fn renames(&self, reader: &Reader, font: &str, family: &str) -> u16 {
        let named = json!({ "family": family }).to_string().into_bytes();
        self.sends("PUT", &format!("me/fonts/{font}"), &reader.phone, named)
            .await
            .status
    }

    async fn removes(&self, reader: &Reader, font: &str) -> u16 {
        self.sends("DELETE", &format!("me/fonts/{font}"), &reader.phone, Vec::new())
            .await
            .status
    }

    async fn listed(&self, reader: &Reader) -> [Vec<String>; 2] {
        let mut lists = [Vec::new(), Vec::new()];
        for (list, (path, cookie)) in lists.iter_mut().zip(reader.doors()) {
            let reply = self.sends("GET", path, cookie, Vec::new()).await;
            assert_eq!(reply.status, 200, "{path}");
            let fonts = reply.json()["fonts"].as_array().unwrap().clone();
            list.extend(fonts.iter().map(|font| font["family"].as_str().unwrap().to_owned()));
        }
        lists
    }

    async fn fetches(&self, reader: &Reader, font: &str) -> [Reply; 2] {
        let [(phone, on_phone), (tv, on_tv)] = reader.doors();
        [
            self.sends("GET", &format!("{phone}/{font}"), on_phone, Vec::new())
                .await,
            self.sends("GET", &format!("{tv}/{font}"), on_tv, Vec::new()).await,
        ]
    }
}

impl Reader {
    async fn with_a_tv(house: &House, name: &str, number: u8) -> Self {
        let phone = house.enroll(name, From::App("phone", "Phone")).await;
        let find = "SELECT principal_id FROM reader_account WHERE username=?";
        let id: String = house.db.query_row(find, [name], |row| row.get(0)).unwrap();
        let tv = format!("{name:t<43}");
        let paired = "INSERT INTO display_device(id,principal_id,name,verifier,expires_at,last_active_at)
             VALUES(?,?,'Den',?,9999999999,5)";
        let device = format!("6f1c0000-0000-4000-8000-00000000000{number}");
        house
            .db
            .execute(paired, params![device, id, verifier(&tv).as_slice()])
            .unwrap();
        Self {
            id,
            phone,
            tv: format!("wordperch-display={tv}"),
        }
    }

    fn doors(&self) -> [(&'static str, &str); 2] {
        [("me/fonts", &self.phone), ("display/me/fonts", &self.tv)]
    }
}

fn both(families: &[&str]) -> [Vec<String>; 2] {
    let families: Vec<String> = families.iter().map(|&family| family.to_owned()).collect();
    [families.clone(), families]
}

#[tokio::test]
async fn a_font_opens_for_its_reader_and_their_tv_and_for_no_one_else() {
    let two = Two::readers().await;
    let font = two.adds(&two.ada, HAN).await;
    assert_eq!(two.listed(&two.ada).await, both(&["WordPerch Test Han"]));
    for reply in two.fetches(&two.ada, &font).await {
        assert_eq!((reply.status, reply.private), (200, true));
        assert_eq!(reply.bytes, HAN);
    }

    assert_eq!(two.listed(&two.bea).await, both(&[]));
    for reply in two.fetches(&two.bea, &font).await {
        assert_eq!(reply.status, NOT_FOUND);
        assert_eq!(reply.json()["code"], "font_not_found");
    }
    assert_eq!(two.renames(&two.bea, &font, "Mine now").await, NOT_FOUND);
    assert_eq!(two.removes(&two.bea, &font).await, NOT_FOUND);
    assert_eq!(two.listed(&two.ada).await, both(&["WordPerch Test Han"]));
    let owner = two
        .sends("GET", &format!("me/fonts/{font}"), &two.house.owner, Vec::new())
        .await;
    assert_eq!(owner.status, 401, "owning the server opens no reader's font");
}

#[tokio::test]
async fn the_same_font_added_by_two_readers_is_two_fonts() {
    let two = Two::readers().await;
    let (hers, theirs) = (two.adds(&two.ada, HAN).await, two.adds(&two.bea, HAN).await);
    assert_ne!(hers, theirs);
    assert_eq!(two.renames(&two.ada, &hers, "Box Han").await, 200);
    assert_eq!(two.listed(&two.bea).await, both(&["WordPerch Test Han"]));
    assert_eq!(two.removes(&two.ada, &hers).await, 204);
    assert_eq!(two.listed(&two.ada).await, both(&[]));
    let kept = two.fetches(&two.bea, &theirs).await;
    assert!(kept.iter().all(|reply| reply.status == 200));
}

#[tokio::test]
async fn fonts_stay_out_of_the_export_and_leave_with_the_profile() {
    let two = Two::readers().await;
    let font = two.adds(&two.ada, HAN).await;
    two.adds(&two.bea, SLOPED).await;
    assert_eq!(two.renames(&two.ada, &font, "Quokka Box").await, 200);
    let export = two.sends("GET", "me/export", &two.ada.phone, Vec::new()).await;
    assert_eq!(export.status, 200);
    let files = zip::read(&export.bytes).unwrap();
    assert!(files.iter().any(|(name, _)| name == "wordperch.json"));
    for (name, data) in &files {
        assert!(
            !data.windows(HAN.len()).any(|part| part == HAN),
            "{name} holds the font"
        );
        let text = String::from_utf8_lossy(data);
        for trace in ["Quokka Box", "reader_font", &font] {
            assert!(!text.contains(trace), "{name} names {trace}");
        }
    }

    let store = two.house.server.store().unwrap();
    store
        .write(|tx| <Tested as Services>::ReadingForget::delete_profile(tx, &two.ada.id))
        .unwrap();
    assert_eq!(two.house.count("SELECT count(*) FROM reader_font"), 1);
    let left = two.fetches(&two.bea, &font).await;
    assert!(left.iter().all(|reply| reply.status == NOT_FOUND));
}
