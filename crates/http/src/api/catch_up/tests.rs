use axum::body::Body;
use axum::http::{Method, Request, header};
use rusqlite::params;
use serde_json::{Value, json};
use wordperch_core::utf16;
use wordperch_intelligence_api::returning::{Made, ReturningCalls as _, Whose};
use wordperch_intelligence_api::rules::numbers::Numbers;
use wordperch_intelligence_api::rules::returning::{Line, Page, Spot, Told, material};
use wordperch_intelligence_api::voice::Place;

use super::super::ai::space::tests::script::Step;
use super::super::ai::space::tests::world::{ANN, BOB, BOOK, ORIGIN, World, cookie_of, first_text};
use super::super::browse::tests::linked::Linked;
use super::{route, serve};
use crate::{Ports, Tested};

mod planted;
mod tv;

const TITLE: &str = "The Lantern";
const RANG: &str = "Jory Vale rang the ferry bell 9 times";
const WALKED: &str = "Mara walked past the stones";

type Asks = <Tested as crate::Services>::AiReturning;

fn returned() -> World {
    let world = World::new();
    world.titled(
        "e1",
        &[("one", "Chapter 1"), ("two", "Chapter 2"), ("three", "Chapter 3")],
    );
    let whole = i32::try_from(first_text()[0].1.len()).unwrap();
    world.read(ANN, "e1", "one", whole);
    world.read(ANN, "e1", "two", 900);
    world
}

const fn whose() -> Whose<'static> {
    Whose {
        reader: ANN,
        book: BOOK,
        edition: "e1",
    }
}

fn made() -> Made {
    let spot = Spot {
        chapter: 1,
        href: "one".into(),
        start: 0,
        end: 20,
    };
    let now = Line {
        text: "Mara walks.".into(),
        from: vec![spot],
    };
    Made {
        place: Place {
            href: "two".into(),
            offset: 900,
        },
        model: "small".into(),
        page: Page {
            told: Told {
                short: Some(now.clone()),
                now,
                open: Vec::new(),
                present: Vec::new(),
                ideas: false,
                path: Vec::new(),
            },
            ask: None,
        },
    }
}

impl World {
    async fn caught_up(&self, reader: &str, body: Option<Value>) -> (u16, Vec<Value>) {
        let cookie = format!("wordperch-reader={}", cookie_of(reader));
        self.caught_up_as("", &cookie, body).await
    }

    async fn caught_up_as(&self, prefix: &str, cookie: &str, body: Option<Value>) -> (u16, Vec<Value>) {
        self.called(&format!("{prefix}books/{BOOK}/catch-up"), cookie, body)
            .await
    }

    async fn called(&self, local: &str, cookie: &str, body: Option<Value>) -> (u16, Vec<Value>) {
        let method = if body.is_some() { Method::POST } else { Method::GET };
        let request = Request::builder()
            .method(method.clone())
            .uri(format!("/api/v2/{local}"))
            .header(header::COOKIE, cookie)
            .header(header::ORIGIN, ORIGIN)
            .header(header::CONTENT_TYPE, "application/json")
            .body(body.map_or_else(Body::empty, |body| Body::from(body.to_string())))
            .unwrap();
        let reply = Box::pin(serve(&self.api, request, route(&method, local).unwrap()))
            .await
            .unwrap();
        let status = reply.status().as_u16();
        let bytes = axum::body::to_bytes(reply.into_body(), usize::MAX).await.unwrap();
        let lines = bytes.split(|&byte| byte == b'\n').filter(|line| !line.is_empty());
        (
            status,
            lines.map(|line| serde_json::from_slice(line).unwrap()).collect(),
        )
    }

    async fn shown(&self) -> Value {
        let (status, lines) = self.caught_up(ANN, None).await;
        assert_eq!((status, lines.len()), (200, 1), "{lines:?}");
        lines[0].clone()
    }

    async fn asks(&self) -> Vec<Value> {
        let operation = wordperch_store::uuid().unwrap();
        let (status, lines) = self.caught_up(ANN, Some(json!({"operationId": operation}))).await;
        assert_eq!(status, 200, "{lines:?}");
        lines
    }

