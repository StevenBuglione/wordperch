use std::path::Path;
use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, header};
use axum::response::Response;
use futures_util::StreamExt as _;
use rusqlite::params;
use serde_json::{Value, json};
use wordperch_speech_api::contract::{FIRST, KEY, LAST, Reply, Service as _, TEXT, VOICE, silence};
use wordperch_testkit::library::FakeKavita;
use wordperch_testkit::library::data::READER;
use wordperch_testkit::speech::SpeechService;

use crate::Tested;
use crate::api::Api;
use crate::api::served::tests::{api, migrated};

const ORIGIN: &str = "https://books.test";
const BEFORE: &str = "\u{1F426} Before. ";
const PLACE: usize = 11;

struct World {
    api: Arc<Api<Tested>>,
    service: SpeechService,
    _kavita: FakeKavita,
    _state: tempfile::TempDir,
}

fn token(who: &str) -> String {
    who.get(..1).unwrap().repeat(43)
}

impl World {
    async fn with(settings: &[(&str, &str)]) -> Self {
        let state = tempfile::tempdir().unwrap();
        let db = migrated(state.path());
        let kavita = FakeKavita::start().unwrap();
        let mut server = api(state.path(), true, None);
        let reader = i64::from(READER.id);
        let aad = wordperch_crypto::aad::kavita_key("c1", "ann", &reader.to_string());
        let key = server.aead().unwrap().encrypt(READER.secret.as_bytes(), &aad).unwrap();
        let base = kavita.base().trim_end_matches('/').to_owned();
        db.execute_batch(&format!(
            "INSERT INTO installation VALUES(1,'installation','owner');
             INSERT INTO library_connection(id,generation,base_url) VALUES('c1',1,'{base}');
             INSERT INTO library_active_source VALUES(1,'c1');
             INSERT INTO library_series(id) VALUES('work-lantern');
             INSERT INTO library_copy VALUES('work-lantern','work-lantern','c1','10','101','origin',0,NULL);
             INSERT INTO reading_edition(id,series_id,source_sha256,text_version) VALUES('e1','work-lantern','s','v');
             INSERT INTO reading_resource VALUES('e1','one','{BEFORE}{TEXT} After.','x');"
        ))
        .unwrap();
        db.execute(
            "INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES('ann','c1',?,'ann',?,1)",
            params![reader, key],
        )
        .unwrap();
        let verifier = |who: &str| wordperch_crypto::tokens::verifier(&token(who));
        db.execute(
            "INSERT INTO reader_session(verifier,reader_id,expiry) VALUES(?,'ann',99999999999)",
            [verifier("ann").as_slice()],
        )
        .unwrap();
        db.execute(
            "INSERT INTO display_device(id,principal_id,name,verifier,expires_at) VALUES('tv','ann','TV',?,99999999999)",
            [verifier("tv").as_slice()],
        )
        .unwrap();
        server.config.identity.allow_http = true;
        server.config.plugins.folder = state.path().join("plugins");
        server.config.origins = vec![ORIGIN.to_owned()];
        let world = Self {
            api: Arc::new(server),
            service: SpeechService::start().await.unwrap(),
            _kavita: kavita,
            _state: state,
        };
        Box::pin(world.installs(settings)).await;
        world
    }

    async fn installs(&self, settings: &[(&str, &str)]) {
        let package = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../plugins/samples")
            .join("hello-voice/hello-voice.wasm");
        let host = self.api.plugin_host().await.unwrap();
        host.set_developer(true).await.unwrap();
        host.install(std::fs::read(package).unwrap().into()).await.unwrap();
        let address = self.service.address();
        let all = [
            (wordperch_plugins::SERVICE_ADDRESS, address),
            (wordperch_plugins::SERVICE_KEY, KEY),
        ];
        let settings: Vec<(String, String)> = all
            .iter()
            .chain(settings)
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
            .collect();
        host.configure("hello-voice", &settings).await.unwrap();
        let granted = ["text:read".to_owned(), "network:service".to_owned()];
        host.approve("hello-voice", &granted).await.unwrap();
    }

