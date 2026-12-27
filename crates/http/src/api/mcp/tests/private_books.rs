use std::collections::BTreeSet;
use std::time::Duration;

use axum::body::Body;
use wordperch_mcp_api::tools::{Offers, Tools as _};

use super::super::{Route, serve};
use super::shelves::{SHELF, shelve};
use super::*;
use crate::Tested;
use crate::api::ai::space::tests::script::{Step, say};
use crate::api::ai::space::tests::world::{ANN, BOOK, OTHER_BOOK, World as Space, text_of};

const NOTE: &str = "secret-note";
const TELLS: &str = "You are reading Riverside Tales by Jory Fenn, where Zyra keeps the ledger.";
const MARKS: [&str; 8] = [
    "Riverside",
    "Jory Fenn",
    "missing ledger",
    "keeps the ledger",
    "Zyra",
    "zephyrine",
    OTHER_BOOK,
    NOTE,
];

pub(super) fn tells_nothing(what: &str, text: &str) {
    let found: Vec<&str> = MARKS.into_iter().filter(|mark| text.contains(mark)).collect();
    assert!(found.is_empty(), "{what} gives away {found:?}: {text}");
}

pub(super) fn hide(world: &Space, book: &str) {
    world
        .db
        .execute(
            "INSERT INTO ai_book_policy(principal_id,book_id,revision,private) VALUES('r1',?,1,1)",
            [book],
        )
        .unwrap();
}

pub(super) fn library() -> Space {
    let world = Space::new();
    world
        .db
        .execute(
            "UPDATE reading_resource SET text=replace(text,'Mara','Zyra') WHERE edition_id='e2'",
            [],
        )
        .unwrap();
    for (edition, book, note, body) in [
        ("e1", BOOK, "open-note", "why?"),
        ("e2", OTHER_BOOK, NOTE, "zephyrine?"),
    ] {
        world.read(ANN, edition, "one", 900);
        world
            .db
            .execute(
                "INSERT INTO reader_note(id,principal_id,book_id,edition_id,href,start_offset,end_offset,quote,body,
                 created_at,updated_at) SELECT ?1,'r1',?2,?3,'one',8,19,substr(text,9,11),?4,1,1 FROM reading_resource
                 WHERE edition_id=?3 AND href='one'",
                [note, book, edition, body],
            )
            .unwrap();
        world
            .db
            .execute(
                "INSERT OR IGNORE INTO ai_card_review(principal_id,note_id,note_revision) VALUES('r1',?,1)",
                [note],
            )
            .unwrap();
    }
    world
}

pub(super) struct Agent<'a> {
    world: &'a Space,
    token: String,
}

impl<'a> Agent<'a> {
    pub(super) fn new(world: &'a Space) -> Self {
        Self::named(world, ANN, "Agent", true)
    }

    pub(super) fn named(world: &'a Space, reader: &str, label: &str, changes: bool) -> Self {
        let made = world.count("SELECT count(*) FROM api_key");
        let token = format!("wpa_{made}{}", "A".repeat(42));
        world
            .db
            .execute(
                "INSERT INTO api_key(id,principal_id,label,hint,verifier,allow_changes,created_at)
                 VALUES('key'||?1,?2,?3,'A',?4,?5,1)",
                rusqlite::params![
                    made,
                    reader,
                    label,
                    wordperch_crypto::tokens::verifier(&token).as_slice(),
                    changes
                ],
            )
            .unwrap();
        Self { world, token }
    }

    async fn asks(&self, message: &Value) -> Value {
        let request = Request::builder()
            .method(Method::POST)
            .uri("/mcp")
            .header(header::AUTHORIZATION, format!("Bearer {}", self.token))
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::ACCEPT, "application/json, text/event-stream")
            .body(Body::from(message.to_string()))
            .unwrap();
        let reply = Box::pin(serve(&self.world.api, request, Route::Post)).await.unwrap();
        let bytes = to_bytes(reply.into_body(), usize::MAX).await.unwrap();
        serde_json::from_slice(&bytes).unwrap()
    }

    pub(super) async fn calls(&self, tool: &str, arguments: &Value) -> Value {
        let params = json!({"name": tool, "arguments": arguments});
        self.asks(&json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": params}))
            .await["result"]
            .clone()
    }

    pub(super) async fn tools(&self) -> Vec<String> {
        let listed = self
            .asks(&json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}))
            .await;
        let tools = listed["result"]["tools"].as_array().unwrap().iter();
        tools.map(|tool| tool["name"].as_str().unwrap().to_owned()).collect()
    }
}