    fn will(&self, steps: Vec<Step>) {
        self.script.steps.lock().unwrap().extend(steps);
    }

    fn line(&self, text: &str, quote: &str) -> Value {
        let seen = Asks::seen::<Ports<Tested>>(&self.db, whose()).unwrap();
        let given = material(&seen.limit, &Numbers::default(), TITLE).unwrap();
        let at = given
            .passages
            .iter()
            .position(|one| utf16::from_units(&one.text).contains(quote));
        json!({"text": text, "passages": [at.unwrap() + 1], "quote": quote})
    }

    fn answer(&self) -> Value {
        json!({
            "ideas": false,
            "now": self.line("Jory Vale rings the ferry bell, and Mara is on her way.", RANG),
            "short": self.line("Jory Vale rings the ferry bell.", RANG),
            "open": [self.line("Will Corvane take the lantern?", WALKED)],
            "present": [],
            "path": [self.line("Mara walks past the stones", WALKED)],
            "ask": {"text": "", "points": []},
        })
    }

    fn kept(&self) -> i64 {
        self.count("SELECT count(*) FROM reader_catch_up")
    }

    fn keeps(&self) -> bool {
        Asks::keep::<Ports<Tested>>(&self.db, whose(), &made(), 7)
            .unwrap()
            .is_some()
    }
}

#[tokio::test]
async fn a_catch_up_is_asked_for_once_and_kept() {
    let world = returned();
    let before = world.shown().await;
    assert_eq!(
        (before["state"].as_str(), &before["told"]),
        (Some("unasked"), &Value::Null)
    );
    let last = before["plain"]["lastLines"]["quote"].as_str().unwrap();
    assert!(last.ends_with("times.") && last.contains("Gate"), "{last}");
    assert_eq!(before["place"], json!({"href": "two", "offset": 900, "chapter": 2}));
    assert_eq!(world.requests(), 0, "looking asks nothing");
    world.will(vec![Step::Fill(world.answer())]);
    let lines = world.asks().await;
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert_eq!(lines[0]["state"], "making");
    assert_eq!(lines[0]["plain"], before["plain"], "the page without AI comes at once");
    assert_eq!(lines[1]["state"], "ready", "{lines:?}");
    let told = &lines[1]["told"];
    assert_eq!(told["now"]["from"][0]["quote"], RANG);
    assert_eq!(told["path"][0]["from"][0]["chapter"], 1);
    assert_eq!(told["open"], json!([]), "Corvane hasn't been met");
    let asked = world.script.asked.lock().unwrap()[0].whole.clone();
    assert!(asked.contains(WALKED) && !asked.contains("Corvane"), "{asked}");
    let after = world.shown().await;
    assert_eq!((after["state"].as_str(), &after["told"]), (Some("ready"), told));
    let again = world.asks().await;
    assert_eq!((again.len(), &again[0]["told"]), (1, told));
    assert_eq!((world.requests(), world.kept()), (1, 1));
    let activity = world.get(ANN, "me/ai/tasks").await.to_string();
    assert_eq!(activity.matches("Catch up on").count(), 1, "{activity}");
    let raw: String = world
        .db
        .query_row("SELECT told FROM reader_catch_up", [], |r| r.get(0))
        .unwrap();
    assert!(
        !raw.contains("quote") && !raw.contains(RANG),
        "the book's words aren't copied: {raw}"
    );
}

async fn numbered(titles: [&str; 3], (first, second): (i64, i64), named: &Value) -> String {
    let world = returned();
    let hrefs = ["one", "two", "three"];
    world.titled("e1", &std::array::from_fn::<_, 3, _>(|at| (hrefs[at], titles[at])));
    world.will(vec![Step::Fill(world.answer())]);
    let made = world.asks().await.remove(1);
    for page in [&made, &world.shown().await] {
        assert_eq!(page["place"]["chapter"].as_i64().unwrap_or(0), second);
        assert_eq!(page["plain"]["lastLines"]["chapter"], second);
        assert_eq!(page["lastLinesTitle"], titles[1]);
        assert_eq!(page["told"]["now"]["from"][0]["chapter"], second);
        assert_eq!(page["told"]["path"][0]["from"][0]["chapter"], first);
        assert_eq!(page["plain"]["chapters"], *named);
    }
    world.script.asked.lock().unwrap()[0].whole.clone()
}