    async fn sends(&self, who: &str, verb: &str, path: &str, body: &Value) -> Response {
        let cookie = if who == "tv" {
            "wordperch-display"
        } else {
            "wordperch-reader"
        };
        let request = Request::builder()
            .method(verb)
            .uri(format!("/api/v2/{path}"))
            .header(header::ORIGIN, ORIGIN)
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::COOKIE, format!("{cookie}={}", token(who)));
        let request = request.body(Body::from(body.to_string())).unwrap();
        Box::pin(self.api.serve(request)).await.unwrap()
    }

    async fn agrees(&self) -> Value {
        let listed = json_of(self.sends("ann", "GET", "me/speech", &Value::Null).await).await;
        let to = listed["speakers"][0]["destination"].clone();
        let yes = json!({"allowed": true, "destination": to});
        json_of(self.sends("ann", "PUT", "me/speech/hello-voice", &yes).await).await
    }

    fn passage() -> Value {
        let end = PLACE + TEXT.len();
        json!({"edition": "e1", "href": "one", "start": PLACE, "end": end, "voice": VOICE, "speedPercent": 100})
    }

    async fn reads(&self, who: &str) -> Response {
        let passage = Self::passage();
        let display = if who == "tv" { "display/" } else { "" };
        let path = format!("{display}me/speech/hello-voice/readings/timed");
        let reply = self.sends(who, "POST", &path, &passage).await;
        assert_eq!(reply.status(), 200);
        reply
    }
}

