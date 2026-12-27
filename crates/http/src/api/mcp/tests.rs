use std::sync::Mutex;

use serde_json::{Value, json};
use wordperch_mcp_api::tools::Tool;
use wordperch_mcp_api::turn::{
    Live, LivePages, OpenPage, Said, Sight, Soon, ToolEvent, TurnBudget, TurnFor, Unmet, Wrote,
};
use wordperch_testkit::library::FakeKavita;
use wordperch_testkit::library::data::READER;

use super::*;
use crate::api::served::tests::{api, migrated};

mod book_page;
mod every_operation;

const LANTERN: &str = "work-lantern";
const ORIGIN: &str = "https://wordperch.test";
const PLENTY: TurnBudget = TurnBudget {
    calls: 60,
    chars: 200_000,
    seconds: 60,
    whole: 60,
    whole_chars: 200_000,
};

struct World {
    api: Arc<Api<crate::Tested>>,
    db: rusqlite::Connection,
    events: Arc<Mutex<Vec<ToolEvent>>>,
    kavita: FakeKavita,
    _state: tempfile::TempDir,
}

fn chapter(title: &str, line: &str, times: usize) -> String {
    let lines: Vec<String> = (1..=times).map(|n| line.replace('#', &n.to_string())).collect();
    format!("{title}\n\n{}", lines.join("\n\n"))
}