fn agents_ways(tool: &str) -> Vec<Value> {
    let book = json!({"book_id": OTHER_BOOK});
    match tool {
        "search_library" => vec![
            json!({}),
            json!({"status": "reading"}),
            json!({"query": "Riverside"}),
            json!({"query": "Fenn"}),
        ],
        "get_book" | "get_reading_position" | "start_study_session" => vec![book],
        "list_notes" | "list_highlights" => vec![json!({}), book],
        "get_note" => vec![json!({"note_id": NOTE})],
        "get_passage" => vec![json!({"book_id": OTHER_BOOK, "section": 0})],
        "get_study_cards" => vec![json!({}), json!({"due_only": true})],
        "create_note" => vec![json!({"book_id": OTHER_BOOK, "quote": "Zyra walked past", "note": "Hm."})],
        "add_bookmark" => vec![book, json!({"book_id": OTHER_BOOK, "quote": "Zyra walked past"})],
        "recap" => vec![book, json!({"book_id": OTHER_BOOK, "from": 1, "to": 1})],
        "list_shelves" => vec![json!({})],
        "get_shelf" => vec![json!({"shelf_id": SHELF}), json!({"shelf_id": SHELF, "offset": 1})],
        "create_collection" => vec![json!({"name": "River books"})],
        "add_to_collection" | "remove_from_collection" => vec![json!({"shelf_id": SHELF, "book_id": OTHER_BOOK})],
        new => panic!("say here how an agent could ask {new} about a private book"),
    }
}

#[tokio::test]
async fn an_agent_learns_nothing_of_a_private_book_from_any_tool() {
    let world = library();
    shelve(&world, ANN, SHELF, &[BOOK, OTHER_BOOK]);
    let agent = Agent::new(&world);
    let tools = agent.tools().await;
    assert_eq!(tools.len(), 17);
    let mut open = String::new();
    for tool in &tools {
        for arguments in agents_ways(tool) {
            let told = agent.calls(tool, &arguments).await;
            assert_eq!(told["isError"], false, "{tool} {arguments}: {told}");
            open.push_str(&told.to_string());
        }
    }
    for mark in MARKS.into_iter().filter(|mark| *mark != "keeps the ledger") {
        assert!(open.contains(mark), "{mark} would have been noticed");
    }

    hide(&world, OTHER_BOOK);
    let kept = |table: &str| world.count(&format!("SELECT count(*) FROM {table} WHERE book_id='{OTHER_BOOK}'"));
    let all = || {
        [
            "reader_note",
            "reader_bookmark",
            "agent_activity",
            "reader_shelf_book",
            "reader_study",
        ]
        .map(kept)
    };
    let before = all();
    for tool in &tools {
        for arguments in agents_ways(tool) {
            let told = agent.calls(tool, &arguments).await;
            tells_nothing(&format!("{tool} {arguments}"), &told.to_string());
            let expected = match (tool.as_str(), &arguments["book_id"]) {
                ("get_note", _) => json!("note_not_found"),
                (_, Value::Null) => Value::Null,
                _ => json!("book_not_found"),
            };
            assert_eq!(
                told["structuredContent"]["error"], expected,
                "{tool} {arguments}: {told}"
            );
            assert_eq!(told["isError"], !expected.is_null(), "{tool} {arguments}: {told}");
        }
    }
    assert_eq!(before, all(), "nothing was added to it");
    let books = agent.calls("search_library", &json!({})).await;
    let books = books["structuredContent"]["books"].as_array().unwrap().clone();
    assert!(books.iter().any(|book| book["id"] == BOOK), "{books:?}");
}