#[tokio::test]
async fn the_page_and_the_ai_use_the_printed_chapters_or_none() {
    let printed = ["Chapter XX: The Stones", "Chapter XXI", "Chapter XXII"];
    let stones = json!([{"number": 20, "title": "The Stones"}]);
    let asked = numbered(printed, (20, 21), &stones).await;
    assert!(asked.contains("(chapter 21)"), "{asked}");
    let asked = numbered(["The Stones", "The Bell", "The Secret"], (0, 0), &json!([])).await;
    assert!(!asked.contains("(chapter "), "{asked}");
}

#[tokio::test]
async fn two_devices_that_ask_at_once_share_one_answer() {
    let world = returned();
    world.will(vec![Step::Fill(world.answer())]);
    let (first, second) = tokio::join!(world.asks(), world.asks());
    let told = |lines: &[Value]| lines.last().unwrap()["told"].clone();
    assert_eq!(told(&first)["now"]["from"][0]["quote"], RANG);
    assert_eq!(told(&first), told(&second));
    assert_eq!(world.requests(), 1);
}

#[tokio::test]
async fn a_skipped_chapter_is_never_told_and_no_ai_is_asked() {
    let world = returned();
    world.read(ANN, "e1", "three", 300);
    world
        .db
        .execute("DELETE FROM confirmed_reading_range WHERE href='two'", [])
        .unwrap();
    for lines in [vec![world.shown().await], world.asks().await] {
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0]["state"], "none");
        let page = lines[0]["plain"].to_string();
        assert!(!page.contains("Jory") && !page.contains("Corvane"), "{page}");
    }
    assert_eq!(world.requests(), 0);
}

#[tokio::test]
async fn an_answer_that_cannot_be_used_is_not_kept_or_asked_for_again() {
    let world = returned();
    let mut wrong = world.answer();
    wrong["now"]["quote"] = "Jory Vale sold the ferry bell".into();
    for nonsense in [wrong, json!({"now": 3}), json!([])] {
        world.will(vec![Step::Fill(nonsense)]);
        let operation = wordperch_store::uuid().unwrap();
        let sent = world.requests();
        let (_, lines) = world.caught_up(ANN, Some(json!({"operationId": operation}))).await;
        assert_eq!(lines[0]["state"], "making");
        assert_eq!(
            (lines[1]["state"].as_str(), &lines[1]["told"]),
            (Some("failed"), &Value::Null)
        );
        assert!(lines[1]["plain"]["lastLines"].is_object());
        let (_, lines) = world.caught_up(ANN, Some(json!({"operationId": operation}))).await;
        assert_eq!((lines.len(), lines[0]["state"].as_str()), (1, Some("failed")));
        assert_eq!((world.requests(), world.kept()), (sent + 1, 0));
    }
}

#[tokio::test]
async fn a_book_made_private_gets_no_ai_and_what_was_written_is_dropped() {
    let world = returned();
    world.will(vec![Step::Private(BOOK), Step::Fill(world.answer())]);
    let lines = world.asks().await;
    assert_eq!(
        (lines[1]["state"].as_str(), &lines[1]["told"]),
        (Some("failed"), &Value::Null)
    );
    assert_eq!((world.requests(), world.kept()), (1, 0));
    assert_eq!(world.shown().await["state"], "none");
    assert_eq!(world.asks().await[0]["state"], "none");
    assert_eq!(world.requests(), 1);
}

#[tokio::test]
async fn a_reader_who_goes_back_loses_the_later_answer() {
    let world = returned();
    assert!(world.keeps());
    world.read(ANN, "e1", "two", 1_100);
    assert_eq!(world.shown().await["state"], "ready", "a page on, it still fits");
    world.read(ANN, "e1", "two", 1_101);
    assert_eq!(
        (world.shown().await["state"].as_str(), world.kept()),
        (Some("unasked"), 1)
    );
    world.open_at(ANN, "e1", "one", 400);
    let page = world.shown().await;
    assert_eq!((page["state"].as_str(), world.kept()), (Some("unasked"), 0));
    assert!(!page.to_string().contains("Gate"), "{page}");
}