async fn json_of(reply: Response) -> Value {
    let bytes = axum::body::to_bytes(reply.into_body(), usize::MAX).await.unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

#[derive(Debug, PartialEq)]
enum Part {
    Json(Value),
    Audio(Vec<u8>),
}

fn boundary(reply: &Response) -> String {
    let kind = reply.headers()[header::CONTENT_TYPE].to_str().unwrap();
    kind.strip_prefix("multipart/mixed; boundary=").unwrap().to_owned()
}

fn parts(mut bytes: &[u8], boundary: &str) -> (Vec<Part>, bool) {
    let mut found = Vec::new();
    while !bytes.is_empty() {
        if bytes == format!("--{boundary}--\r\n").as_bytes() {
            return (found, true);
        }
        let split = bytes.windows(4).position(|four| four == b"\r\n\r\n").unwrap();
        let head = std::str::from_utf8(&bytes[..split]).unwrap();
        let lines: Vec<&str> = head.lines().collect();
        assert_eq!(lines[0], format!("--{boundary}"));
        let length: usize = lines[2].strip_prefix("Content-Length: ").unwrap().parse().unwrap();
        let body = &bytes[split + 4..split + 4 + length];
        found.push(match lines[1] {
            "Content-Type: application/json" => Part::Json(serde_json::from_slice(body).unwrap()),
            "Content-Type: audio/mpeg" => Part::Audio(body.to_vec()),
            other => unreachable!("{other}"),
        });
        bytes = bytes[split + 4 + length..].strip_prefix(b"\r\n").unwrap();
    }
    (found, false)
}

fn starts(word_times: bool) -> Part {
    Part::Json(json!({"audio": "audio/mpeg", "wordTimes": word_times}))
}

fn words(told: &[(&str, u32, u32)]) -> Part {
    let whole: Vec<u16> = format!("{BEFORE}{TEXT} After.").encode_utf16().collect();
    let mut at = 0;
    let words = told.iter().map(|(word, from, to)| {
        let units: Vec<u16> = word.encode_utf16().collect();
        let found = whole[at..].windows(units.len()).position(|here| here == units).unwrap();
        let start = at + found;
        at = start + units.len();
        json!({"start": start, "end": at, "fromMs": from, "toMs": to})
    });
    Part::Json(json!({"words": words.collect::<Vec<_>>()}))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_reader_and_a_tv_hear_the_words_as_they_are_timed() {
    let world = World::with(&[("timed", "true")]).await;
    let speakers = world.agrees().await;
    assert_eq!(speakers["speakers"][0]["wordTimes"], json!(true));
    for who in ["ann", "tv"] {
        world.service.replies(Reply::Timed);
        let reply = world.reads(who).await;
        let boundary = boundary(&reply);
        let mut stream = reply.into_body().into_data_stream();
        let mut early = Vec::new();
        while parts(&early, &boundary).0.len() < 3 {
            early.extend(stream.next().await.unwrap().unwrap());
        }
        let first = words(&[
            ("Mara", 0, 240),
            ("left", 240, 480),
            ("the", 480, 600),
            ("key", 600, 900),
        ]);
        let expected = vec![starts(true), first, Part::Audio(silence(40))];
        assert_eq!(
            parts(&early, &boundary),
            (expected, false),
            "before the service has finished"
        );
        world.service.finishes();
        let mut late = Vec::new();
        while let Some(part) = stream.next().await {
            late.extend(part.unwrap());
        }
        let (rest, whole) = parts(&late, &boundary);
        let (Some(Part::Json(told)), Some(audio)) = (rest.first(), rest.get(1)) else {
            unreachable!("{rest:?}")
        };
        assert_eq!((rest.len(), whole, audio), (2, true, &Part::Audio(silence(35))));
        let starts: Vec<u64> = told["words"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|w| w["fromMs"].as_u64())
            .collect();
        assert_eq!(starts, [900, 1240, 1360]);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_voice_without_times_is_still_read_aloud() {
    let world = World::with(&[]).await;
    world.agrees().await;
    world.service.replies(Reply::Audio);
    world.service.finishes();
    let reply = world.reads("ann").await;
    let boundary = boundary(&reply);
    let bytes = axum::body::to_bytes(reply.into_body(), usize::MAX).await.unwrap();
    let expected = vec![starts(false), Part::Audio(FIRST.to_vec()), Part::Audio(LAST.to_vec())];
    assert_eq!(parts(&bytes, &boundary), (expected, true));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_reading_cut_short_never_looks_whole() {
    let world = World::with(&[]).await;
    world.agrees().await;
    world.service.replies(Reply::Cut);
    let reply = world.reads("ann").await;
    assert!(axum::body::to_bytes(reply.into_body(), usize::MAX).await.is_err());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_voice_its_owner_pays_for_is_heard_on_a_tv_without_the_readers_account() {
    let world = World::with(&[]).await;
    world.agrees().await;
    let store = world.api.store().unwrap();
    store
        .write(|tx| {
            tx.execute("UPDATE display_device SET own_ai=0", [])
                .map_err(wordperch_store::Error::from)
        })
        .unwrap();
    let listed = json_of(world.sends("tv", "GET", "display/me/speech", &Value::Null).await).await;
    assert_eq!(listed["speakers"][0]["allowed"], json!(true), "{listed}");
    assert_eq!(listed["speakers"][0].get("notOnThisTv"), None);
    world.service.replies(Reply::Audio);
    world.service.finishes();
    world.reads("tv").await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn what_a_voice_service_was_sent_is_one_receipt_without_the_text() {
    let world = World::with(&[]).await;
    let receipts = || async {
        let list = world.sends("ann", "GET", "me/intelligence/usage", &Value::Null).await;
        json_of(list).await.as_array().unwrap().clone()
    };
    let to = world.agrees().await["speakers"][0]["destination"].clone();
    assert_eq!(receipts().await, Vec::<Value>::new(), "agreeing sends nothing");
    world.service.replies(Reply::Audio);
    world.service.finishes();
    for who in ["ann", "tv"] {
        drop(world.reads(who).await);
    }
    world.service.replies(Reply::Refuses {
        status: 503,
        code: "overloaded",
    });
    let passage = World::passage();
    let refused = world.sends("ann", "POST", "me/speech/hello-voice/readings", &passage);
    assert_eq!(refused.await.status(), 503);
    let listed = receipts().await;
    let [receipt] = listed.as_slice() else {
        unreachable!("{listed:?}")
    };
    assert_eq!(receipt["task"], "read_aloud");
    assert_eq!(receipt["destination"], to);
    assert_eq!(receipt["aloud"]["characters"], json!(3 * TEXT.chars().count()));
    assert!(!receipt.to_string().contains("Mara"), "{receipt}");
    let counted = world.api.db(|store| {
        store.read(|db| {
            let requests = db.query_row("SELECT count(*) FROM ai_operation", [], |row| row.get::<_, i64>(0))?;
            Ok::<_, wordperch_store::Error>(requests)
        })
    });
    assert_eq!(counted.await.ok(), Some(0), "a reading counted as an AI request");
    let store = world.api.store().unwrap();
    let changed = store.write(|tx| {
        tx.execute(
            "INSERT INTO reader_permission(principal_id,intelligence,updated_at) SELECT id,0,1 FROM library_reader WHERE true \
             ON CONFLICT DO UPDATE SET intelligence=0",
            [],
        )
        .map_err(wordperch_store::Error::from)
    });
    assert!(changed.unwrap() > 0);
    assert_eq!(receipts().await, listed, "a reader without AI can't see what was sent");
    let cleared = world.sends("ann", "DELETE", "me/ask-history", &Value::Null).await;
    assert_eq!(cleared.status(), 204);
    assert_eq!(receipts().await, Vec::<Value>::new());
}