fn odd_ways(book: &str) -> Vec<(&'static str, Value)> {
    vec![
        ("get_passage", json!({"book_id": book})),
        ("get_passage", json!({"book_id": book, "section": -1})),
        (
            "get_passage",
            json!({"book_id": book, "section": 0, "offset": 9_000_000}),
        ),
        ("list_notes", json!({"book_id": book, "limit": 0})),
        ("create_note", json!({"book_id": book, "quote": "Zy", "note": "Hm."})),
        ("add_bookmark", json!({"book_id": book, "quote": "Zy"})),
        ("recap", json!({"book_id": book, "from": 900, "to": 1})),
        ("start_study_session", json!({"book_id": book, "questions": 99})),
        ("add_to_collection", json!({"shelf_id": "shelf-none", "book_id": book})),
        ("get_book", json!({"book_id": book, "color": "red"})),
    ]
}

#[tokio::test]
async fn an_agent_hears_the_same_of_a_private_book_as_of_one_that_never_was() {
    const NEVER: &str = "never-was";
    let world = library();
    shelve(&world, ANN, SHELF, &[BOOK, OTHER_BOOK]);
    hide(&world, OTHER_BOOK);
    let log = || world.count("SELECT count(*) FROM agent_activity");
    let before = log();
    let (changes, reads) = (Agent::new(&world), Agent::named(&world, ANN, "Reader", false));
    for agent in [&changes, &reads] {
        let mut compared = 0;
        let asked = agent.tools().await;
        let usual = asked
            .iter()
            .flat_map(|tool| agents_ways(tool).into_iter().map(|way| (tool.clone(), way)));
        let odd = odd_ways(OTHER_BOOK)
            .into_iter()
            .map(|(tool, way)| (tool.to_owned(), way));
        for (tool, private) in usual.chain(odd).filter(|(_, way)| way.get("book_id").is_some()) {
            let mut never = private.clone();
            never["book_id"] = json!(NEVER);
            let answers = [agent.calls(&tool, &private).await, agent.calls(&tool, &never).await];
            assert_eq!(answers[0], answers[1], "{tool} {private}");
            assert!(
                !answers[0].to_string().contains(NEVER),
                "{tool} repeats the id it was given"
            );
            compared += 1;
        }
        assert!(compared >= 16, "{compared}");
        let notes = [NOTE, "note-that-never-was"].map(|note| json!({"note_id": note}));
        assert_eq!(
            agent.calls("get_note", &notes[0]).await,
            agent.calls("get_note", &notes[1]).await
        );
    }
    assert_eq!(log(), before, "neither is in the log");
}

#[tokio::test]
async fn a_book_is_private_under_every_id_it_goes_by() {
    let joined = [(OTHER_BOOK, BOOK), (BOOK, OTHER_BOOK)];
    for (alias, work, hidden) in joined.into_iter().flat_map(|(a, w)| [(a, w, a), (a, w, w)]) {
        let world = library();
        let agent = Agent::new(&world);
        world
            .db
            .execute("INSERT INTO work_alias(alias,work_id) VALUES(?,?)", [alias, work])
            .unwrap();
        hide(&world, hidden);
        let tools = ["get_book", "list_notes", "add_bookmark"];
        for (tool, asked) in tools.into_iter().flat_map(|tool| [(tool, alias), (tool, work)]) {
            let told = agent.calls(tool, &json!({"book_id": asked})).await;
            let error = &told["structuredContent"]["error"];
            assert_eq!(error, "book_not_found", "{tool} {asked} with {hidden} private");
        }
        let notes = agent.calls("list_highlights", &json!({})).await;
        assert_eq!(notes["structuredContent"]["highlights"], json!([]));
    }
}