#[tokio::test]
async fn an_answer_outlives_reading_on_but_not_going_back() {
    let world = returned();
    world.read(ANN, "e1", "two", 2_500);
    assert!(world.keeps(), "the reader read on while it was written");
    world.open_at(ANN, "e1", "two", 899);
    assert!(!world.keeps());
    world.open_at(ANN, "e1", "two", 900);
    world
        .db
        .execute("DELETE FROM confirmed_reading_range WHERE href='one'", [])
        .unwrap();
    assert!(!world.keeps(), "its passages must be read");
}

#[tokio::test]
async fn a_finished_book_needs_no_catching_up() {
    let world = returned();
    assert!(world.keeps());
    let finished = "INSERT INTO reader_finish_event(principal_id, book_id, at, source) VALUES(?,?,5,'mark')";
    world.db.execute(finished, [ANN, BOOK]).unwrap();
    let page = world.shown().await;
    assert_eq!(
        (page["again"].as_bool(), page["state"].as_str()),
        (Some(true), Some("none"))
    );
    assert_eq!(page["plain"], json!({"highlights": [], "notes": [], "chapters": []}));
    assert_eq!((world.asks().await.len(), world.requests()), (1, 0));
}

#[tokio::test]
async fn the_last_reading_is_never_later_than_now() {
    let world = returned();
    assert_eq!(world.shown().await["lastReadAt"], Value::Null, "nothing says when");
    world
        .db
        .execute("UPDATE reading_checkpoint SET saved_at=5", [])
        .unwrap();
    assert_eq!(world.shown().await["lastReadAt"], 5, "when the place was saved");
    let hour = wordperch_store::now() / 3600;
    let spent = "INSERT INTO reader_reading_time VALUES(?,?,?,?,10)";
    for (at, millis) in [(hour - 1_000, 600_000), (hour, 240_000)] {
        world.db.execute(spent, params![ANN, BOOK, at, millis]).unwrap();
    }
    let page = world.shown().await;
    let last = page["lastReadAt"].as_i64().unwrap();
    assert!((hour * 3600..=wordperch_store::now()).contains(&last), "{last}");
    assert_eq!(page["minutesRead"], 14);
}

#[tokio::test]
async fn another_reader_sees_only_their_own_catch_up() {
    let world = returned();
    assert!(world.keeps());
    let (status, lines) = world.caught_up(BOB, None).await;
    assert_eq!((status, lines[0]["state"].as_str()), (200, Some("none")));
    assert_eq!(lines[0]["told"], Value::Null);
    let (status, _) = world.caught_up(ANN, Some(json!({"operationId": "again"}))).await;
    assert_eq!(status, 422);
}

#[tokio::test]
async fn a_tv_catches_up_only_its_own_reader_and_only_with_its_own_sign_in() {
    let world = returned();
    assert!(world.keeps());
    let tv = |reader: &str| {
        let cookie = if reader == ANN { "C" } else { "D" }.repeat(43);
        let verifier = wordperch_crypto::tokens::verifier(&cookie);
        world
            .db
            .execute(
                "INSERT INTO display_device(id,principal_id,name,verifier,expires_at) VALUES(?,?,'Den',?,9999999999)",
                params![format!("tv-{reader}"), reader, verifier.as_slice()],
            )
            .unwrap();
        format!("wordperch-display={cookie}")
    };
    let (den, other) = (tv(ANN), tv(BOB));
    let (status, lines) = world.caught_up_as("display/", &den, None).await;
    assert_eq!((status, lines[0]["state"].as_str()), (200, Some("ready")));
    let (_, lines) = world.caught_up_as("display/", &other, None).await;
    assert_eq!(lines[0]["told"], Value::Null, "another reader's TV");
    let phone = format!("wordperch-reader={}", cookie_of(ANN));
    let asked = Some(json!({"operationId": wordperch_store::uuid().unwrap()}));
    for (prefix, cookie) in [("display/", &phone), ("", &den)] {
        assert_eq!(world.caught_up_as(prefix, cookie, None).await.0, 401, "{prefix}");
        assert_eq!(
            world.caught_up_as(prefix, cookie, asked.clone()).await.0,
            401,
            "{prefix}"
        );
    }
    assert_eq!(world.requests(), 0);
}