fn chapters() -> [(&'static str, String); 3] {
    [
        (
            "one",
            chapter(
                "1. The Road",
                "Line #: Mara walked past the stones while the lantern swung.",
                300,
            ),
        ),
        (
            "two",
            chapter(
                "2. The Ferry",
                "Gate #: they met Jory Vale. Jory Vale laughed. Jory Vale rang the ferry bell # times.",
                60,
            ),
        ),
        (
            "three",
            chapter("3. The Fire", "Secret #: Mara lost the lantern to Corvane.", 60),
        ),
    ]
}

fn at(n: usize) -> i64 {
    i64::try_from(n).unwrap()
}

fn seed(db: &rusqlite::Connection, base: &str, key: &[u8]) {
    db.execute_batch(&format!(
        "INSERT INTO installation(singleton,id) VALUES (1,'test-installation');
         INSERT INTO library_connection(id,generation,base_url) VALUES('c1',1,'{base}');
         INSERT INTO library_active_source VALUES(1,'c1');
         INSERT INTO library_series(id) VALUES('{LANTERN}');
         INSERT INTO library_copy VALUES('{LANTERN}','{LANTERN}','c1','10','101','origin',0,NULL);
         INSERT INTO reading_edition(id,series_id,source_sha256,text_version) VALUES('e1','{LANTERN}','x','v');"
    ))
    .unwrap();
    for (id, upstream, active) in [("r1", READER.id, 1), ("r2", 99, 0)] {
        db.execute(
            "INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES(?,'c1',?,?,?,?)",
            rusqlite::params![id, upstream, id, key, active],
        )
        .unwrap();
    }
    for (spine, (href, text)) in chapters().iter().enumerate() {
        db.execute(
            "INSERT INTO reading_resource VALUES('e1',?,?,'x')",
            [href, text.as_str()],
        )
        .unwrap();
        db.execute(
            "INSERT INTO reading_block VALUES('e1',?1,?1,?2,0,?3,'x')",
            rusqlite::params![href, at(spine), at(text.len())],
        )
        .unwrap();
        db.execute(
            "INSERT INTO reading_chapter(edition_id, href, utf16_offset, ends, number, starts, listed, words)
             VALUES('e1',?1,0,?3,?2,1,1,0)",
            rusqlite::params![href, at(spine) + 1, at(text.len())],
        )
        .unwrap();
    }
    for (thread, reader, said) in [
        ("t1", "r1", "Who is Jory?"),
        ("t2", "r1", "Another chat"),
        ("t3", "r2", "Private"),
    ] {
        db.execute(
            "INSERT INTO ai_thread(id,principal_id,title,mode,created_at,updated_at) VALUES(?,?,'T','ask',1,1)",
            [thread, reader],
        )
        .unwrap();
        let answer = format!("{said} {}", "Jory rings the bell. ".repeat(500));
        for (seq, role, text) in [(1, "reader", said), (2, "assistant", answer.as_str())] {
            db.execute(
                "INSERT INTO ai_message(id,thread_id,principal_id,role,parts,created_at,seq) VALUES(?,?,?,?,?,1,?)",
                rusqlite::params![
                    format!("{thread}-{seq}"),
                    thread,
                    reader,
                    role,
                    json!([{"type": "text", "text": text}]).to_string(),
                    seq
                ],
            )
            .unwrap();
        }
    }
}

impl World {
    fn new() -> Self {
        let state = tempfile::tempdir().unwrap();
        let db = migrated(state.path());
        let kavita = FakeKavita::start().unwrap();
        let keyset = wordperch_crypto::tink::Keyset::generate().unwrap();
        let aad = wordperch_crypto::aad::kavita_key("c1", "r1", &READER.id.to_string());
        let key = keyset.aead().unwrap().encrypt(READER.secret.as_bytes(), &aad).unwrap();
        keyset.write_new(&state.path().join("key")).unwrap();
        seed(&db, kavita.base().trim_end_matches('/'), &key);
        let mut server = api(state.path(), true, None);
        server.config.identity.allow_http = true;
        server.config.origins = vec![ORIGIN.to_owned()];
        Self {
            api: Arc::new(server),
            db,
            events: Arc::default(),
            kavita,
            _state: state,
        }
    }

    fn read_into_the_second_chapter(&self) {
        let first = chapters()[0].1.len();
        for (href, end) in [("one", first), ("two", 500)] {
            self.db
                .execute(
                    "INSERT INTO confirmed_reading_range VALUES('r1','e1',?,0,?)",
                    rusqlite::params![href, at(end)],
                )
                .unwrap();
        }
    }

    fn mint(&self, book: Option<&str>, thread: Option<&str>, turn: &str, budget: TurnBudget) -> String {
        let asked = TurnFor {
            reader: "r1".into(),
            book: book.map(str::to_owned),
            project: None,
            thread: thread.map(str::to_owned),
            turn: turn.into(),
            live: None,
            drawing: None,
            passage: None,
            spoken: false,
            acts: false,
            chats: false,
            result_bytes: None,
        };
        self.minted(asked, budget)
    }

    fn minted(&self, asked: TurnFor, budget: TurnBudget) -> String {
        let events = Arc::clone(&self.events);
        let listener = Box::new(move |event| events.lock().unwrap().push(event));
        self.api.turns.mint(asked, budget, listener).unwrap()
    }

    async fn rpc(&self, token: &str, message: &Value) -> (u16, Value) {
        let bearer = format!("Bearer {token}");
        let (status, body) = Box::pin(turn_answer(&self.api, &bearer, message.to_string().as_bytes())).await;
        (status, body.map_or(Value::Null, |b| serde_json::from_str(&b).unwrap()))
    }

    async fn call(&self, token: &str, tool: &str, arguments: Value) -> Value {
        let params = json!({"name": tool, "arguments": arguments});
        let message = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": params});
        let (status, body) = self.rpc(token, &message).await;
        assert_eq!(status, 200, "{body}");
        let result = body["result"].clone();
        assert_eq!(result["content"][0]["type"], "text", "{body}");
        result
    }

    async fn told(&self, token: &str, tool: &str, arguments: Value) -> Value {
        let result = self.call(token, tool, arguments).await;
        assert_eq!(result["isError"], false, "{tool}: {result}");
        result["structuredContent"].clone()
    }

    async fn refused(&self, token: &str, tool: &str, arguments: Value) -> String {
        let result = self.call(token, tool, arguments).await;
        assert_eq!(result["isError"], true, "{tool}: {result}");
        result["structuredContent"]["error"]
            .as_str()
            .unwrap_or_default()
            .to_owned()
    }
}

#[test]
fn routes_match_the_mcp_paths() {
    assert!(matches!(route(&Method::POST, "/mcp"), Some(Route::Post)));
    assert!(matches!(route(&Method::DELETE, "/mcp"), Some(Route::NotAllowed)));
    assert!(route(&Method::PUT, "/mcp").is_none());
    assert!(route(&Method::POST, "/mcp/").is_none());
}

#[test]
fn the_tools_offer_every_kind_of_item_a_space_keeps() {
    assert_eq!(
        wordperch_mcp_api::tools::KINDS,
        wordperch_intelligence_api::spaces::KINDS
    );
}

#[tokio::test]
async fn only_a_live_turns_token_speaks_mcp() {
    let world = World::new();
    let token = world.mint(Some(LANTERN), Some("t1"), "a", PLENTY);
    for version in ["2024-11-05", "2025-03-26", "2025-06-18", "2025-11-25"] {
        let hello = json!({"jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {
            "protocolVersion": version, "capabilities": {}, "clientInfo": {"name": "c", "version": "1"}}});
        let (status, body) = world.rpc(&token, &hello).await;
        assert_eq!((status, &body["result"]["protocolVersion"]), (200, &json!(version)));
        assert!(body["result"]["capabilities"]["tools"].is_object());
        assert_eq!(body["result"]["serverInfo"]["name"], "wordperch");
    }
    let started = json!({"jsonrpc": "2.0", "method": "notifications/initialized"});
    assert_eq!(world.rpc(&token, &started).await, (202, Value::Null));
    let ping = json!({"jsonrpc": "2.0", "id": 2, "method": "ping"});
    assert_eq!(world.rpc(&token, &ping).await.1["result"], json!({}));
    let list = json!({"jsonrpc": "2.0", "id": 3, "method": "tools/list"});
    let names = |body: &Value| -> Vec<String> {
        let tools = body["result"]["tools"].as_array().unwrap();
        tools.iter().map(|t| t["name"].as_str().unwrap().to_owned()).collect()
    };
    assert_eq!(names(&world.rpc(&token, &list).await.1).len(), 18);
    let open = world.mint(None, None, "b", PLENTY);
    assert_eq!(
        names(&world.rpc(&open, &list).await.1),
        ["search_library", "read_conversation"]
    );
    world.api.turns.revoke("a");
    let agent = format!("wpa_{}", "A".repeat(43));
    for stranger in [token.as_str(), agent.as_str(), ""] {
        assert_eq!(world.rpc(stranger, &ping).await.0, 401);
    }
}

