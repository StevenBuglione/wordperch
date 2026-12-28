use axum::body::Body;
use axum::extract::Request;
use axum::http::header;
use serde_json::{Value, json};
use wordperch_store::uuid;
use wordperch_testkit::book;
use wordperch_testkit::library::FakeKavita;
use wordperch_testkit::library::data::{OWNER, READER, Series};

use super::*;
use crate::api::browse::tests::linked::{bind, connect, sync};
use crate::api::signed_in::tests::{From, House, ORIGIN, Reply};

const TITLE: &str = "Riverside Tales";
const BOTH: [&str; 2] = ["ada", "bea"];
const SOON: Duration = Duration::from_secs(20);
const A_SLOW_LIBRARY: Duration = Duration::from_secs(3);
const FERRY: &str = "The ferry waits below the mill. ";
const LAMP: &str = "Someone put out the lamp.";

struct Household {
    house: House,
    kavita: FakeKavita,
    cookies: HashMap<&'static str, String>,
    book: String,
    edition: String,
}

fn text(more: &str) -> Vec<u8> {
    let about = format!("<dc:title>{TITLE}</dc:title><dc:creator>Jory Vale</dc:creator>");
    book::epub(&about, &format!("{more}{0}{LAMP} {0}", FERRY.repeat(30)))
}

fn tales(series: &mut [Series]) -> &mut Series {
    series.iter_mut().find(|s| s.name == TITLE).unwrap()
}

impl Household {
    async fn with_an_opened_book() -> Self {
        let mut house = House::new();
        let kavita = connect(&mut house);
        kavita.rearrange(|series| tales(series).books[0].content = text(""));
        let mut cookies = HashMap::new();
        for (name, theirs) in BOTH.into_iter().zip([&OWNER, &READER]) {
            cookies.insert(name, house.enroll(name, From::App("phone", "Phone")).await);
            bind(&house, &person(&house, name), theirs);
        }
        let both: Vec<&str> = BOTH.iter().map(|name| cookies[name].as_str()).collect();
        sync(&house, &both).await;
        let listed = house.call("GET", "books", &cookies["ada"], Value::Null).await;
        let books = listed.body["books"].as_array().unwrap();
        let book = books.iter().find(|b| b["title"] == TITLE).unwrap()["id"]
            .as_str()
            .unwrap();
        let book = book.to_owned();
        let mut home = Self {
            house,
            kavita,
            cookies,
            book,
            edition: String::new(),
        };
        home.edition = home.opens("ada").await;
        home
    }

    async fn asks(&self, who: &str) -> Reply {
        let path = format!("books/{}/prepare", self.book);
        let asked = self.house.call("POST", &path, &self.cookies[who], json!({}));
        tokio::time::timeout(SOON, asked).await.unwrap()
    }

    async fn opens(&self, who: &str) -> String {
        let opened = self.asks(who).await;
        assert_eq!(opened.status, 200, "{}", opened.body);
        opened.body["editionId"].as_str().unwrap().to_owned()
    }

    async fn is_refused(&self, who: &str, code: &str) {
        let answer = self.asks(who).await;
        assert_eq!(answer.body["code"], code, "{} {}", answer.status, answer.body);
    }

    async fn reads(&self, path: &str) -> Value {
        let reply = self.house.call("GET", path, &self.cookies["ada"], Value::Null).await;
        assert!([200, 204].contains(&reply.status), "{path}: {}", reply.body);
        reply.body
    }

    fn known(&self) -> &Known {
        &self.house.server.prepare.known
    }

    fn an_hour_passes(&self) {
        for known in lock(&self.known().copies).values_mut() {
            known.at -= LATELY_SECONDS;
        }
        lock(&self.known().checks).clear();
    }

    fn remembers(&self, who: &str) -> Option<bool> {
        let key = (person(&self.house, who), self.book.clone());
        lock(&self.known().copies).get(&key).map(Verified::lately)
    }

