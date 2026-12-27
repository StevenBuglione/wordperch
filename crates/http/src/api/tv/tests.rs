mod lending;
mod turns;

use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::body::{Body, to_bytes};
use axum::http::{Request, header};
use rusqlite::params;
use serde_json::{Value, json};
use wordperch_crypto::tokens::verifier;
use wordperch_store::now;

use crate::api::signed_in::tests::{From, House, Reply};

mod following;

const PHONE: From<'static> = From::App("phone", "Ada%E2%80%99s%20iPhone");
pub(in crate::api) const DEN: &str = "00000000-0000-4000-8000-00000000000a";
const ATTIC: &str = "00000000-0000-4000-8000-00000000000b";
const QUICK: Duration = Duration::from_millis(500);

struct Heard {
    status: u16,
    body: Value,
}

struct Room {
    house: House,
    phone: String,
}

fn spoken(bytes: &[u8]) -> Value {
    let lines = serde_json::Deserializer::from_slice(bytes).into_iter::<Value>();
    let mut lines: Vec<Value> = lines.map(Result::unwrap).collect();
    if lines.len() == 1 {
        lines.remove(0)
    } else {
        Value::Array(lines)
    }
}

fn cookie(letter: char) -> String {
    format!("wordperch-display={}", letter.to_string().repeat(43))
}

pub(in crate::api) fn pair(house: &House, session: &str, (device, name, letter): (&str, &str, char)) -> String {
    let token = session.split_once('=').unwrap().1;
    house
        .db
        .execute(
            "INSERT INTO display_device(id,principal_id,name,verifier,expires_at,last_active_at)
             SELECT ?1,reader_id,?2,?3,?4,?5 FROM reader_session WHERE verifier=?6",
            params![
                device,
                name,
                verifier(&letter.to_string().repeat(43)).as_slice(),
                now() + 10_000 + i64::from(u32::from(letter)),
                now(),
                verifier(token).as_slice()
            ],
        )
        .unwrap();
    cookie(letter)
}

fn searching(text: &str) -> Value {
    json!({ "mode": "home", "can": ["open", "text"], "field": { "id": "search-1", "label": "Search", "text": text } })
}

impl Room {
    async fn new() -> (Self, String) {
        let house = House::new();
        house.library();
        let phone = house.enroll("ada", PHONE).await;
        let tv = pair(&house, &phone, (DEN, "Den", 't'));
        let room = Self { house, phone };
        room.shows(&tv, searching("")).await;
        (room, tv)
    }

    async fn shows(&self, tv: &str, state: Value) {
        let reply = self.house.call("PUT", "display/state", tv, state).await;
        assert_eq!(reply.status, 204, "{}", reply.body);
    }

    async fn asks(&self, phone: &str, device: &str, action: &str) -> Reply {
        let path = format!("devices/{device}/commands");
        self.house.call("POST", &path, phone, json!({ "action": action })).await
    }

    async fn taken(&self, tv: &str, query: &str) -> Reply {
        let path = format!("display/commands{query}");
        self.house.call("GET", &path, tv, Value::Null).await
    }

    async fn screens(&self, phone: &str, query: &str) -> Reply {
        self.house
            .call("GET", &format!("devices/now{query}"), phone, Value::Null)
            .await
    }

    fn waits(&self, path: &str, who: &str) -> tokio::task::JoinHandle<(Heard, Instant)> {
        let server = Arc::clone(&self.house.server);
        let sent = Request::get(format!("/api/v2/{path}"))
            .header(header::COOKIE, who)
            .body(Body::empty())
            .unwrap();
        let answer = async move |server: Arc<crate::api::Api<crate::Tested>>, sent| {
            let reply = Box::pin(server.serve(sent)).await.unwrap();
            let status = reply.status().as_u16();
            let bytes = to_bytes(reply.into_body(), 65_536).await.unwrap();
            let heard = Heard {
                status,
                body: spoken(&bytes),
            };
            (heard, Instant::now())
        };
        tokio::task::spawn_blocking(move || tokio::runtime::Handle::current().block_on(answer(server, sent)))
    }
}

fn actions(reply: &Value) -> Vec<&str> {
    let commands = reply["commands"].as_array().unwrap();
    commands.iter().map(|c| c["action"].as_str().unwrap()).collect()
}