fn turns_ways(tool: &str) -> Vec<Value> {
    match tool {
        "search_library" => agents_ways(tool),
        "read_conversation" => vec![
            json!({}),
            json!({"message": 1}),
            json!({"message": 2}),
            json!({"message": 3}),
        ],
        "list_chapters" | "recap" | "list_notes" | "list_chats" | "read_passage" | "pause_reading"
        | "continue_reading" | "go_back" | "go_forward" | "return_to_place" | "bookmark_passage" | "undo_last" => {
            vec![json!({})]
        }
        "get_chapter" | "go_to_chapter" => vec![json!({"chapter": 1})],
        "search_book" => vec![json!({"query": "ledger"})],
        "xray" => vec![json!({"name": "Mara"})],
        "search_chats" => vec![json!({"query": "Riverside"}), json!({"query": "ledger reading"})],
        "read_chat" => ["c1", "c2", "c3"]
            .into_iter()
            .flat_map(|chat| [json!({"chat": chat}), json!({"chat": chat, "message": 2})])
            .collect(),
        "remember" => vec![json!({"text": "Likes the ferry scenes most.", "kind": "view"})],
        "forget" => vec![json!({"item": "k1"}), json!({"item": "k2"})],
        "write_note" => vec![json!({"words": "Hm."})],
        "list_pages" => vec![
            json!({}),
            json!({"query": "Riverside"}),
            json!({"query": "ledger", "this_book": true}),
        ],
        "read_page" | "undo_page_change" => vec![json!({}), json!({"page": "p0000"})],
        "write_page" => vec![json!({"title": "Tides", "lines": [{"text": "Zyra walked past."}]})],
        "change_page" => vec![json!({"page": "p0000", "changes": [{"do": "add", "text": "Zyra walked past."}]})],
        "link_pages" => vec![json!({"page": "p0000", "to": "p0001"})],
        "read_note_rules" | "list_helpers" => vec![json!({})],
        "change_note_rules" => vec![
            json!({"do": "add", "words": "Keep it short"}),
            json!({"do": "add", "words": "Keep it short", "only_this_book": true}),
            json!({"do": "remove", "rule": "r0000"}),
        ],
        "try_note_rules" => vec![json!({"page": "p0000", "layout": "cards"})],
        "keep_note_trial" => vec![json!({"keep": true}), json!({"keep": false})],
        "describe_helper" => vec![json!({"helper": "h0000"})],
        "change_helper" => vec![json!({"helper": "h0000", "changes": [{"place": "choices.evening", "value": "60"}]})],
        new => panic!("say here how a chat could ask {new} about a private book"),
    }
}

fn every_turn_tool() -> BTreeSet<&'static str> {
    let every = Offers {
        nothing: false,
        book: true,
        acts: true,
        chats: true,
        passage: true,
        project: false,
        pages: true,
        helpers: true,
    };
    <Tested as Services>::McpTools::turn_names(every).into_iter().collect()
}

fn mint(world: &Space, book: Option<&str>, thread: &str, turn: &str) -> String {
    let asked = TurnFor {
        reader: ANN.into(),
        book: book.map(str::to_owned),
        project: None,
        thread: Some(thread.to_owned()),
        turn: turn.to_owned(),
        live: None,
        drawing: None,
        passage: book.map(|_| "Riverside Tales: Zyra walked past.".to_owned()),
        spoken: false,
        acts: book.is_some(),
        chats: book.is_some(),
        helpers: false,
        result_bytes: None,
    };
    world.api.turns.mint(asked, PLENTY, Box::new(|_| {})).unwrap()
}

async fn turn_calls(world: &Space, token: &str, tool: &str, arguments: &Value) -> Value {
    let params = json!({"name": tool, "arguments": arguments});
    let message = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": params});
    let bearer = format!("Bearer {token}");
    let (_, body) = Box::pin(turn_answer(&world.api, &bearer, message.to_string().as_bytes())).await;
    serde_json::from_str::<Value>(&body.unwrap()).unwrap()["result"].clone()
}