    async fn until(&self, who: &str, remembered: Option<bool>) {
        let waiting = async {
            while self.remembers(who) != remembered {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        };
        tokio::time::timeout(SOON, waiting).await.unwrap();
    }

    fn replaces_the_file(&self, scanned: bool) {
        self.kavita.rearrange(|series| {
            let tales = tales(series);
            tales.books[0].content = text("A new page stands at the front of the book. ");
            if scanned {
                tales.revision = "r2";
            }
        });
    }

    async fn leaves_a_place_and_a_note(&self, edition: &str) {
        let words: String = self
            .house
            .db
            .query_row(
                "SELECT text FROM reading_resource WHERE edition_id=? AND href='one.xhtml'",
                [edition],
                |row| row.get(0),
            )
            .unwrap();
        let start = words.find(LAMP).unwrap();
        let place = Request::builder()
            .method("PUT")
            .uri(format!("/api/v2/editions/{edition}/progress"))
            .header(header::ORIGIN, ORIGIN)
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::COOKIE, &self.cookies["ada"])
            .header("WordPerch-Reader", person(&self.house, "ada"))
            .header("Idempotency-Key", uuid().unwrap())
            .header(header::IF_NONE_MATCH, "*")
            .body(Body::from(json!({ "href": "one.xhtml", "offset": start }).to_string()))
            .unwrap();
        let place = self.house.send(place).await;
        assert_eq!(place.status, 200, "{}", place.body);
        let note = json!({
            "id": uuid().unwrap(), "href": "one.xhtml", "quote": LAMP,
            "start": start, "end": start + LAMP.len(), "body": "Who is aboard?",
        });
        let path = format!("books/{}/notes", self.book);
        let note = self.house.call("POST", &path, &self.cookies["ada"], note).await;
        assert!(note.status < 300, "{} {}", note.status, note.body);
    }

    async fn place_and_notes(&self, edition: &str) -> Value {
        let mut place = self.reads(&format!("editions/{edition}/progress")).await;
        let mut notes = self.reads(&format!("books/{}/notes", self.book)).await;
        for moving in ["id", "editionId", "createdAt", "updatedAt", "savedAt", "at", "bookId"] {
            if let Some(place) = place.as_object_mut() {
                place.remove(moving);
            }
            for note in notes["notes"].as_array_mut().unwrap() {
                note.as_object_mut().unwrap().remove(moving);
            }
        }
        json!({ "place": place, "notes": notes["notes"] })
    }
}

fn person(house: &House, name: &str) -> String {
    house
        .db
        .query_row(
            "SELECT principal_id FROM reader_account WHERE username=?",
            [name],
            |row| row.get(0),
        )
        .unwrap()
}

#[tokio::test]
async fn an_hour_later_a_book_opens_before_the_library_has_sent_its_file_again() {
    let home = Household::with_an_opened_book().await;
    let edition = home.edition.clone();
    home.an_hour_passes();
    let (asked, sent) = (home.kavita.downloads_asked(), home.kavita.book_bytes_sent());
    home.kavita.delay_downloads(A_SLOW_LIBRARY);

    assert_eq!(home.opens("ada").await, edition);
    assert_eq!(home.kavita.book_bytes_sent(), sent, "nobody waited for the file");
    home.until("ada", Some(true)).await;
    assert_eq!(home.kavita.downloads_asked(), asked + 1, "and it was checked behind");

    assert_eq!(home.opens("ada").await, edition);
    assert_eq!(home.kavita.downloads_asked(), asked + 1, "just checked");
}

#[tokio::test]
async fn a_replaced_file_the_library_has_scanned_opens_at_once() {
    let home = Household::with_an_opened_book().await;
    let old = home.edition.clone();
    home.replaces_the_file(true);
    let both: Vec<&str> = BOTH.iter().map(|name| home.cookies[name].as_str()).collect();
    sync(&home.house, &both).await;
    home.an_hour_passes();
    assert_ne!(home.opens("ada").await, old);
}

async fn a_file_is_replaced(an_hour_later: bool) -> Value {
    let home = Household::with_an_opened_book().await;
    let old = home.edition.clone();
    home.leaves_a_place_and_a_note(&old).await;
    if an_hour_later {
        home.an_hour_passes();
    }
    home.replaces_the_file(false);
    assert_eq!(home.opens("ada").await, old, "nobody knows yet");
    home.until("ada", None).await;

    let opened = home.asks("ada").await;
    assert_eq!(opened.status, 200, "{}", opened.body);
    let new = opened.body["editionId"].as_str().unwrap();
    assert_ne!(new, old);
    let mut left = home.place_and_notes(new).await;
    left["placeNotice"] = opened.body["placeNotice"].clone();
    left["placeElsewhere"] = json!(opened.body["placeElsewhere"].is_object());
    left
}

