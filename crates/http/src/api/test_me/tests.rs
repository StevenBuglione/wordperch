use axum::body::Body;
use axum::http::{Method, Request, header};
use rusqlite::params;
use serde_json::{Value, json};
use wordperch_contract::types::{TestJudged, TestRound};
use wordperch_core::reading::units;
use wordperch_crypto::tokens::verifier;
use wordperch_intelligence_api::preferences::Preferences;
use wordperch_intelligence_api::rules::scope::paragraphs;
use wordperch_store::now;

use super::super::ai::space::tests::world::{ANN, BOB, BOOK, World, cookie_of, lines};
use super::{route, serve};

const HREFS: [&str; 5] = ["one", "two", "three", "four", "five"];
const LEDGER: &str = "work-ledger";
const AT: i32 = 1_000;

fn tale() -> [(&'static str, String); 5] {
    let weather = lines(
        "Day #: rain fell on the valley, and no one could remember a longer autumn.",
        12,
    );
    let talk = "“You will never see that ferry again, I think,” said Nora.\n\n\
“I shall see it before the week is out!” cried Tomas.\n\n\
“Then somebody had better mend the rope tonight,” Edda said.\n\n\
“Nobody has asked me about the rope at all,” said Nora.\n\n\
“We are asking you about the rope this minute,” Tomas said.\n\n\
“Hush, both of you, and listen to the river,” said Edda.\n\n";
    let with =
        |scene: &str| format!("{weather}\n\n{scene}\n\nThe lamps along the quay went out one by one that night.\n\n");
    [
        (
            "one",
            with("Nora carried the brass lantern up to the mill at Harrowgate before supper."),
        ),
        ("two", with(talk)),
        (
            "three",
            with("Tomas found the broken oar under the bridge at Pellworth and hid it."),
        ),
        (
            "four",
            with("Edda told the magistrate everything she knew about the missing ferry."),
        ),
        (
            "five",
            with("Nora married the magistrate in the end, and Tomas drowned at Harrowgate."),
        ),
    ]
}

const WHY: &str = "Why do they need the ferry?";

fn told() -> Value {
    let line = |text: &str, chapter: i32, href: &str, start: i32| json!({"text": text, "from": [{"chapter": chapter, "href": href, "start": start, "end": start + 20}]});
    json!({
        "now": line("Edda knows about the ferry.", 3, "three", 0),
        "open": [], "present": [], "ideas": false,
        "path": [
            line("Nora brings the lantern.", 1, "one", 0),
            line("They argue about the ferry.", 2, "two", 0),
            line("Tomas hides the oar.", 3, "three", 0),
        ],
        "ask": {"text": WHY, "points": [
            line("The rope is broken", 2, "two", 0),
            line("Nobody asked Nora", 3, "three", 0),
        ]},
    })
}

impl World {
    fn put(&self, edition: &str, book: &str) {
        let old = ["reading_block", "reading_resource"].map(|table| format!("DELETE FROM {table} WHERE edition_id=?"));
        for sql in old
            .iter()
            .map(String::as_str)
            .chain(["DELETE FROM reading_edition WHERE id=?"])
        {
            self.db.execute(sql, [edition]).unwrap();
        }
        self.edition(edition, book, &tale());
        self.db
            .execute("DELETE FROM reading_block WHERE edition_id=?", [edition])
            .unwrap();
        for (spine, (href, text)) in tale().iter().enumerate() {
            let spine = i64::try_from(spine).unwrap();
            for (at, (start, end)) in paragraphs(&units(text)).into_iter().enumerate() {
                self.db
                    .execute(
                        "INSERT INTO reading_block VALUES(?,?,?,?,?,?,'x')",
                        params![edition, format!("{href}-{at}"), href, spine, start, end],
                    )
                    .unwrap();
            }
        }
    }

    fn tell(&self) {
        self.put("e1", BOOK);
        let titles = ["Chapter 1", "Chapter 2", "Chapter 3", "Chapter 4", "Chapter 5"];
        self.titled("e1", &std::array::from_fn::<_, 5, _>(|at| (HREFS[at], titles[at])));
        for (href, text) in tale().iter().take(3) {
            self.read(ANN, "e1", href, i32::try_from(text.encode_utf16().count()).unwrap());
        }
        self.read(ANN, "e1", "four", AT);
    }

    fn keep(&self) {
        let sql = "INSERT INTO reader_catch_up VALUES(?,'e1',?,'four',?,1,'small',7,?)";
        self.db
            .execute(sql, params![ANN, BOOK, AT, told().to_string()])
            .unwrap();
    }

    async fn tested(&self, local: &str, cookie: &str) -> (u16, Value) {
        let request = Request::builder()
            .uri(format!("/api/v2/{local}"))
            .header(header::COOKIE, cookie)
            .body(Body::empty())
            .unwrap();
        let reply = Box::pin(serve(&self.api, request, route(&Method::GET, local).unwrap()))
            .await
            .unwrap();
        let status = reply.status().as_u16();
        let bytes = axum::body::to_bytes(reply.into_body(), usize::MAX).await.unwrap();
        (status, serde_json::from_slice(&bytes).unwrap())
    }

    async fn phone(&self, reader: &str) -> Value {
        let cookie = format!("wordperch-reader={}", cookie_of(reader));
        let (status, round) = self.tested(&format!("books/{BOOK}/test-me"), &cookie).await;
        assert_eq!(status, 200, "{round}");
        serde_json::from_value::<TestRound>(round.clone()).unwrap();
        round
    }

    fn paired(&self, reader: &str) -> String {
        let token = if reader == ANN { "T" } else { "U" }.repeat(43);
        let sql =
            "INSERT INTO display_device(id,principal_id,name,verifier,expires_at,last_active_at) VALUES(?,?,?,?,?,5)";
        let id = wordperch_store::uuid().unwrap();
        self.db
            .execute(
                sql,
                params![id, reader, "Living room", verifier(&token).as_slice(), now() + 100],
            )
            .unwrap();
        format!("wordperch-display={token}")
    }
}

fn kinds(round: &Value) -> Vec<&str> {
    let questions = round["questions"].as_array().unwrap();
    questions.iter().map(|one| one["kind"].as_str().unwrap()).collect()
}

#[tokio::test]
async fn questions_come_from_what_was_read_and_ask_no_ai() {
    let world = World::new();
    world.tell();
    let round = world.phone(ANN).await;
    assert_eq!(kinds(&round), ["voice", "place", "words"]);
    assert_eq!(round, world.phone(ANN).await, "the same place asks the same");
    assert_eq!(round["chapters"].as_array().unwrap().len(), 4);
    let words = &round["questions"][2];
    assert_eq!((&words["chapter"], &words["judged"]), (&json!(3), &json!(true)));
    for question in round["questions"].as_array().unwrap() {
        let from = &question["from"];
        assert_ne!(from["href"], "five");
        assert!(from["href"] != "four" || from["end"].as_i64().unwrap() <= i64::from(AT));
        let text = &tale().into_iter().find(|(href, _)| from["href"] == *href).unwrap().1;
        let units: Vec<u16> = text.encode_utf16().collect();
        let at = |key: &str| usize::try_from(from[key].as_i64().unwrap()).unwrap();
        let quote = String::from_utf16(&units[at("start")..at("end")]).unwrap();
        assert_eq!(from["quote"], quote, "the passage is where it says");
    }
    let said = round.to_string();
    assert!(
        !said.contains("married") && !said.contains("drowned"),
        "past the place: {said}"
    );
    assert_eq!(world.requests(), 0);
}

#[tokio::test]
async fn chapters_are_called_what_the_contents_call_them() {
    let world = World::new();
    world.tell();
    world.keep();
    let titles = [
        "Chapter X: The Mill",
        "Chapter XI",
        "Chapter XII",
        "Chapter XIII",
        "Chapter XIV",
    ];
    world.titled("e1", &std::array::from_fn::<_, 5, _>(|at| (HREFS[at], titles[at])));
    let round = world.phone(ANN).await;
    let chapters = json!([{"number": 10, "title": "The Mill"}, {"number": 11}, {"number": 12}, {"number": 13}]);
    assert_eq!(round["chapters"], chapters);
    let order = round["questions"][0]["choices"].as_array().unwrap();
    let mut told: Vec<i64> = order.iter().map(|one| one["chapter"].as_i64().unwrap()).collect();
    told.sort_unstable();
    assert_eq!(told, [10, 11, 12]);
}

#[tokio::test]
async fn a_book_with_named_chapters_is_asked_about_by_name() {
    let world = World::new();
    world.tell();
    world.keep();
    let titles = ["The Mill", "The Rope", "The Oar", "The Magistrate", "The Wedding"];
    world.titled("e1", &std::array::from_fn::<_, 5, _>(|at| (HREFS[at], titles[at])));
    let round = world.phone(ANN).await;
    assert_eq!(kinds(&round), ["order", "voice", "place", "words"]);
    assert_eq!(round["chapters"], json!([]));
    let read = json!([{"title": "The Mill"}, {"title": "The Rope"}, {"title": "The Oar"}, {"title": "The Magistrate"}]);
    assert_eq!(round["names"], read, "the wedding hasn't begun");
    let order = round["questions"][0]["choices"].as_array().unwrap();
    let mut told: Vec<i64> = order.iter().map(|one| one["name"].as_i64().unwrap()).collect();
    told.sort_unstable();
    assert_eq!(told, [0, 1, 2]);
    for question in round["questions"].as_array().unwrap() {
        assert_eq!(question["from"]["chapter"], 0);
        assert!(question.get("chapter").is_none());
        let href = question["from"]["href"].as_str().unwrap();
        let at = HREFS.iter().position(|one| *one == href).unwrap();
        assert_eq!(question["name"].as_i64(), i64::try_from(at).ok(), "{question}");
        let choices = question["choices"].as_array().unwrap();
        assert!(choices.iter().all(|one| one.get("chapter").is_none()));
    }
}

#[tokio::test]
async fn a_book_with_chapter_numbers_never_gets_names() {
    let world = World::new();
    world.tell();
    world.keep();
    let round = world.phone(ANN).await;
    assert!(round.get("names").is_none());
    let questions = round["questions"].as_array().unwrap();
    assert!(questions.iter().all(|question| question.get("name").is_none()));
}

#[tokio::test]
async fn an_answer_is_only_promised_a_judge_when_an_ai_is_there() {
    let world = World::new();
    world.tell();
    let mut chosen = Preferences::default();
    chosen.tasks.insert("quiz".to_owned(), "source".into());
    let sql = "INSERT INTO ai_preference VALUES(?,1,?)";
    world.db.execute(sql, params![ANN, chosen.encode()]).unwrap();
    let round = world.phone(ANN).await;
    assert_eq!(round["questions"][2]["judged"], false, "{round}");
}

#[tokio::test]
async fn a_kept_catch_up_adds_the_order_until_the_book_is_private() {
    let world = World::new();
    world.tell();
    let before = world.phone(ANN).await;
    world.keep();
    let round = world.phone(ANN).await;
    assert_eq!(kinds(&round), ["order", "voice", "place", "words"]);
    assert_ne!(round["round"], before["round"]);
    assert_eq!(round["questions"][3]["prompt"], WHY);
    assert!(!round.to_string().contains("Nobody asked Nora"), "{round}");
    let order = &round["questions"][0];
    let text = |id: &Value| {
        let choices = order["choices"].as_array().unwrap();
        choices.iter().find(|one| one["id"] == *id).unwrap()["text"].clone()
    };
    let right: Vec<Value> = order["answer"].as_array().unwrap().iter().map(text).collect();
    assert_eq!(
        right,
        [
            "Nora brings the lantern.",
            "They argue about the ferry.",
            "Tomas hides the oar."
        ]
    );
    let private = "INSERT INTO ai_book_policy(principal_id,book_id,revision,private) VALUES(?,?,1,1)";
    world.db.execute(private, [ANN, BOOK]).unwrap();
    let round = world.phone(ANN).await;
    assert_eq!(
        kinds(&round),
        ["voice", "place", "words"],
        "without anything an AI wrote"
    );
    assert_eq!(world.requests(), 0);
}

#[tokio::test]
async fn a_reader_is_asked_only_about_their_own_reading() {
    let world = World::new();
    world.tell();
    world.keep();
    let other = world.phone(BOB).await;
    assert_eq!((&other["questions"], &other["chapters"]), (&json!([]), &json!([])));
}

#[tokio::test]
async fn a_tv_gets_its_readers_questions_and_no_other_sign_in_does() {
    let world = World::new();
    world.tell();
    world.keep();
    let local = format!("display/books/{BOOK}/test-me");
    let tv = world.paired(ANN);
    assert_eq!(world.tested(&local, &tv).await, (200, world.phone(ANN).await));
    let phone = format!("wordperch-reader={}", cookie_of(ANN));
    assert_eq!(world.tested(&local, &phone).await.0, 401);
    assert_eq!(world.tested(&format!("books/{BOOK}/test-me"), &tv).await.0, 401);
    let (status, others) = world.tested(&local, &world.paired(BOB)).await;
    assert_eq!((status, &others["questions"]), (200, &json!([])));
}

#[tokio::test]
async fn a_book_the_reader_cannot_open_asks_nothing() {
    let world = World::new();
    let copy = "INSERT INTO library_series(id) VALUES('work-ledger');
        INSERT INTO library_copy VALUES('work-ledger','work-ledger','c1','12','121','origin',0,NULL);";
    world.db.execute_batch(copy).unwrap();
    world.put("e3", LEDGER);
    world.read(ANN, "e3", "four", AT);
    let phone = format!("wordperch-reader={}", cookie_of(ANN));
    for (local, cookie) in [("books", phone), ("display/books", world.paired(ANN))] {
        let (status, refused) = world.tested(&format!("{local}/{LEDGER}/test-me"), &cookie).await;
        assert_eq!(
            (status, refused["code"].as_str()),
            (404, Some("book_not_found")),
            "{refused}"
        );
    }
}

mod judging;
