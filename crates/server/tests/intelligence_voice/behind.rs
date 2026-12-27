use std::sync::Arc;
use std::time::Instant;

use serde_json::{Value, json};
use wordperch_intelligence::voice::{self, Incoming};
use wordperch_testkit::engine::Transcript;
use wordperch_testkit::turns::{ADDRESS, TOKEN};

use crate::actions::{library, reading};
use crate::sessions::until;
use crate::world::{BRIEF, Device, THREAD, World, line, note, opened, reply, run};

fn said(role: &str, text: &str, done: bool) -> String {
    let (kind, field) = if done { ("done", "text") } else { ("delta", "delta") };
    let mut params = json!({"threadId": THREAD, "role": role});
    params[field] = json!(text);
    note(&format!("transcript/{kind}"), &params)
}

fn turn(event: &str, id: &str, status: &str) -> String {
    let params = json!({"threadId": THREAD, "turn": {"id": id, "status": status}});
    line(&json!({"method": format!("turn/{event}"), "params": params}))
}

fn tool(name: &str) -> String {
    let item = json!({"type": "mcpToolCall", "id": "call-1", "server": "wordperch", "tool": name});
    line(&json!({"method": "item/started", "params": {"threadId": THREAD, "turnId": "turn-1", "item": item}}))
}

fn thinks(delta: &str) -> String {
    let params = json!({"threadId": THREAD, "turnId": "turn-1", "itemId": "r1", "summaryIndex": 0, "delta": delta});
    line(&json!({"method": "item/reasoning/summaryTextDelta", "params": params}))
}

fn raw(delta: &str) -> String {
    let params = json!({"threadId": THREAD, "turnId": "turn-1", "itemId": "r1", "contentIndex": 0, "delta": delta});
    line(&json!({"method": "item/reasoning/textDelta", "params": params}))
}

fn spent(input: u32, output: u32) -> String {
    let usage = json!({"total": {"inputTokens": input, "outputTokens": output}});
    let params = json!({"threadId": THREAD, "turnId": "turn-1", "tokenUsage": usage});
    line(&json!({"method": "thread/tokenUsage/updated", "params": params}))
}

fn show(world: &World, words: &str) -> Result<String, &'static str> {
    let live = world.turns.opened().remove(0).live.unwrap();
    let picture = json!({"picture": "line", "kind": "passage", "quote": words});
    live.call("show", &picture.to_string()).map_err(|unmet| unmet.reason)
}

fn unread(world: &World) -> [Result<String, &'static str>; 2] {
    let live = world.turns.opened().remove(0).live.unwrap();
    let ties = json!({"picture": "ties", "kind": "ties", "nodes": [{"name": "Alpha"}, {"name": "Epsilon"}],
        "links": [{"from": "Alpha", "to": "Epsilon"}]});
    let edge = json!({"picture": "edge", "kind": "edge", "names": ["Epsilon"]});
    [ties, edge].map(|picture| live.call("show", &picture.to_string()).map_err(|unmet| unmet.reason))
}

async fn sound(device: &Device) {
    device.to.send(Incoming::Binary(vec![0; 1_920])).await.unwrap();
}

fn transcript() -> Transcript {
    opened("chatgpt")
        .input()
        .stdout(&reply(5, &json!({})))
        .stdout(&said("user", "What comes after Alpha?", true))
        .stdout(&said("assistant", "Let me look. ", false))
        .stdout(&turn("started", "turn-1", "inProgress"))
        .stdout(&raw("Alpha raw. "))
        .stdout(&thinks("Alpha came "))
        .stdout(&thinks("first. Then Epsilon. "))
        .stdout(&tool("search_book"))
        .input()
        .stdout(&said("assistant", "Beta does.", false))
        .stdout(&spent(900, 40))
        .stdout(&turn("completed", "turn-1", "completed"))
        .stdout(&said("assistant", "Let me look. Beta does.", true))
        .stdout(&said("user", "And after that?", true))
        .stdout(&turn("started", "turn-2", "inProgress"))
        .input()
        .stdout(&said("user", "Wait", false))
        .input()
        .stdout(&reply(6, &json!({})))
}