#[tokio::test]
async fn places_and_notes_on_the_old_text_move_to_a_replaced_file_as_they_do_within_the_hour() {
    let within = a_file_is_replaced(false).await;
    assert_eq!(within["notes"][0]["body"], "Who is aboard?", "{within}");
    assert_eq!(within["notes"][0]["quote"], LAMP, "{within}");
    assert_eq!(within["place"]["href"], "one.xhtml", "{within}");
    assert_eq!(a_file_is_replaced(true).await, within);
}

#[tokio::test]
async fn a_book_taken_away_never_opens_from_the_kept_file() {
    let home = Household::with_an_opened_book().await;
    home.an_hour_passes();
    home.kavita.rearrange(|series| series.retain(|s| s.name != TITLE));
    home.is_refused("ada", "book_not_found").await;
    home.is_refused("ada", "book_not_found").await;
    let Household {
        house, cookies, book, ..
    } = home;
    let path = format!("books/{book}/prepare");
    let away = house.call("POST", &path, &cookies["ada"], json!({})).await;
    assert_ne!(away.status, 200, "nor while the library is away: {}", away.body);
}

#[tokio::test]
async fn a_download_refused_behind_an_opening_refuses_the_next_one() {
    for (status, code) in [(403, "download_denied"), (404, "book_not_found")] {
        let home = Household::with_an_opened_book().await;
        home.an_hour_passes();
        home.kavita.answer_downloads(status);
        home.kavita.delay_downloads(Duration::from_millis(400));
        home.opens("ada").await;
        assert_eq!(home.remembers("ada"), Some(false), "the answer is still on its way");
        home.is_refused("ada", code).await;
        let Household {
            house, cookies, book, ..
        } = home;
        let path = format!("books/{book}/prepare");
        let away = house.call("POST", &path, &cookies["ada"], json!({})).await;
        assert_ne!(away.status, 200, "nor while the library is away: {}", away.body);
    }
}

#[tokio::test]
async fn two_readers_in_turn_each_open_the_kept_file_and_never_fetch_it_twice_at_once() {
    let home = Household::with_an_opened_book().await;
    let edition = home.opens("bea").await;
    let asked = home.kavita.downloads_asked();
    for who in ["ada", "bea", "ada", "bea"] {
        assert_eq!(home.opens(who).await, edition);
    }
    for who in BOTH {
        home.until(who, Some(true)).await;
    }
    assert!(home.kavita.downloads_asked() <= asked + 1, "one check for all of these");

    home.an_hour_passes();
    let asked = home.kavita.downloads_asked();
    home.kavita.delay_downloads(Duration::from_millis(300));
    let (ada, bea) = tokio::join!(home.opens("ada"), home.opens("bea"));
    assert_eq!([&ada, &bea], [&edition, &edition]);
    for who in BOTH {
        home.until(who, Some(true)).await;
    }
    assert_eq!(home.kavita.downloads_asked(), asked + 2);
    assert_eq!(home.kavita.most_downloads_at_once(), 1);
}

#[tokio::test]
async fn a_refusal_for_one_reader_leaves_the_other_alone() {
    let home = Household::with_an_opened_book().await;
    let edition = home.opens("bea").await;
    home.known().refused(&asking(&home, "ada").await, &home.book);
    assert_eq!((home.remembers("ada"), home.remembers("bea")), (None, Some(true)));
    assert_eq!(home.opens("bea").await, edition);
}

async fn asking(home: &Household, who: &str) -> Reader {
    let token = home.cookies[who].split_once('=').unwrap().1.to_owned();
    crate::api::catalog::reader(&home.house.server, Some(token.into()), false)
        .await
        .ok()
        .unwrap()
}

#[tokio::test]
async fn a_library_that_is_away_leaves_the_kept_file_open_and_is_asked_again() {
    let home = Household::with_an_opened_book().await;
    let edition = home.edition.clone();
    home.an_hour_passes();
    let asked = home.kavita.downloads_asked();
    home.kavita.answer_downloads(503);
    for more in 1..=2 {
        assert_eq!(home.opens("ada").await, edition);
        let turn = format!("{}\n{}", person(&home.house, "ada"), home.book);
        drop(home.known().openings.take(&turn).await);
        assert_eq!(home.remembers("ada"), Some(false), "still to be checked");
        assert_eq!(home.kavita.downloads_asked(), asked + more);
    }
    let Household {
        house, cookies, book, ..
    } = home;
    let away = house
        .call("POST", &format!("books/{book}/prepare"), &cookies["ada"], json!({}))
        .await;
    assert_eq!(
        (away.status, away.body["editionId"].as_str()),
        (200, Some(edition.as_str()))
    );
}
