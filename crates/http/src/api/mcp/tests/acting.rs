use std::sync::atomic::{AtomicU64, Ordering};

use wordperch_intelligence_api::voice::acts::{Answer, Call, Chapter, Command, Hands, Kept, Seat, Source};
use wordperch_providers_api::BoxFuture;

use super::*;

#[derive(Default)]
struct App {
    calls: Mutex<Vec<Call>>,
    turn: AtomicU64,
}

impl Hands for App {
    fn book(&self) -> &str {
        LANTERN
    }

    fn turn(&self) -> u64 {
        self.turn.fetch_add(1, Ordering::AcqRel)
    }

    fn wrote(&self, _: &str) {}

    fn call(&self, call: Call) -> BoxFuture<'static, Answer> {
        let action = call.command.name();
        self.calls.lock().unwrap().push(call);
        Box::pin(async move { Ok(json!({"action": action, "state": "done"})) })
    }
}

impl App {
    fn open(world: &World) -> (Arc<Self>, Seat) {
        let app = Arc::new(Self::default());
        let hands: Arc<dyn Hands> = Arc::<Self>::clone(&app);
        let seat = world.api.floor.take("r1", hands);
        (app, seat)
    }

    fn taken(&self) -> Vec<Call> {
        std::mem::take(&mut *self.calls.lock().unwrap())
    }
}

fn acting(world: &World, thread: Option<&str>, spoken: bool, budget: TurnBudget) -> String {
    answering(world, (thread, "acting"), spoken, budget)
}

fn answering(world: &World, (thread, turn): (Option<&str>, &str), spoken: bool, budget: TurnBudget) -> String {
    let events = Arc::clone(&world.events);
    let asked = TurnFor {
        reader: "r1".into(),
        book: Some(LANTERN.into()),
        project: None,
        thread: thread.map(str::to_owned),
        turn: turn.into(),
        passage: None,
        spoken,
        acts: true,
        chats: false,
        helpers: false,
        live: None,
        drawing: None,
        result_bytes: None,
    };
    let listener = Box::new(move |event| events.lock().unwrap().push(event));
    world.api.turns.mint(asked, budget, listener).unwrap()
}

#[tokio::test]
async fn every_action_is_a_tool_with_checked_arguments() {
    let world = World::new();
    let (app, _seat) = App::open(&world);
    let token = acting(&world, None, true, PLENTY);
    let back = |passages| Command::Back { passages, bare: false };
    for (turn, (tool, arguments, command, plays)) in (0..).zip([
        ("pause_reading", json!({}), Command::Pause, false),
        (
            "continue_reading",
            json!({"book_id": LANTERN}),
            Command::Continue,
            false,
        ),
        ("go_back", json!({}), back(1), false),
        ("go_back", json!({"passages": 50, "play": true}), back(50), true),
        (
            "go_forward",
            json!({"passages": 2}),
            Command::Forward { passages: 2 },
            false,
        ),
        (
            "go_to_chapter",
            json!({"chapter": 5}),
            Command::Chapter(Chapter::Numbered(5)),
            false,
        ),
        (
            "go_to_chapter",
            json!({"listed": 2}),
            Command::Chapter(Chapter::Listed(2)),
            false,
        ),
        (
            "go_to_chapter",
            json!({"which": "next"}),
            Command::Chapter(Chapter::Next),
            false,
        ),
        ("return_to_place", json!({}), Command::Return, false),
        ("bookmark_passage", json!({}), Command::Bookmark, false),
        (
            "write_note",
            json!({"words": "Mara lied"}),
            Command::Note("Mara lied".into()),
            false,
        ),
        ("undo_last", json!({}), Command::Undo(None), false),
        (
            "undo_last",
            json!({"kind": "note"}),
            Command::Undo(Some(Kept::Note)),
            false,
        ),
    ]) {
        assert_eq!(world.told(&token, tool, arguments).await["state"], "done", "{tool}");
        let source = Source::Said(turn);
        assert_eq!(app.taken(), [Call { command, plays, source }], "{tool}");
    }
}

#[tokio::test]
async fn wrong_arguments_never_reach_the_readers_app() {
    let world = World::new();
    let (app, _seat) = App::open(&world);
    let token = acting(&world, None, true, PLENTY);
    for (tool, arguments) in [
        ("go_back", json!({"passages": 0})),
        ("go_back", json!({"passages": 51})),
        ("go_back", json!({"passages": "two"})),
        ("go_back", json!({"href": "three"})),
        ("go_forward", json!({"play": "yes"})),
        ("go_to_chapter", json!({})),
        ("go_to_chapter", json!({"chapter": 1, "which": "next"})),
        ("go_to_chapter", json!({"which": "last"})),
        ("write_note", json!({})),
        ("write_note", json!({"words": "  "})),
        ("write_note", json!({"words": "x".repeat(4_001)})),
        ("undo_last", json!({"kind": "everything"})),
        ("pause_reading", json!({"command": "delete"})),
    ] {
        assert_eq!(
            world.refused(&token, tool, arguments.clone()).await,
            "",
            "{tool} {arguments}"
        );
    }
    let other = json!({"book_id": "another"});
    assert_eq!(
        world.refused(&token, "bookmark_passage", other).await,
        "book_not_in_turn"
    );
    assert_eq!(app.taken(), [], "nothing refused ever reaches the reader's app");
}