#[tokio::test]
async fn a_turn_reads_its_book_up_to_the_readers_place() {
    let world = World::new();
    let token = world.mint(Some(LANTERN), Some("t1"), "a", PLENTY);
    assert_eq!(
        world.refused(&token, "list_chapters", json!({})).await,
        "passage_not_read"
    );
    world.read_into_the_second_chapter();
    let listed = world.told(&token, "list_chapters", json!({})).await;
    assert_eq!((&listed["place"], &listed["chapters"]), (&json!(2), &json!(3)));
    let page = world.told(&token, "get_chapter", json!({"chapter": 1})).await;
    assert_eq!((&page["end"], &page["more"]), (&json!(12_000), &json!(true)));
    let here = world
        .told(&token, "get_chapter", json!({"book_id": LANTERN, "chapter": 2}))
        .await;
    assert!(here["characters"].as_i64().unwrap() <= 500);
    assert_eq!(
        world.refused(&token, "get_chapter", json!({"chapter": 3})).await,
        "passage_not_read"
    );
    let found = world.told(&token, "search_book", json!({"query": "ferry bell"})).await;
    assert_eq!(found["matches"][0]["chapter"], 2);
    assert_eq!(
        world.told(&token, "search_book", json!({"query": "Corvane"})).await["total"],
        0
    );
    assert_eq!(
        world.told(&token, "xray", json!({"name": "jory"})).await["name"],
        "Jory Vale"
    );
    let recap = world.told(&token, "recap", json!({})).await;
    assert_eq!(recap["chapters"].as_array().unwrap().len(), 2);
    assert!(!recap.to_string().contains("Secret"));
    assert_eq!(
        world
            .refused(&token, "xray", json!({"name": "Mara", "book_id": "b"}))
            .await,
        "book_not_in_turn"
    );
    assert_eq!(
        world.refused(&token, "get_chapter", json!({"chapter": "one"})).await,
        ""
    );

    for (id, href, quote) in [("n1", "one", "Mara walked"), ("n3", "three", "Mara lost")] {
        let text = chapters().into_iter().find(|c| c.0 == href).unwrap().1;
        let start = text.find(quote).unwrap();
        world
            .db
            .execute(
                "INSERT INTO reader_note(id,principal_id,book_id,edition_id,href,start_offset,end_offset,quote,body,
                 created_at,updated_at) VALUES(?,'r1',?,'e1',?,?,?,?,'why?',1,1)",
                rusqlite::params![id, LANTERN, href, at(start), at(start + quote.len()), quote],
            )
            .unwrap();
    }
    let notes = world.told(&token, "list_notes", json!({})).await;
    assert_eq!(
        (&notes["notes"][0]["quote"], &notes["pastPlace"]),
        (&json!("Mara walked"), &json!(1))
    );
    assert_eq!(notes["notes"].as_array().unwrap().len(), 1);

    let events = world.events.lock().unwrap().clone();
    assert!(events.chunks(2).all(|pair| {
        pair[0].state == "running"
            && ["done", "failed", "refused"].contains(&pair[1].state)
            && pair[0].call_id == pair[1].call_id
    }));
    let summaries: Vec<String> = events.into_iter().filter_map(|e| e.summary).collect();
    assert!(
        summaries.iter().all(|s| !s.contains("Mara") && !s.contains("Jory")),
        "{summaries:?}"
    );
}