async fn settled() {
    tokio::time::sleep(Duration::from_millis(150)).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_waiting_tv_hears_its_phone_at_once() {
    let (room, tv) = Room::new().await;
    let waiting = room.waits("display/commands?wait=15", &tv);
    settled().await;
    assert!(!waiting.is_finished());
    let asked = Instant::now();
    assert_eq!(room.asks(&room.phone, DEN, "text:search-1:lantern").await.status, 202);
    let (reply, heard) = waiting.await.unwrap();
    assert_eq!(actions(&reply.body), ["text:search-1:lantern"]);
    assert!(heard - asked < QUICK, "{:?}", heard - asked);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_waiting_phone_sees_its_tv_change_at_once() {
    let (room, tv) = Room::new().await;
    let first = room.screens(&room.phone, "").await;
    let version = first.body["version"].as_str().unwrap();
    assert_eq!(first.body["devices"][0]["device"], "Den");
    let waiting = room.waits(&format!("devices/now?after={version}&wait=25"), &room.phone);
    settled().await;
    assert!(!waiting.is_finished());
    let told = Instant::now();
    room.shows(&tv, searching("lantern")).await;
    let (reply, seen) = waiting.await.unwrap();
    assert_eq!(reply.body["devices"][0]["field"]["text"], "lantern");
    assert_ne!(reply.body["version"], version);
    assert!(seen - told < QUICK, "{:?}", seen - told);
    let left = room.house.call("DELETE", "display/state", &tv, Value::Null).await;
    assert_eq!(left.status, 204);
    let off = room.screens(&room.phone, "").await;
    assert_eq!(off.body["devices"][0]["live"], false);
    assert_eq!(off.body["devices"][0].get("field"), Some(&Value::Null));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_request_stays_until_the_tv_says_it_was_carried_out() {
    let (room, tv) = Room::new().await;
    room.asks(&room.phone, DEN, "submit:search-1").await;
    let first = room.taken(&tv, "").await;
    let again = room.taken(&tv, "").await;
    assert_eq!(actions(&first.body), ["submit:search-1"]);
    assert_eq!(first.body["commands"], again.body["commands"]);
    let id = first.body["commands"][0]["id"].as_str().unwrap();
    room.asks(&room.phone, DEN, "text:search-1:next").await;
    let rest = room.taken(&tv, &format!("?after={id}")).await;
    assert_eq!(actions(&rest.body), ["text:search-1:next"]);
    let last = rest.body["commands"][0]["id"].as_str().unwrap();
    assert_eq!(actions(&room.taken(&tv, &format!("?after={last}")).await.body), [""; 0]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_late_page_turn_never_runs_but_only_the_newest_text_does() {
    let (room, tv) = Room::new().await;
    let db = &room.house.db;
    db.execute("UPDATE display_now SET mode='pages'", []).unwrap();
    assert_eq!(room.asks(&room.phone, DEN, "next").await.status, 202);
    for text in ["l", "la", "lan"] {
        room.asks(&room.phone, DEN, &format!("text:search-1:{text}")).await;
    }
    assert_eq!(actions(&room.taken(&tv, "").await.body), ["next", "text:search-1:lan"]);
    db.execute("UPDATE display_remote_command SET created_at=created_at-5", [])
        .unwrap();
    assert_eq!(actions(&room.taken(&tv, "").await.body), ["text:search-1:lan"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn removing_a_tv_ends_its_wait_and_its_sign_in_at_once() {
    let (room, tv) = Room::new().await;
    let other = pair(&room.house, &room.phone, (ATTIC, "Attic", 'u'));
    room.shows(&other, searching("")).await;
    let waiting = room.waits("display/commands?wait=15", &tv);
    let stays = room.waits("display/commands?wait=2", &other);
    settled().await;
    let removed = Instant::now();
    let reply = room
        .house
        .call("DELETE", &format!("me/devices/{DEN}"), &room.phone, Value::Null)
        .await;
    assert_eq!(reply.status, 204, "{}", reply.body);
    let (ended, at) = waiting.await.unwrap();
    assert_eq!(ended.status, 401);
    assert!(at - removed < QUICK, "{:?}", at - removed);
    assert_eq!(stays.await.unwrap().0.status, 200);
    let left = room.screens(&room.phone, "").await;
    assert_eq!(left.body["devices"].as_array().unwrap().len(), 1);
    assert_eq!(room.house.count("SELECT count(*) FROM display_now"), 1);
    assert_eq!(
        room.house.call("PUT", "display/state", &tv, searching("")).await.status,
        401
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_old_way_of_removing_a_tv_wakes_it_too() {
    let (room, tv) = Room::new().await;
    let waiting = room.waits("display/commands?wait=15", &tv);
    settled().await;
    let reply = room
        .house
        .call("DELETE", &format!("devices/{DEN}"), &room.phone, Value::Null)
        .await;
    assert_eq!(reply.status, 204, "{}", reply.body);
    let ended = tokio::time::timeout(QUICK, waiting).await.unwrap().unwrap();
    assert_eq!(ended.0.status, 401);
}

#[tokio::test(flavor = "multi_thread")]
async fn another_readers_phone_neither_sees_nor_moves_the_tv() {
    let (room, tv) = Room::new().await;
    let bob = room.house.enroll("bob", From::App("phone", "Bob")).await;
    assert_eq!(room.screens(&bob, "").await.body["devices"], json!([]));
    for action in ["pause", "text:search-1:hello", "settle", "mode:focus"] {
        let refused = room.asks(&bob, DEN, action).await;
        assert_eq!(
            (refused.status, &refused.body["code"]),
            (404, &json!("display_not_found"))
        );
    }
    assert_eq!(actions(&room.taken(&tv, "").await.body), [""; 0]);
    for path in ["devices/now", "me/devices"] {
        assert_eq!(
            room.house.call("GET", path, &tv, Value::Null).await.status,
            401,
            "{path}"
        );
    }
    assert_eq!(room.asks(&tv, DEN, "pause").await.status, 401);
    assert_eq!(room.taken(&room.phone, "").await.status, 401);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tv_gets_only_what_it_said_it_can_do() {
    let (room, tv) = Room::new().await;
    let book = "0a1b2c3d-0000-4000-8000-00000000000f";
    let closed = room.asks(&room.phone, DEN, "text:note-2:hello").await;
    assert_eq!(
        (closed.status, &closed.body["code"]),
        (409, &json!("display_field_closed"))
    );
    room.shows(&tv, json!({ "mode": "home" })).await;
    let cannot = room.asks(&room.phone, DEN, "text:search-1:hello").await;
    assert_eq!((cannot.status, &cannot.body["code"]), (409, &json!("display_cannot")));
    assert_eq!(
        room.asks(&room.phone, DEN, &format!("open:{book}:focus")).await.status,
        404
    );
    let old = room
        .house
        .call("PUT", "display/now", &tv, json!({ "mode": "home" }))
        .await;
    assert_eq!(old.body, json!({ "commands": [] }));
    let seen = room.screens(&room.phone, "").await;
    assert_eq!(seen.body["devices"][0]["can"], json!([]));
    assert_eq!(seen.body["devices"][0]["live"], true);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_stopping_server_answers_everyone_who_waits() {
    let (room, tv) = Room::new().await;
    let first = room.screens(&room.phone, "").await;
    let version = first.body["version"].as_str().unwrap();
    let waiting = [
        room.waits("display/commands?wait=15", &tv),
        room.waits(&format!("devices/now?after={version}&wait=25"), &room.phone),
        room.waits("me/ai/tasks/events", &room.phone),
    ];
    settled().await;
    let quiet = room.house.server.activity.quiet_since(now() + 1);
    assert!(quiet, "someone who waits for news keeps no update waiting");
    room.house.server.config.upkeep.closing.begin();
    for waiting in waiting {
        let (reply, _) = tokio::time::timeout(QUICK, waiting).await.unwrap().unwrap();
        assert_eq!(reply.status, 200);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn more_tabs_than_there_are_places_get_an_answer_without_waiting() {
    let (room, _) = Room::new().await;
    let first = room.screens(&room.phone, "").await;
    let path = format!("devices/now?after={}&wait=25", first.body["version"].as_str().unwrap());
    let tabs: Vec<_> = (0..12).map(|_| room.waits(&path, &room.phone)).collect();
    settled().await;
    assert!(tabs.iter().all(|tab| !tab.is_finished()));
    let one_more = tokio::time::timeout(QUICK, room.waits(&path, &room.phone)).await;
    assert_eq!(one_more.unwrap().unwrap().0.body["version"], first.body["version"]);
    room.house.server.config.upkeep.closing.begin();
    for tab in tabs {
        assert_eq!(tab.await.unwrap().0.status, 200);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_strange_question_is_refused() {
    let (room, tv) = Room::new().await;
    for query in ["?wait=soon", &format!("?after={}", "x".repeat(65))] {
        assert_eq!(room.taken(&tv, query).await.status, 422, "{query}");
        assert_eq!(room.screens(&room.phone, query).await.status, 422, "{query}");
    }
    for state in [
        json!({ "mode": "skim" }),
        json!({ "mode": "home", "field": { "id": "a b", "label": "", "text": "" } }),
        json!({ "mode": "home", "can": ["x".repeat(25)] }),
        json!({ "mode": "pages" }),
        json!({ "mode": "film" }),
        json!({ "mode": "home", "film": { "work": "a1", "title": "Tide", "positionMs": 0 } }),
        json!({ "mode": "film", "film": { "work": "a b", "title": "Tide", "positionMs": 0 } }),
        json!({ "mode": "film", "film": { "work": "a1", "title": "Tide", "positionMs": -1 } }),
        json!({ "mode": "film", "film": { "work": "a1", "title": "Tide", "positionMs": 0, "sounds": [{ "id": "a b" }] } }),
    ] {
        let reply = room.house.call("PUT", "display/state", &tv, state.clone()).await;
        assert_eq!(reply.status, 422, "{state}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_answer_is_shown_on_the_tv_even_on_home_and_the_phone_sees_which() {
    let (room, tv) = Room::new().await;
    let thread = "0a1b2c3d-0000-4000-8000-0000000000aa";
    let show = format!("show:{thread}");
    let older = room.asks(&room.phone, DEN, &show).await;
    assert_eq!((older.status, &older.body["code"]), (409, &json!("display_cannot")));
    let able = json!({ "mode": "home", "can": ["open", "show", "key"], "showing": thread });
    room.shows(&tv, able).await;
    for action in ["hear:on", &show, "hear:off", "key:down"] {
        assert_eq!(room.asks(&room.phone, DEN, action).await.status, 202, "{action}");
    }
    let taken = room.taken(&tv, "").await;
    assert_eq!(actions(&taken.body), ["hear:on", &show, "hear:off", "key:down"]);
    assert_eq!(
        taken.body["takes"],
        json!(["showing", "handoff", "card", "film", "goes-on"])
    );
    let seen = room.screens(&room.phone, "").await;
    assert_eq!(seen.body["devices"][0]["showing"], thread);
    assert_eq!(
        room.screens(&room.phone, "").await.body["devices"][0]["handoff"],
        Value::Null
    );
    let bob = room.house.enroll("bob", From::App("phone", "Bob")).await;
    assert_eq!(room.asks(&bob, DEN, &show).await.status, 404);
    room.house.call("DELETE", "display/state", &tv, Value::Null).await;
    let off = room.screens(&room.phone, "").await;
    assert_eq!(off.body["devices"][0]["showing"], Value::Null);
    assert_eq!(room.asks(&room.phone, DEN, &show).await.body["code"], "display_not_on");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_phone_sees_the_film_on_its_tv_and_steers_it() {
    let (room, tv) = Room::new().await;
    room.shows(&tv, json!({ "mode": "home", "can": ["watch"] })).await;
    assert_eq!(room.asks(&room.phone, DEN, "watch:a1b2").await.status, 202);
    assert_eq!(
        room.asks(&room.phone, DEN, "seek:60").await.body["code"],
        "display_not_reading"
    );
    assert_eq!(
        room.asks(&room.phone, DEN, "pause").await.body["code"],
        "display_not_reading"
    );
    assert_eq!(actions(&room.taken(&tv, "").await.body), ["watch:a1b2"]);
    let film = json!({
        "work": "a1b2", "title": "Borrowed Time", "series": "The Brass Hour", "trailer": false,
        "positionMs": 1_140_000, "durationMs": 2_880_000,
        "sounds": [{ "id": "1-0", "name": null, "language": "eng" }], "subtitles": [],
        "sound": "1-0", "subtitle": null
    });
    let playing = json!({
        "mode": "film", "playing": true, "can": ["watch", "seek", "settle", "back", "forward", "tracks"], "film": film
    });
    room.shows(&tv, playing).await;
    let seen = room.screens(&room.phone, "").await.body["devices"][0].clone();
    assert_eq!(
        (&seen["mode"], &seen["playing"], &seen["film"]),
        (&json!("film"), &json!(true), &film)
    );
    assert_eq!((&seen["bookId"], &seen["title"]), (&Value::Null, &Value::Null));
    for action in ["pause", "seek:1200", "back", "settle", "subtitles:off"] {
        assert_eq!(room.asks(&room.phone, DEN, action).await.status, 202, "{action}");
    }
    let bob = room.house.enroll("bob", From::App("phone", "Bob")).await;
    assert_eq!(room.asks(&bob, DEN, "pause").await.status, 404);
    room.shows(&tv, json!({ "mode": "home" })).await;
    let home = room.screens(&room.phone, "").await.body["devices"][0].clone();
    assert_eq!((&home["film"], &home["playing"]), (&Value::Null, &Value::Null));
}

#[tokio::test(flavor = "multi_thread")]
async fn what_the_tv_hands_over_waits_for_the_phone_and_ends_once() {
    let (room, tv) = Room::new().await;
    let book = "0a1b2c3d-0000-4000-8000-00000000000f";
    let handed = |handoff: Value| json!({ "mode": "home", "can": ["handoff"], "handoff": handoff });
    let note = json!({ "id": "note-1", "kind": "note", "bookId": book, "title": "The Harbour" });
    room.shows(&tv, handed(note.clone())).await;
    let seen = room.screens(&room.phone, "").await;
    assert_eq!(seen.body["devices"][0]["handoff"]["kind"], "note");
    assert_eq!(seen.body["devices"][0]["handoff"]["bookId"], book);
    let other = room.asks(&room.phone, DEN, "took:note-2").await;
    assert_eq!((other.status, &other.body["code"]), (409, &json!("display_cannot")));
    assert_eq!(room.asks(&room.phone, DEN, "took:note-1").await.status, 202);
    assert_eq!(actions(&room.taken(&tv, "").await.body), ["took:note-1"]);
    for fits in [
        json!({ "id": "s-1", "kind": "source", "link": "https://example.org/harbours" }),
        json!({ "id": "n-1", "kind": "note" }),
        json!({ "id": "n-1", "kind": "note", "target": book }),
        json!({ "id": "n-1", "kind": "note", "target": "Harbour_page-1" }),
        json!({ "id": "c-1", "kind": "chat", "bookId": book }),
        json!({ "id": "c-1", "kind": "chat", "target": book }),
        json!({ "id": "p-1", "kind": "problem" }),
    ] {
        room.shows(&tv, handed(fits)).await;
    }
    for strange in [
        json!({ "id": "s-1", "kind": "source" }),
        json!({ "id": "s-1", "kind": "source", "link": "http://example.org" }),
        json!({ "id": "s-1", "kind": "source", "link": "https://a b" }),
        json!({ "id": "l-1", "kind": "list" }),
        json!({ "id": "d-1", "kind": "draft" }),
        json!({ "id": "c-1", "kind": "chat", "target": "the last one" }),
        json!({ "id": "l-1", "kind": "list", "bookId": book, "target": book }),
        json!({ "id": "n-1", "kind": "note", "bookId": book, "link": "https://example.org" }),
        json!({ "id": "n-1", "kind": "password", "bookId": book }),
        json!({ "id": "n 1", "kind": "note", "bookId": book }),
    ] {
        let reply = room
            .house
            .call("PUT", "display/state", &tv, handed(strange.clone()))
            .await;
        assert_eq!(reply.status, 422, "{strange}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tv_knows_whether_a_phone_can_be_its_input() {
    let (room, tv) = Room::new().await;
    let near = async || room.house.call("GET", "display/phone", &tv, Value::Null).await;
    assert_eq!(near().await.body, json!({ "near": false }));
    let first = room.screens(&room.phone, "").await;
    assert_eq!(near().await.body["near"], false);
    let version = first.body["version"].as_str().unwrap();
    let path = format!("devices/now?after={version}&wait=25&input=1");
    let waiting = room.waits(&path, &room.phone);
    settled().await;
    assert_eq!(near().await.body["near"], true);
    waiting.abort();
    let other = room.house.call("GET", "display/phone", &room.phone, Value::Null).await;
    assert_eq!(other.status, 401, "{}", other.body);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_change_on_one_device_reaches_every_wait_of_that_reader_alone() {
    let (room, tv) = Room::new().await;
    let other = room.house.enroll("bob", PHONE).await;
    let (first, taken) = (room.screens(&room.phone, "").await.body, room.taken(&tv, "").await.body);
    let (version, known) = (first["version"].as_str().unwrap(), first["changed"].as_str().unwrap());
    assert_eq!(taken["changed"], known, "a phone and a TV of one reader count alike");
    let theirs = room.screens(&other, "").await.body["changed"].clone();
    let phone = room.waits(
        &format!("devices/now?after={version}&wait=25&known={known}"),
        &room.phone,
    );
    let screen = room.waits(&format!("display/commands?wait=15&known={known}"), &tv);
    let older = room.waits(&format!("devices/now?after={version}&wait=25"), &room.phone);
    let open = room.waits("me/ai/tasks/events", &room.phone);
    settled().await;
    let shelf = json!({ "name": "Winter" });
    for quiet in [
        room.house
            .call("POST", "me/shelves", &other, json!({ "name": "Not Ada's" }))
            .await,
        room.asks(&other, DEN, "play").await,
        room.house
            .call("POST", "me/shelves/preview", &room.phone, json!({}))
            .await,
        room.house
            .call("POST", "me/shelves", &room.phone, json!({ "name": "" }))
            .await,
    ] {
        assert_ne!(quiet.status, 500, "{}", quiet.body);
    }
    settled().await;
    assert!(
        [&phone, &screen, &older, &open].iter().all(|wait| !wait.is_finished()),
        "another reader, a preview and a refused change wake nobody"
    );
    assert_eq!(
        room.house.call("POST", "me/shelves", &room.phone, shelf).await.status,
        200
    );
    let mut told = Vec::new();
    for wait in [phone, screen] {
        let (reply, _) = tokio::time::timeout(QUICK, wait).await.unwrap().unwrap();
        told.push(reply.body["changed"].clone());
    }
    assert_eq!(told[0], told[1]);
    assert_ne!(told[0], known);
    settled().await;
    assert!(!older.is_finished(), "an app that doesn't ask for changes isn't woken");
    assert_ne!(room.screens(&other, "").await.body["changed"], theirs);
    room.house.server.config.upkeep.closing.begin();
    let marks: Vec<Value> = open.await.unwrap().0.body.as_array().unwrap().clone();
    let marks = marks.iter().filter(|line| line["type"] == "changed");
    let marks: Vec<&Value> = marks.map(|line| &line["mark"]).collect();
    assert_eq!(marks, [&json!(known), &told[0]]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_phone_reads_the_chapter_its_tv_says_and_none_where_it_says_none() {
    let (room, tv) = Room::new().await;
    room.house
        .db
        .execute_batch(
            "INSERT INTO library_series(id) VALUES('harbour');
             INSERT INTO reading_edition(id,series_id,source_sha256,text_version) VALUES('e1','harbour','e1','v');
             INSERT INTO reading_resource VALUES('e1','one','The harbour woke slowly that morning.','x');
             UPDATE display_now SET book_id='harbour';",
        )
        .unwrap();
    let at = |chapter: Value| {
        json!({ "mode": "pages", "bookId": "harbour", "editionId": "e1", "title": "The Harbour", "chapter": chapter,
                "section": 6, "href": "one", "offset": 0, "can": [] })
    };
    for chapter in [json!("Chapter 24"), Value::Null] {
        room.shows(&tv, at(chapter.clone())).await;
        let seen = room.screens(&room.phone, "").await;
        assert_eq!(seen.body["devices"][0]["chapter"], chapter, "{}", seen.body);
    }
}