#[tokio::test]
async fn a_running_turn_loses_its_book_at_the_next_call_of_any_tool() {
    let world = library();
    let thread = world.chat_about(ANN, Some(OTHER_BOOK)).await;
    let token = mint(&world, Some(OTHER_BOOK), &thread, "running");
    let told = turn_calls(&world, &token, "read_passage", &json!({})).await;
    assert!(told.to_string().contains("Zyra"), "{told}");
    hide(&world, OTHER_BOOK);
    let never = mint(&world, Some("never-was"), &thread, "never");
    let ways = every_turn_tool()
        .into_iter()
        .flat_map(|tool| turns_ways(tool).into_iter().map(move |way| (tool, way)));
    let own = ["read_passage", "read_conversation"];
    let (own, others): (Vec<_>, Vec<_>) = ways.partition(|(tool, _)| own.contains(tool));
    for (tool, arguments) in own {
        let told = turn_calls(&world, &token, tool, &arguments).await;
        assert_eq!(told["structuredContent"]["error"], "book_not_found", "{tool}: {told}");
        tells_nothing(tool, &told.to_string());
    }
    for (tool, arguments) in others {
        let told = turn_calls(&world, &token, tool, &arguments).await;
        let expected = turn_calls(&world, &never, tool, &arguments).await;
        assert_eq!(told, expected, "{tool} {arguments}");
        tells_nothing(tool, &told.to_string());
    }
}

#[tokio::test]
async fn a_chat_about_another_book_hears_the_same_of_a_private_id_as_of_any_other() {
    let world = library();
    let thread = world.chat(ANN).await;
    hide(&world, OTHER_BOOK);
    let token = mint(&world, Some(BOOK), &thread, "other");
    for tool in ["list_chapters", "recap", "list_notes", "list_chats"] {
        let mut answers = Vec::new();
        for id in [OTHER_BOOK, "never-was"] {
            answers.push(turn_calls(&world, &token, tool, &json!({"book_id": id})).await);
        }
        assert_eq!(answers[0]["structuredContent"]["error"], "book_not_in_turn", "{tool}");
        assert_eq!(answers[0], answers[1], "{tool}");
    }
}

async fn chats_that_tell(world: &Space) -> (String, String) {
    let open = world.chat_about(ANN, None).await;
    let looks = || Step::Call("search_library", json!({}));
    world
        .ask(ANN, &open, "What am I reading?", vec![looks(), say(&[TELLS])])
        .await;
    let quote =
        json!([{"kind": "passage", "label": "Riverside Tales", "book": OTHER_BOOK, "quote": "Zyra walked past"}]);
    let steps = vec![say(&["Zyra is a ferrywoman."])];
    world.ask_with(ANN, &open, "Who is that?", quote.clone(), steps).await;
    let about = world.chat(ANN).await;
    let learned = json!({"text": "Compares it with Riverside Tales by Jory Fenn.", "kind": "view"});
    let steps = vec![looks(), Step::Call("remember", learned), say(&[TELLS])];
    world.ask(ANN, &about, "What else would suit me?", steps).await;
    let steps = vec![say(&["Zyra is like Mara."])];
    world.ask_with(ANN, &about, "And that one?", quote, steps).await;
    (open, about)
}

fn asked(world: &Space) -> String {
    let asked = world.script.asked.lock().unwrap().last().cloned().unwrap();
    format!("{asked:?}")
}

fn look_everywhere(book: bool) -> Vec<Step> {
    let without = ["search_library", "read_conversation"];
    let changes = ["remember", "forget"];
    every_turn_tool()
        .into_iter()
        .filter(|tool| (book && !changes.contains(tool)) || without.contains(tool))
        .flat_map(|tool| {
            turns_ways(tool)
                .into_iter()
                .map(move |arguments| Step::Call(tool, arguments))
        })
        .collect()
}