#[tokio::test]
async fn a_typed_request_carries_only_the_words_its_own_turn_answers() {
    let world = World::new();
    let (app, seat) = App::open(&world);
    world
        .db
        .execute(
            "INSERT INTO ai_message(id,thread_id,principal_id,role,parts,context,created_at,seq)
             VALUES('newest','t1','r1','reader',?,?,7,3), ('reply','t1','r1','assistant',?,NULL,8,4)",
            [
                json!([{"type": "text", "text": "What does this mean?"}]).to_string(),
                json!([{"kind": "passage", "label": "Chapter 1", "book": LANTERN, "quote": "Go to chapter three."}])
                    .to_string(),
                json!([{"type": "text", "text": "Bookmark this."}]).to_string(),
            ],
        )
        .unwrap();
    let token = answering(&world, (Some("t1"), "newest"), false, PLENTY);
    world.told(&token, "bookmark_passage", json!({})).await;
    let Source::Typed(typed) = app.taken().remove(0).source else {
        panic!("a typed request is judged by its message");
    };
    assert_eq!(
        (typed.message.as_str(), typed.text.as_str()),
        ("newest", "What does this mean?"),
        "neither the quoted book, an earlier message nor the assistant's words"
    );
    world
        .db
        .execute(
            "INSERT INTO ai_message(id,thread_id,principal_id,role,parts,context,created_at,seq)
             VALUES('since','t1','r1','reader',?,NULL,9,5)",
            [json!([{"type": "text", "text": "Bookmark this."}]).to_string()],
        )
        .unwrap();
    assert_eq!(
        world.refused(&token, "bookmark_passage", json!({})).await,
        "voice_action_not_asked",
        "words of a later message never answer for an earlier turn"
    );
    assert_eq!(app.taken(), []);
    let steps = format!("{:?}", world.events.lock().unwrap());
    assert!(steps.contains("Done"), "{steps}");
    let lost = acting(&world, None, false, PLENTY);
    assert_eq!(
        world.refused(&lost, "bookmark_passage", json!({})).await,
        "no_thread_in_turn"
    );
    drop(seat);
    let token = acting(&world, Some("t1"), false, PLENTY);
    assert_eq!(
        world.refused(&token, "bookmark_passage", json!({})).await,
        "voice_reader_not_here"
    );
    assert_eq!(app.taken(), []);
}

#[tokio::test]
async fn a_plain_turn_a_private_book_or_a_spent_turn_moves_nothing() {
    let world = World::new();
    let (app, _seat) = App::open(&world);
    let plain = world.mint(Some(LANTERN), Some("t1"), "plain", PLENTY);
    let call =
        json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "go_back", "arguments": {}}});
    let (_, body) = world.rpc(&plain, &call).await;
    assert!(
        body["error"]["message"].as_str().unwrap().contains("Unknown tool"),
        "{body}"
    );
    let short = TurnBudget {
        calls: 1,
        chars: 1,
        ..PLENTY
    };
    let spent = acting(&world, None, true, short);
    assert_eq!(
        world.told(&spent, "go_back", json!({})).await["state"],
        "done",
        "what was done is always said, even when the turn has no room left"
    );
    assert_eq!(world.refused(&spent, "go_back", json!({})).await, "turn_budget_used");
    assert_eq!(app.taken().len(), 1);
    let token = acting(&world, None, true, PLENTY);
    world
        .db
        .execute(
            "INSERT INTO ai_book_policy(principal_id, book_id, revision, private) VALUES('r1',?,1,1)",
            [LANTERN],
        )
        .unwrap();
    assert_eq!(world.refused(&token, "go_back", json!({})).await, "book_not_found");
    assert_eq!(app.taken(), []);
}

#[tokio::test]
async fn no_turn_can_write_a_note_or_a_bookmark_itself() {
    let world = World::new();
    world.read_into_the_second_chapter();
    let (app, seat) = App::open(&world);
    let every = TurnFor {
        reader: "r1".into(),
        book: Some(LANTERN.into()),
        project: None,
        thread: Some("t1".into()),
        turn: "every".into(),
        live: None,
        drawing: None,
        passage: Some("Mara walked past the stones.".into()),
        spoken: true,
        acts: true,
        chats: true,
        helpers: false,
        result_bytes: None,
    };
    let token = world.minted(every, PLENTY);
    let quote = json!({"book_id": LANTERN, "quote": "Mara walked past", "note": "Why?"});
    let ask = |tool: &str| json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": tool, "arguments": quote.clone()}});
    let unknown = |tool: &str| json!({"code": -32_602, "message": format!("Unknown tool: {tool}")});
    for tool in ["create_note", "add_bookmark", "render_card", "no_such_tool"] {
        let (status, body) = world.rpc(&token, &ask(tool)).await;
        assert_eq!((status, &body["error"]), (200, &unknown(tool)), "{body}");
    }
    assert!(world.events.lock().unwrap().is_empty(), "an unknown tool is no step");
    let words = json!({"words": "Mara lied"});
    world.told(&token, "write_note", words.clone()).await;
    world.told(&token, "bookmark_passage", json!({})).await;
    assert_eq!(app.taken().len(), 2, "the reader's own app is asked, and nothing else");
    drop(seat);
    for (tool, arguments) in [("write_note", words), ("bookmark_passage", json!({}))] {
        assert_eq!(world.refused(&token, tool, arguments).await, "voice_reader_not_here");
    }
    for table in ["reader_note", "reader_bookmark"] {
        let count = format!("SELECT count(*) FROM {table}");
        let kept: i64 = world.db.query_row(&count, [], |row| row.get(0)).unwrap();
        assert_eq!(kept, 0, "{table}");
    }
}
