use axum::body::Body;
use axum::http::{Request, header};
use serde_json::{Value, json};
use tracing_subscriber::EnvFilter;
use wordperch_harness_api::{Failure, Problem, Seen};
use wordperch_intelligence::harness::{form, supply, why};
use wordperch_signals::event::Outcome;
use wordperch_signals::turn::{Begun, Ended, Turn};
use wordperch_signals::{Development, Trace, hub, log, record};
use wordperch_telemetry_api::{Gauges, Records as _};

use super::super::watch::watched;
use super::{PASSWORD, PHONE, REPORTS, batch, crash, on_disk};
use crate::api::signed_in::tests::House;

const BOOK: &str = "Call me Ishmael and mind the crooked mast";
const NOTE: &str = "I wonder whether the captain is already lost";
const SEARCH: &str = "harpooner with tattoos";
const CHAT: &str = "Why does the pale whale haunt him?";
const THINKING: &str = "The reader seems to like omens";
const WORDS: [&str; 5] = [BOOK, NOTE, SEARCH, CHAT, THINKING];

const KEY: &str = "sk-ant-api03-Zq81mNvT2bYcRk7LwP0xEjHgUs5dFa9o";
const TOKEN: &str = "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NSJ9.dBjftJeZ4CVPmB92K27uhbUJU1p1r";
const COOKIE: &str = "Vt7uQ2mZx9KpLw4RnB6sYc1HdGf8JaEo3Ti5UvXkMqN";
const STORAGE_SECRET: &str = "vN3/xQ7mZ2pLk9/RtB4wYc8HsJ5/dGf6TaUe1Xo0";
const RECOVERY: &str = "4HKQ-9TWC-7NYD-PX3G-RM6E-VJ4A-C9FT-7QKX";
const RECOVERY_TYPED: &str = "4hkq 9twc 7nyd px3g rm6e vj4a c9ft 7qkx";
const CODE: &str = "483920";
const PAIRING: &str = "K7QF-93XM";

fn secrets() -> String {
    format!(
        "password={PASSWORD}\napi key: {KEY}\nAuthorization: Bearer {TOKEN}\nCookie: wordperch-reader={COOKIE}\n\
         sign-in code: {CODE}\npairing code: {PAIRING}\n{STORAGE_SECRET}\nrecovery key {RECOVERY}\n{RECOVERY_TYPED}\nhttps://ann:hunter2horse@kavita.home/?apiKey={KEY}"
    )
}

fn everywhere(text: &str) -> Value {
    let at = record::now();
    json!([
        crash(),
        { "kind": "error", "at": at, "errorType": text, "screen": text, "stack": [text, text], "text": text },
        { "kind": "crash", "at": at, "errorType": "SIGABRT", "stack": [text], "text": text },
        { "kind": "hang", "at": at, "errorType": "ANR", "durationMs": 6000, "text": text },
        { "kind": "request", "at": at, "route": text, "durationMs": 9000, "status": 500, "text": text },
        { "kind": "frames", "at": at, "screen": text, "shown": 1, "slow": 1, "frozen": 1, "longestMs": 900,
          "text": text },
        { "kind": "action", "at": at, "action": "searched", "target": "searchField", "text": text },
        { "kind": "action", "at": at, "action": "spoke", "text": text },
    ])
}

async fn sent(house: &House, (method, path): (&str, &str), named: (&str, &str), cookie: &str, body: &Value) -> u16 {
    let sent = Request::builder()
        .method(method)
        .uri(format!("/api/v2/{path}"))
        .header(header::ORIGIN, "https://reader.example.test")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::COOKIE, cookie)
        .header(named.0, named.1)
        .body(Body::from(body.to_string()))
        .unwrap();
    let reply = Box::pin(watched(&house.server, sent, |request| async {
        Box::pin(house.server.serve(request)).await.unwrap_or_default()
    }))
    .await;
    reply.status().as_u16()
}

fn reader_id(house: &House) -> String {
    house
        .db
        .query_row("SELECT principal_id FROM reader_account", [], |row| row.get(0))
        .unwrap()
}

fn ada_develops(house: &House) -> Option<Development> {
    hub::development(&reader_id(house))
}