#[tokio::test]
async fn no_chat_sends_on_what_was_said_of_a_book_before_it_was_private() {
    let world = library();
    let (open, about) = chats_that_tell(&world).await;
    let later = world.chat(ANN).await;
    let steps = look_everywhere(true);
    world.ask(ANN, &later, "Where were we?", steps).await;
    assert!(asked(&world).contains("Riverside"), "{}", asked(&world));
    let told = format!("{:?}", world.script.told.lock().unwrap());
    assert!(told.contains("Riverside") && told.contains("Jory Fenn"), "{told}");

    tokio::time::sleep(Duration::from_millis(5)).await;
    hide(&world, OTHER_BOOK);
    let fresh = world.chat(ANN).await;
    let blank = world.chat_about(ANN, None).await;
    for (thread, book) in [
        (&open, false),
        (&about, true),
        (&later, true),
        (&fresh, true),
        (&blank, false),
        (&open, false),
    ] {
        let steps = look_everywhere(book);
        let answer = world.ask(ANN, thread, "What did we say about books?", steps).await;
        tells_nothing("the request", &asked(&world));
        let told = format!("{:?}", world.script.told.lock().unwrap());
        tells_nothing("a tool", &told);
        assert!(told.contains(BOOK), "other books are still found: {told}");
        assert_eq!(text_of(&answer), "As you like.");
    }
    assert!(asked(&world).contains("What am I reading?"), "their own words stay");
    let page = world.get(ANN, &format!("me/ai/threads/{open}")).await;
    assert!(page.to_string().contains(TELLS), "the reader still sees their chat");
    let shelf = world.space(ANN).await;
    assert!(shelf["known"].to_string().contains("Riverside"), "and their list");

    world.db.execute("DELETE FROM ai_book_policy", []).unwrap();
    world.ask(ANN, &open, "And now?", Vec::new()).await;
    assert!(asked(&world).contains("Riverside"), "a book no longer private is back");
}

#[tokio::test]
async fn what_a_talk_says_after_it_heard_of_the_book_is_not_sent_on() {
    let world = library();
    let thread = world.chat(ANN).await;
    hide(&world, OTHER_BOOK);
    world.ask(ANN, &thread, "And next?", vec![say(&[TELLS])]).await;
    let spoken = "UPDATE ai_message SET elapsed_ms=NULL WHERE role='assistant'";
    assert_eq!(world.db.execute(spoken, []).unwrap(), 1);
    let longest = wordperch_intelligence_api::voice::session::Limits::default().max * 1000;
    let private_for = |time: i64| {
        let asked = "UPDATE ai_book_hidden SET since=(SELECT min(created_at) FROM ai_message)-?";
        assert_eq!(world.db.execute(asked, [time]).unwrap(), 1);
    };
    for within in [0, longest] {
        private_for(within);
        let elsewhere = world.chat(ANN).await;
        for thread in [&thread, &elsewhere] {
            world.ask(ANN, thread, "And then?", look_everywhere(true)).await;
            tells_nothing("a talk that could have begun before", &asked(&world));
        }
    }
    private_for(longest + 1);
    world.ask(ANN, &thread, "Again?", Vec::new()).await;
    assert!(
        asked(&world).contains(TELLS),
        "a talk that began later never heard of it"
    );
}

#[tokio::test]
async fn a_private_books_words_cant_be_asked_about_in_any_chat() {
    let world = library();
    hide(&world, OTHER_BOOK);
    let quote =
        json!([{"kind": "passage", "label": "Riverside Tales", "book": OTHER_BOOK, "quote": "Zyra walked past"}]);
    let before = world.requests();
    for thread in [
        world.chat_about(ANN, None).await,
        world.chat(ANN).await,
        world.chat_about(ANN, Some(OTHER_BOOK)).await,
    ] {
        let answer = world
            .ask_with(ANN, &thread, "Who is that?", quote.clone(), Vec::new())
            .await;
        assert_eq!(answer["parts"][0]["code"], "intelligence_book_private", "{answer}");
        assert_eq!(world.requests(), before, "nothing was sent");
    }
    let thread = world.chat_about(ANN, Some(OTHER_BOOK)).await;
    let answer = world.ask(ANN, &thread, "Who is Zyra?", Vec::new()).await;
    assert_eq!(answer["parts"][0]["code"], "intelligence_book_private", "{answer}");
    assert_eq!(world.requests(), before, "nothing was sent");
}