#[tokio::test]
async fn home_says_where_the_reader_stopped() {
    let ada = Linked::new().await;
    let db = &ada.house.db;
    let home = async || ada.house.call("GET", "home", &ada.cookie, Value::Null).await.body;
    let books = home().await["books"].clone();
    let book = books
        .as_array()
        .unwrap()
        .iter()
        .find(|book| book["title"] == TITLE)
        .unwrap()["id"]
        .clone();
    let book = book.as_str().unwrap();
    let reader: String = db
        .query_row("SELECT principal_id FROM reader_account", [], |row| row.get(0))
        .unwrap();
    for (sql, values) in [
        (
            "INSERT INTO reading_edition(id,series_id,source_sha256,text_version) VALUES('e1',?,'s','v')",
            vec![book],
        ),
        ("INSERT INTO reading_resource VALUES('e1','two',?,'x')", vec![RANG]),
        ("INSERT INTO reading_block VALUES('e1','two','two',0,0,20,'x')", vec![]),
        (
            "INSERT INTO reading_checkpoint(principal_id,edition_id,href,utf16_offset,revision,saved_at) VALUES(?,'e1','two',20,1,5)",
            vec![&reader],
        ),
    ] {
        db.execute(sql, rusqlite::params_from_iter(values)).unwrap();
    }
    let before = home().await["featured"].clone();
    assert_eq!(before["id"], book, "{before}");
    let stopped = &before["returning"]["stopped"];
    assert_eq!((&stopped["href"], &stopped["offset"]), (&json!("two"), &json!(20)));
    assert_eq!(before["returning"]["lastReadAt"], 5);
    assert_eq!(before["returning"]["again"], json!(false));
    assert_eq!(before["returning"]["sentence"], Value::Null);
    let page = async || {
        let path = format!("books/{book}/catch-up");
        ada.house.call("GET", &path, &ada.cookie, Value::Null).await.body
    };
    assert_eq!(page().await["again"], json!(false));
    db.execute(
        "INSERT INTO confirmed_reading_range VALUES(?,'e1','two',0,20)",
        [&reader],
    )
    .unwrap();
    let whole = home().await["featured"].clone();
    assert_eq!(whole["id"], book, "{whole}");
    assert_eq!(whole["returning"]["again"], json!(true), "read whole, never finished");
    assert_eq!(page().await["again"], json!(true));
}

#[tokio::test]
async fn the_sentence_on_home_is_only_for_the_place_it_was_written_for() {
    let world = returned();
    let sentence = || Asks::sentence::<Ports<Tested>>(&world.db, whose()).unwrap();
    assert_eq!(sentence(), None);
    assert!(world.keeps());
    assert_eq!(sentence().as_deref(), Some("Mara walks."));
    world.read(ANN, "e1", "two", 1_101);
    assert_eq!(sentence(), None);
    assert_eq!(world.requests(), 0);
}

#[tokio::test]
async fn the_question_is_kept_beside_the_page_and_never_shown_with_it() {
    let world = returned();
    let mut answer = world.answer();
    answer["ask"] = json!({
        "text": "Why does the bell matter to Mara?",
        "points": [world.line("Jory Vale rings it", RANG), world.line("Mara is on her way", WALKED)],
    });
    world.will(vec![Step::Fill(answer)]);
    let lines = world.asks().await;
    assert_eq!(lines[1]["state"], "ready");
    let shown = world.shown().await;
    assert_eq!(shown["told"], lines[1]["told"]);
    assert!(!format!("{lines:?}{shown}").contains("matter to Mara"));
    let seen = Asks::seen::<Ports<Tested>>(&world.db, whose()).unwrap();
    let ask = seen.ask.unwrap();
    assert_eq!(
        (ask.text.as_str(), ask.points.len()),
        ("Why does the bell matter to Mara?", 2)
    );
    assert_eq!(ask.points[0].from[0].quote, RANG);
}