async fn storage_is_refused(house: &House, ada: &str) {
    let both = format!("{ada}; {}", house.owner);
    let storage = json!({
        "address": "http://127.0.0.1:9", "bucket": "home", "keyId": "SAMPLEKEY", "secret": STORAGE_SECRET,
    });
    for (method, path, body) in [
        ("PUT", "admin/backup-storage", storage.clone()),
        (
            "POST",
            "admin/backup-storage/find",
            json!({ "storage": storage, "recoveryKey": RECOVERY }),
        ),
        (
            "POST",
            "admin/backup-storage/restore",
            json!({ "storage": storage, "recoveryKey": RECOVERY_TYPED, "copy": "x" }),
        ),
        ("POST", "admin/backup-storage/confirm", json!({ "end": RECOVERY })),
    ] {
        let status = sent(house, (method, path), ("x-planted", RECOVERY), &both, &body).await;
        assert!((400..=503).contains(&status), "{method} {path} said {status}");
    }
}

fn an_answer_fails(reader: &str, text: &str, plain: &str) {
    let lines = [
        json!({ "type": plain, "item": { "type": text }, "text": text }).to_string(),
        json!({ "type": "user", "message": { "content": [{ "type": text }, { "type": plain, "text": text }] } })
            .to_string(),
        json!({ "method": plain, "params": { "update": { "sessionUpdate": text } } }).to_string(),
        text.to_owned(),
    ];
    let sentences = [
        "used something other than a reply",
        "started with more than WordPerch allows",
    ];
    for (line, sentence) in lines.iter().zip(sentences.into_iter().cycle()) {
        let turn = Turn::begin(Begun {
            id: "planted",
            reader: Some(reader),
            task: "ask",
            book: None,
            thread: None,
        });
        let mut failure = Failure::new(Problem::NotAllowed, format!("{sentence}: {text}"));
        failure.seen = Some(Box::new(Seen {
            frame: Some(form(line)),
            plugin: plain.to_owned(),
            version: plain.to_owned(),
            program: text.to_owned(),
        }));
        turn.trace().because(why(&failure));
        supply(turn.trace(), Some(text));
        turn.ended(Ended {
            provider: Some("claude"),
            model: None,
            outcome: Outcome::Failed,
            problem: Some("claude_failed"),
            passages: 1,
            notes: 0,
        });
    }
}

async fn everything_goes_wrong(house: &House, ada: &str, id: &str, text: &str, plain: &str) {
    let mut planted = batch(id, &everywhere(text));
    for field in ["platform", "version", "system", "model"] {
        planted["app"][field] = json!(plain);
    }
    let reply = house.call_from(PHONE, ("POST", REPORTS), ada, planted).await;
    assert_eq!(reply.status, 200, "{}", reply.body);
    let encoded = plain.replace(' ', "%20").replace('?', "%3F");
    for path in [
        format!("me/devices?q={encoded}&token={encoded}"),
        format!("books/{encoded}/search?query={encoded}"),
        encoded.clone(),
    ] {
        sent(house, ("GET", &path), ("traceparent", plain), ada, &Value::Null).await;
    }
    let login = json!({ "username": "ada", "password": text });
    sent(house, ("POST", "auth/wordperch"), ("x-planted", plain), "", &login).await;
    storage_is_refused(house, ada).await;
    an_answer_fails(&reader_id(house), text, plain);
    let trace = Trace::fresh();
    if let Some(development) = ada_develops(house) {
        trace.develop(development);
    }
    tracing::subscriber::with_default(log::layers(EnvFilter::new("info"), std::io::sink), || {
        trace.within(|| {
            tracing::error!(error = %text, "the library didn't answer");
            tracing::warn!(reason = ?Some(text), "a plugin's hook failed");
        });
    });
    let failed = super::super::job("backup", async { Err::<(), _>(plain) }, |_| Some("unexpected_error")).await;
    assert!(failed.is_err());
}

async fn places(house: &House, ada: &str) -> Vec<(&'static str, String)> {
    let records = house.server.records().unwrap();
    let batch = records.collect(record::now(), Gauges::default()).unwrap().unwrap();
    let exported = batch
        .parts()
        .map(|(_, body)| String::from_utf8(body).unwrap())
        .collect();
    let page = house.server_page().await;
    let mut problems = String::new();
    for problem in page["problems"].as_array().unwrap() {
        problems += &house.problem(problem).await.to_string();
    }
    let none = page["problems"] == json!([]);
    assert_eq!(problems.contains("\"before\""), !none, "{page}");
    vec![
        ("the export", exported),
        ("the disk", on_disk(&house.server.config.state)),
        (
            "the shared file",
            house.file("admin/diagnostics/file", &house.owner).await,
        ),
        ("the reader's file", house.file("me/diagnostics/file", ada).await),
        ("the owner's page", page.to_string()),
        ("the pages of its problems", problems),
    ]
}