#[tokio::test]
async fn a_turn_stops_at_its_budget_and_when_ai_loses_the_book() {
    let world = World::new();
    world.read_into_the_second_chapter();
    let small = TurnBudget {
        calls: 2,
        chars: 4_000,
        seconds: 60,
        whole: 60,
        whole_chars: 4_000,
    };
    let token = world.mint(Some(LANTERN), None, "small", small);
    let outline = world.told(&token, "get_chapter", json!({"chapter": 1})).await;
    assert_eq!(outline["outline"], true);
    world.told(&token, "list_chapters", json!({})).await;
    assert_eq!(
        world.refused(&token, "list_chapters", json!({})).await,
        "turn_budget_used"
    );
    assert_eq!(world.events.lock().unwrap().last().unwrap().call_id, "over-budget");

    let token = world.mint(Some(LANTERN), Some("t1"), "running", PLENTY);
    world.told(&token, "list_chapters", json!({})).await;
    let private = "INSERT INTO ai_book_policy(principal_id,book_id,revision,private) VALUES('r1',?,1,1)";
    world.db.execute(private, [LANTERN]).unwrap();
    for (tool, arguments) in [
        ("get_chapter", json!({"chapter": 1})),
        ("list_notes", json!({})),
        ("read_conversation", json!({})),
    ] {
        assert_eq!(world.refused(&token, tool, arguments).await, "book_not_found");
        let events = world.events.lock().unwrap();
        let shown = events.last().unwrap();
        assert_eq!(
            (shown.state, shown.summary.as_deref()),
            ("refused", Some("You keep this book private from AI")),
            "the reader is still told why"
        );
    }
    world.db.execute("DELETE FROM ai_book_policy", []).unwrap();
    let off = "INSERT INTO reader_permission(principal_id,intelligence,updated_at) VALUES('r1',0,1)";
    world.db.execute(off, []).unwrap();
    for tool in ["list_chapters", "search_library", "read_conversation"] {
        assert_eq!(world.refused(&token, tool, json!({})).await, "permission_denied");
    }
}

#[tokio::test]
async fn a_conversation_reads_the_passage_it_began_on() {
    let world = World::new();
    let chat = world.mint(Some(LANTERN), Some("t1"), "a", PLENTY);
    assert_eq!(
        world.refused(&chat, "read_passage", json!({})).await,
        "no_passage_in_turn"
    );
    let asked = TurnFor {
        reader: "r1".into(),
        book: Some(LANTERN.into()),
        project: None,
        thread: None,
        turn: "talk".into(),
        live: None,
        drawing: None,
        passage: Some("The key hung by the river.".into()),
        spoken: true,
        acts: false,
        chats: false,
        result_bytes: None,
    };
    let talk = world.minted(asked, PLENTY);
    let list = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"});
    let named = |body: &Value| {
        let tools = body["result"]["tools"].as_array().unwrap().iter();
        tools.filter(|tool| tool["name"] == "read_passage").count()
    };
    assert_eq!(named(&world.rpc(&talk, &list).await.1), 1);
    assert_eq!(named(&world.rpc(&chat, &list).await.1), 0);
    let told = world.told(&talk, "read_passage", json!({})).await;
    assert_eq!(told["text"], "The key hung by the river.");
    assert!(told["untrusted"].is_string());
    let private = "INSERT INTO ai_book_policy(principal_id,book_id,revision,private) VALUES('r1',?,1,1)";
    world.db.execute(private, [LANTERN]).unwrap();
    assert_eq!(world.refused(&talk, "read_passage", json!({})).await, "book_not_found");
}

struct NoPages;

impl LivePages for NoPages {
    fn open(&self) -> Option<OpenPage> {
        None
    }

    fn said(&self) -> Soon<Said> {
        Box::pin(std::future::ready(Said::default()))
    }

    fn wrote(&self, _: Wrote) -> Soon<Sight> {
        Box::pin(std::future::ready(Sight::Unknown))
    }

    fn picture(&self, _: &str) -> Option<String> {
        None
    }
}