fn the_agent_was_asked_as_the_reader(world: &World) {
    let sent = world.sent();
    let params = |method: &str| -> Vec<&Value> {
        let named = sent.iter().filter(|line| line["method"] == method);
        named.map(|line| &line["params"]).collect()
    };
    assert_eq!(
        params("turn/interrupt"),
        [&json!({"threadId": THREAD, "turnId": "turn-2"})]
    );
    let start = params("thread/realtime/start")[0];
    assert_eq!(
        (&start["clientManagedHandoffs"], &start["codexResponseHandoffMode"]),
        (&json!(false), &json!("commentary"))
    );
    let doing = voice::Doing {
        acts: true,
        draws: voice::Draws::Often,
        pages: false,
    };
    let told = start["realtimeStartInstructions"].as_str().unwrap();
    assert!(!told.contains(BRIEF) && told.contains("follow them"));
    assert_eq!(
        params("thread/start")[0]["baseInstructions"],
        voice::work(doing, "en", None, Some(BRIEF))
    );
    let command = world
        .engine
        .created()
        .iter()
        .map(|made| made["Cmd"].to_string())
        .collect::<String>();
    assert!(
        command.contains(ADDRESS) && command.contains(TOKEN),
        "the agent reaches WordPerch's tools"
    );
    let asked = world.turns.opened().remove(0);
    assert_eq!(
        (asked.reader.as_str(), asked.book.as_deref(), asked.spoken),
        ("ann", Some("b1"), true)
    );
    assert_eq!(world.turns.closed(), [TOKEN]);
    let counted: (i64, i64) = crate::world::query(&world.store, |db| {
        db.query_row("SELECT input_units, output_units FROM ai_operation", [], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })
    });
    assert_eq!(counted, (900, 40), "the reader's plan pays for the agent's work");
}

#[tokio::test]
async fn the_chats_agent_works_behind_the_voice_and_the_reader_can_talk_over_both() {
    let world = library().await;
    run(
        &world.store,
        "UPDATE reading_resource SET text='Chapter One' || char(10) || 'Alpha one came first' WHERE href='c1.xhtml';
         UPDATE reading_block SET end_utf16=32 WHERE id='p2';
         DELETE FROM reading_block WHERE id='p3';",
    );
    world.link().await;
    world.engine.queue(&world.image, transcript());
    let agent = Arc::new(world.provider.voice().await.in_band());
    let mut device = world.shown(agent, reading(14));
    let connected = device.json().await;
    assert_eq!((&connected["shows"], &connected["actions"]), (&json!(true), &json!([])));
    device.say(json!({"type": "listen"})).await;
    sound(&device).await;
    let working = until(&mut device, "working").await.pop().unwrap();
    assert_eq!(working["on"], true);
    let thinking = until(&mut device, "thinking").await.pop().unwrap();
    assert_eq!(
        thinking,
        json!({"type": "thinking", "text": "Alpha came first.", "source": "summary"}),
        "Codex's summary, never its raw reasoning, and nothing unread"
    );

    let asked = Instant::now();
    assert_eq!(show(&world, "Alpha one came first"), Ok("It's shown.".to_owned()));
    let picture = until(&mut device, "show").await.pop().unwrap();
    eprintln!(
        "a picture reached the app {:?} after the agent drew it",
        asked.elapsed()
    );
    assert_eq!(
        (&picture["source"], &picture["place"]["href"]),
        (&json!("quoted"), &json!("c1.xhtml"))
    );
    assert_eq!(
        show(&world, "Epsilon five Chapter Three"),
        Err("quote_not_found"),
        "not read yet"
    );
    assert_eq!(
        unread(&world),
        [Err("past_the_readers_place"), Err("invalid_picture")],
        "a name from the next chapter, and the edge of a book whose chapters have no numbers"
    );

    sound(&device).await;
    let frames = until(&mut device, "working").await;
    assert_eq!(frames.last().unwrap()["on"], false);
    assert!(
        frames.iter().all(|frame| !frame.to_string().contains("Epsilon")),
        "nothing unread reached the app"
    );
    let frames = until(&mut device, "working").await;
    assert_eq!(frames.last().unwrap()["on"], true, "the second question");
    sound(&device).await;
    let frames = until(&mut device, "working").await;
    assert_eq!(frames.last().unwrap()["on"], false, "talked over");
    assert!(
        show(&world, "Alpha one came first").is_err(),
        "a stopped turn draws nothing"
    );
    device.say(json!({"type": "end"})).await;
    let ended = until(&mut device, "ended").await.pop().unwrap();
    assert_eq!((&ended["reason"], &ended["turns"]), (&json!("ended"), &json!(2)));
    device.session.await.unwrap();
    the_agent_was_asked_as_the_reader(&world);
}