#[tokio::test]
async fn everyday_records_hold_no_words_of_the_reader_or_the_book() {
    let house = House::new();
    let ada = house.enroll("ada", PHONE).await;
    hub::export(true);
    let all = WORDS.join("\n");
    everything_goes_wrong(&house, &ada, "planted-all", &all, CHAT).await;
    for (n, words) in WORDS.into_iter().enumerate().take(4) {
        everything_goes_wrong(&house, &ada, &format!("planted-{n:04}"), words, words).await;
    }
    for (place, whole) in places(&house, &ada).await {
        assert!(whole.contains("SIGSEGV") || place == "the owner's page", "{place}");
        let one_word = ["Ishmael", "captain", "harpooner", "haunt", "omens"];
        if !["the owner's page", "the reader's file"].contains(&place) {
            assert!(
                whole.contains("not_a_reply"),
                "{place} doesn't say why an answer failed"
            );
        }
        for text in WORDS.into_iter().chain(one_word) {
            assert!(!whole.contains(text), "{place} holds {text:?}");
        }
    }
}

async fn plant_secrets(develops: bool) {
    let house = House::new();
    let ada = house.enroll("ada", PHONE).await;
    if develops {
        house.develop(&ada).await;
    }
    hub::export(true);
    for (id, plain) in [
        ("secret-key-1", KEY),
        ("secret-token", TOKEN),
        ("secret-cookie", COOKIE),
        ("secret-storage", STORAGE_SECRET),
        ("secret-recovery", RECOVERY),
        ("secret-recovered", RECOVERY_TYPED),
    ] {
        everything_goes_wrong(&house, &ada, id, &secrets(), plain).await;
    }
    let own = ada.split_once('=').unwrap().1;
    for (place, whole) in places(&house, &ada).await {
        for secret in [
            PASSWORD,
            "barge",
            "along the canal",
            "hunter2horse",
            KEY,
            TOKEN,
            COOKIE,
            CODE,
            PAIRING,
            STORAGE_SECRET,
            RECOVERY,
            RECOVERY_TYPED,
            "RtB4wYc8HsJ5",
            "RM6E",
            "rm6e",
            own,
        ] {
            assert!(!whole.contains(secret), "{place} holds {secret}");
        }
        if develops && place == "the reader's file" {
            assert!(whole.contains("[removed]"), "the detail is there, without its secrets");
        }
    }
}

#[tokio::test]
async fn everyday_records_hold_no_password_key_token_cookie_or_code() {
    plant_secrets(false).await;
}

#[tokio::test]
async fn development_records_hold_no_password_key_token_cookie_or_code() {
    plant_secrets(true).await;
}

#[tokio::test]
async fn signing_in_and_pairing_leave_nothing_to_steal() {
    let house = House::new();
    let ada = house.enroll("ada", PHONE).await;
    house.develop(&ada).await;
    let login = json!({ "username": "ada", "password": PASSWORD });
    let plain = ("x-planted", "nothing");
    assert_eq!(sent(&house, ("POST", "auth/wordperch"), plain, "", &login).await, 200);
    let bo = json!({ "username": "bob" });
    let invited = house
        .seen("POST", "admin/account-invitations", &house.owner, true, &bo)
        .await;
    let code = invited.body["code"].as_str().unwrap().to_owned();
    let key = house.owner_key().await;
    sent(
        &house,
        ("GET", "admin/diagnostics"),
        ("authorization", &key),
        &ada,
        &Value::Null,
    )
    .await;
    house.library();
    let paired = house
        .seen("POST", "pairings", "", true, &json!({ "name": "Living room" }))
        .await;
    assert_eq!(paired.status, 201, "{}", paired.body);
    let mut stolen = vec![PASSWORD.to_owned(), code.clone(), key.replace("Bearer ", "")];
    stolen.push(ada.split_once('=').unwrap().1.to_owned());
    for name in ["code", "proof"] {
        stolen.push(paired.body[name].as_str().unwrap().to_owned());
    }
    for code in stolen.iter().skip(1) {
        let path = format!("me/devices?code={0}&q={0}", code.replace(' ', "%20"));
        sent(&house, ("GET", &path), plain, &ada, &Value::Null).await;
    }
    hub::export(true);
    for (place, whole) in places(&house, &ada).await {
        for secret in &stolen {
            assert!(!whole.contains(secret.as_str()), "{place} holds {secret}");
        }
    }
}