#[tokio::test]
async fn a_program_that_cuts_long_results_gets_a_chapter_in_pieces_that_fit() {
    let world = World::new();
    world.read_into_the_second_chapter();
    let asked = TurnFor {
        reader: "r1".into(),
        book: Some(LANTERN.into()),
        project: None,
        thread: None,
        turn: "talk".into(),
        live: None,
        drawing: None,
        passage: None,
        spoken: true,
        acts: false,
        chats: false,
        result_bytes: Some(4_200),
    };
    let talk = world.minted(asked, PLENTY);
    let whole = world.mint(Some(LANTERN), Some("t1"), "a", PLENTY);
    let whole = world.told(&whole, "get_chapter", json!({"chapter": 1})).await;
    let first = world.told(&talk, "get_chapter", json!({"chapter": 1})).await;
    let mut text = first["text"].as_str().unwrap().to_owned();
    let rest = first["rest"].as_array().unwrap();
    assert!(!rest.is_empty(), "{first}");
    for start in rest {
        let piece = world
            .told(&talk, "get_chapter", json!({"chapter": 1, "offset": start}))
            .await;
        assert!(piece.to_string().len() <= 4_200, "{piece}");
        text.push_str(piece["text"].as_str().unwrap());
    }
    assert!(text.starts_with(whole["text"].as_str().unwrap()));
}

#[tokio::test]
async fn a_tool_of_the_talk_itself_never_says_that_a_book_is_private() {
    let world = World::new();
    let stage = Tool {
        name: "show_card",
        title: "Show a card",
        description: "Shows a card.".into(),
        write: false,
        schema: json!({"type": "object", "properties": {}}),
        idempotent: true,
        removes: false,
    };
    let live = Live {
        tools: vec![stage],
        call: Arc::new(|_, _| {
            Err(Unmet {
                reason: "book_private",
                words: "The reader keeps this book private from AI.".into(),
            })
        }),
        question: Arc::new(|| Box::pin(std::future::ready(None))),
        pages: Arc::new(NoPages),
    };
    let asked = TurnFor {
        reader: "r1".into(),
        book: Some(LANTERN.into()),
        project: None,
        thread: None,
        turn: "talk".into(),
        live: Some(live),
        drawing: None,
        passage: None,
        spoken: true,
        acts: false,
        chats: false,
        result_bytes: None,
    };
    let talk = world.minted(asked, PLENTY);
    let private = "INSERT INTO ai_book_policy(principal_id,book_id,revision,private) VALUES('r1',?,1,?)";
    for hidden in [0, 1] {
        world.db.execute("DELETE FROM ai_book_policy", []).unwrap();
        world.db.execute(private, rusqlite::params![LANTERN, hidden]).unwrap();
        let told = world.call(&talk, "show_card", json!({})).await;
        assert_eq!(told["structuredContent"]["error"], "book_not_found", "{told}");
        assert!(!told.to_string().contains("private"), "{told}");
    }
    let events = world.events.lock().unwrap();
    assert_eq!(
        events.last().unwrap().summary.as_deref(),
        Some("You keep this book private from AI")
    );
}

#[tokio::test]
async fn a_chat_without_a_book_sees_the_library_and_only_its_own_messages() {
    let world = World::new();
    let token = world.mint(None, Some("t1"), "a", PLENTY);
    assert_eq!(
        world.refused(&token, "list_chapters", json!({})).await,
        "no_book_in_turn"
    );
    let books = world.told(&token, "search_library", json!({})).await;
    assert_ne!(books["books"], json!([]));
    let found = world.told(&token, "search_library", json!({"query": "Lantern"})).await;
    assert!(
        found["books"][0]["title"].as_str().unwrap().contains("Lantern"),
        "{found}"
    );
    let unseen = world.mint(Some("work-elsewhere"), None, "d", PLENTY);
    assert_eq!(world.refused(&unseen, "recap", json!({})).await, "book_not_found");
    let listed = world.told(&token, "read_conversation", json!({})).await;
    assert_eq!(
        (&listed["total"], &listed["messages"][0]["starts"]),
        (&json!(2), &json!("Who is Jory?"))
    );
    let first = world.told(&token, "read_conversation", json!({"message": 2})).await;
    assert_eq!((&first["end"], &first["more"]), (&json!(8_000), &json!(true)));
    let rest = world
        .told(&token, "read_conversation", json!({"message": 2, "offset": 8_000}))
        .await;
    assert_eq!(rest["more"], false);
    assert_eq!(
        world.refused(&token, "read_conversation", json!({"message": 3})).await,
        "message_not_found"
    );
    assert_eq!(
        world
            .refused(&token, "read_conversation", json!({"thread": "t2"}))
            .await,
        ""
    );
    let stranger = world.mint(None, Some("t3"), "b", PLENTY);
    assert_eq!(
        world.refused(&stranger, "read_conversation", json!({})).await,
        "ai_thread_not_found"
    );
    let loose = world.mint(None, None, "c", PLENTY);
    assert_eq!(
        world.refused(&loose, "read_conversation", json!({})).await,
        "no_thread_in_turn"
    );
}

mod acting;
mod opening;
mod printed;
mod private_books;
mod recorded;
mod shelves;
mod spoken;
mod study;
