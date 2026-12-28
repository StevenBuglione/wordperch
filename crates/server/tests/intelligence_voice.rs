#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::print_stderr,
    reason = "tests stop at the first failure, and the delay tests print what they measured"
)]

#[path = "intelligence_voice/actions.rs"]
mod actions;
#[path = "intelligence_voice/agents.rs"]
mod agents;
#[path = "../../../plugins/contract-fixtures/codex.rs"]
mod app_server;
#[path = "intelligence_voice/asking.rs"]
mod asking;
#[path = "intelligence_voice/behind.rs"]
mod behind;
#[path = "intelligence_voice/chapters.rs"]
mod chapters;
#[path = "intelligence_voice/delay.rs"]
mod delay;
#[path = "intelligence_voice/early.rs"]
mod early;
#[path = "../../../plugins/samples/hello-talk/src/service.rs"]
mod hello_talk;
#[path = "intelligence_voice/helped.rs"]
mod helped;
#[path = "intelligence_voice/keeping.rs"]
mod keeping;
#[path = "intelligence_voice/large_book.rs"]
mod large_book;
#[path = "intelligence_voice/live.rs"]
mod live;
#[path = "intelligence_voice/purposeful.rs"]
mod purposeful;
#[path = "intelligence_voice/real_containers.rs"]
mod real_containers;
#[path = "intelligence_voice/samples.rs"]
mod samples;
#[path = "intelligence_voice/sessions.rs"]
mod sessions;
#[path = "support/shelf.rs"]
mod shelf;
#[path = "intelligence_voice/together.rs"]
mod together;
#[path = "intelligence_voice/turns.rs"]
mod turns;
#[path = "support/why.rs"]
mod why;
#[path = "intelligence_voice/world.rs"]
mod world;

use std::time::Duration;

use serde_json::{Value, json};
use wordperch_intelligence::voice::session::Limits;
use wordperch_intelligence::voice::{self, Incoming, Outgoing};
use wordperch_intelligence_api::voice::NO_SUCH_AGENT;
use wordperch_providers::codex;
use wordperch_providers::{AccountProvider as _, Disconnection};
use wordperch_server::Domains;
use wordperch_voice_api::checks;

use world::{PASSAGE, THREAD, base64, conversation, note, opened, reply, run, world};

#[tokio::test]
async fn a_spoken_question_is_heard_answered_and_ends_with_a_receipt() {
    let world = world().await;
    world.link().await;
    world.engine.queue(&world.image, conversation());
    let mut device = world.talk("ann", Limits::default()).await;
    assert_eq!(device.json().await, json!({"type": "connected"}));
    device.say(json!({"type": "listen"})).await;
    device.to.send(Incoming::Binary(vec![0; 1_920])).await.unwrap();
    assert_eq!(
        device.json().await,
        json!({"type": "heard", "text": "Who keeps the key?", "final": true})
    );
    assert_eq!(
        device.json().await,
        json!({"type": "answer", "text": "Jory keeps the key.", "final": true})
    );
    assert_eq!(device.next().await, Outgoing::Binary(vec![3; 960]));
    device.say(json!({"type": "end"})).await;
    device.ended("ended").await;
    device.session.await.unwrap();

    let sent = world.sent();
    let methods: Vec<&str> = sent.iter().filter_map(|p| p["method"].as_str()).collect();
    assert_eq!(
        methods,
        [
            "initialize",
            "initialized",
            "account/read",
            "thread/start",
            "thread/realtime/start",
            "thread/realtime/appendAudio",
            "thread/realtime/stop"
        ]
    );
    let start = &sent[4]["params"];
    assert_eq!(start["threadId"], THREAD);
    assert_eq!(start["outputModality"], "audio");
    assert_eq!(start["clientManagedHandoffs"], false);
    assert_eq!(start["prompt"], voice::instructions(&[], true, "en"));
    let told = start["prompt"].as_str().unwrap();
    assert!(
        told.contains("so speak English until they use another language"),
        "{told}"
    );
    let context = format!("The reader is reading The Lighthouse. The passage they have read up to:\n\n{PASSAGE}");
    assert_eq!(start["initialItems"], json!([{"role": "developer", "text": context}]));
    let audio = &sent[5]["params"]["audio"];
    assert_eq!(
        (
            audio["sampleRate"].as_i64(),
            audio["numChannels"].as_i64(),
            audio["samplesPerChannel"].as_i64()
        ),
        (Some(24_000), Some(1), Some(960))
    );
    assert_eq!(audio["data"], base64(&[0; 1_920]));
    let manifest: Value =
        serde_json::from_str(include_str!("../../../plugins/contract-fixtures/wordperch-codex.json")).unwrap();
    let arguments = manifest["harness"]["conversation"]["arguments"].as_array().unwrap();
    let created = world.engine.created();
    let wanted: Vec<&Value> = arguments.iter().filter(|argument| argument.is_string()).collect();
    let ran = |made: &Value| {
        let command = made["Cmd"].as_array();
        command.is_some_and(|command| wanted.iter().all(|argument| command.contains(argument)))
    };
    assert!(created.iter().any(ran), "{created:?}");

    let receipt = world.operation();
    assert_eq!(
        receipt,
        (
            "voice".into(),
            "ChatGPT voice".into(),
            "completed".into(),
            "allowance".into()
        )
    );
    assert_eq!(world.task(), ("talk".into(), "done".into(), None));
    assert!(world.engine.volumes().is_empty(), "the step's volume is removed");
    assert_eq!(world.vault.state("ann").await.as_deref(), Some("linked"));
}

#[tokio::test]
async fn speech_outside_a_window_and_muted_answers_are_dropped() {
    let world = world().await;
    world.link().await;
    let transcript = opened("chatgpt")
        .input()
        .stdout(&reply(5, &json!({})))
        .stdout(&note(
            "transcript/delta",
            &json!({"threadId": THREAD, "role": "assistant", "delta": "Jory"}),
        ))
        .stdout(&note(
            "transcript/delta",
            &json!({"threadId": "other", "role": "user", "delta": "ignored"}),
        ))
        .stdout(&note(
            "transcript/delta",
            &json!({"threadId": THREAD, "role": "user", "delta": "Who"}),
        ))
        .input()
        .stdout(&reply(6, &json!({})));
    world.engine.queue(&world.image, transcript);
    let mut device = world.talk("ann", Limits::default()).await;
    assert_eq!(device.json().await, json!({"type": "connected"}));
    device.to.send(Incoming::Binary(vec![0; 1_920])).await.unwrap();
    device.say(json!({"type": "cancel"})).await;
    device
        .say(json!({"type": "text", "text": "  Who keeps the key?  "}))
        .await;
    assert_eq!(
        device.json().await,
        json!({"type": "answer", "text": "Jory", "final": false})
    );
    assert_eq!(
        device.json().await,
        json!({"type": "heard", "text": "Who", "final": false})
    );
    device.say(json!({"type": "end"})).await;
    device.ended("ended").await;
    let text = world
        .sent()
        .into_iter()
        .find(|p| p["method"] == "thread/realtime/appendText")
        .unwrap();
    assert_eq!(
        text["params"],
        json!({"threadId": THREAD, "text": "Who keeps the key?", "role": "user"})
    );
    assert!(
        !world
            .sent()
            .iter()
            .any(|p| p["method"] == "thread/realtime/appendAudio")
    );
}

#[tokio::test]
async fn a_revoked_sign_in_drops_the_session_and_asks_to_sign_in_again() {
    let world = world().await;
    world.link().await;
    let transcript = opened("chatgpt").stdout(&note(
        "error",
        &json!({"threadId": THREAD, "message": "unexpected status 401 Unauthorized: Your refresh token was revoked."}),
    ));
    world.engine.queue(&world.image, transcript);
    let mut device = world.talk("ann", Limits::default()).await;
    assert_eq!(device.json().await, json!({"type": "connected"}));
    assert_eq!(
        device.json().await,
        json!({"type": "dropped", "code": "signed_out", "reason": codex::SIGNED_OUT})
    );
    device.ended("dropped").await;
    assert_eq!(
        world.task(),
        ("talk".into(), "failed".into(), Some("codex_voice_dropped".into()))
    );
    assert_eq!(world.operation().2, "completed");
    for _ in 0..200 {
        if world.vault.state("ann").await.as_deref() == Some("needs_relink") {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the sign-in was never marked");
}

#[tokio::test]
async fn stop_in_activity_ends_the_session() {
    let world = world().await;
    world.link().await;
    world
        .engine
        .queue(&world.image, opened("chatgpt").input().stdout(&reply(5, &json!({}))));
    let mut device = world.talk("ann", Limits::default()).await;
    assert_eq!(device.json().await, json!({"type": "connected"}));
    let running = world.tasks.list("ann").unwrap().running;
    assert_eq!(running.len(), 1);
    let task = &running[0];
    assert_eq!(task.provider.as_ref().map(|p| p.label.as_str()), Some("ChatGPT voice"));
    world.tasks.cancel("ann", &task.id).unwrap();
    device.ended("stopped").await;
    assert_eq!(world.task(), ("talk".into(), "stopped".into(), None));
}

#[tokio::test]
async fn a_window_closes_unheard_and_a_quiet_session_ends() {
    let world = world().await;
    world.link().await;
    world
        .engine
        .queue(&world.image, opened("chatgpt").input().stdout(&reply(5, &json!({}))));
    let limits = Limits {
        max: 60,
        idle: 3,
        listen: 1,
        recheck: 10,
        quiet: 10,
    };
    let mut device = world.talk("ann", limits).await;
    assert_eq!(device.json().await, json!({"type": "connected"}));
    device.say(json!({"type": "listen"})).await;
    assert_eq!(device.json().await, json!({"type": "heard", "text": "", "final": true}));
    device.ended("idle").await;
}

#[tokio::test]
async fn a_signed_out_or_other_account_is_refused_before_anything_is_sent() {
    let world = world().await;
    let mut device = world.talk("ann", Limits::default()).await;
    assert_eq!(
        device.json().await,
        json!({"type": "denied", "code": "signed_out", "reason": codex::SIGNED_OUT})
    );
    assert_eq!(device.next().await, Outgoing::Close(1008, "signed_out".into()));
    assert_eq!(world.operation().2, "refused");
    assert_eq!(world.engine.containers(), 0);

    world.link().await;
    world.engine.queue(&world.image, opened("apiKey"));
    run(&world.store, "DELETE FROM ai_operation");
    let mut device = world.talk("ann", Limits::default()).await;
    assert_eq!(device.json().await["code"], "signed_out");
    assert_eq!(world.operation().2, "refused");
}

#[tokio::test]
async fn only_the_operator_with_the_voice_on_may_talk() {
    let world = world().await;
    let settings = wordperch_providers::settings::Settings::of::<wordperch_intelligence::Intelligence>();
    let refusal = |reader: &str| {
        let read = |db: &rusqlite::Connection| codex::voice_refusal(settings, db, reader);
        world.store.read(read).unwrap()
    };
    assert_eq!(refusal("ann"), None);
    assert_eq!(refusal("bob").map(|r| r.code), Some("codex_operator_only"));
    run(
        &world.store,
        "UPDATE server_setting SET value='false' WHERE name='ai.codex_voice'",
    );
    let off = refusal("ann").unwrap();
    assert_eq!((off.code, off.words.as_str()), ("codex_voice_off", codex::OFF));
}

#[tokio::test]
async fn turning_the_voice_or_the_account_off_ends_the_call_that_is_running() {
    for switch in [
        "UPDATE server_setting SET value='false' WHERE name='ai.codex_voice'",
        "UPDATE server_setting SET value='bob' WHERE name='ai.codex_operator'",
        "DELETE FROM server_setting WHERE name='ai.codex_operator'",
    ] {
        let world = world().await;
        world.link().await;
        let stops_when_asked = opened("chatgpt").input().stdout(&reply(5, &json!({}))).input();
        world.engine.queue(&world.image, stops_when_asked);
        let mut device = world.talk("ann", Limits::default()).await;
        assert_eq!(device.json().await, json!({"type": "connected"}));
        run(&world.store, switch);
        assert_eq!(device.json().await["code"], "voice_agent_not_found", "{switch}");
        device.ended("dropped").await;
        let sent = world.sent().len();
        let mut again = world.talk("ann", Limits::default()).await;
        assert_eq!(again.json().await["type"], "denied", "{switch}");
        assert_eq!(world.sent().len(), sent, "nothing more went to ChatGPT: {switch}");
        early::until("its container is gone", || world.engine.containers() == 0).await;
    }
}

#[tokio::test]
async fn turning_chatgpts_plugin_off_ends_the_call_that_is_running() {
    let world = world().await;
    world.link().await;
    let stops_when_asked = opened("chatgpt").input().stdout(&reply(5, &json!({}))).input();
    world.engine.queue(&world.image, stops_when_asked);
    let mut device = world.talk("ann", Limits::default()).await;
    assert_eq!(device.json().await, json!({"type": "connected"}));
    world.plugins.on.lock().unwrap().clear();
    assert_eq!(
        device.json().await,
        json!({"type": "dropped", "code": "voice_agent_not_found", "reason": NO_SUCH_AGENT})
    );
    device.ended("dropped").await;
    early::until("its container is gone", || world.engine.containers() == 0).await;
}

#[tokio::test]
async fn signing_out_of_chatgpt_on_another_device_ends_the_call_and_the_sign_in() {
    let world = world().await;
    world.link().await;
    let stops_when_asked = opened("chatgpt").input().stdout(&reply(5, &json!({}))).input();
    world.engine.queue(&world.image, stops_when_asked);
    let mut device = world.talk("ann", Limits::default()).await;
    assert_eq!(device.json().await, json!({"type": "connected"}));
    let leaving = world.provider.disconnect("ann");
    let told = async {
        assert_eq!(
            device.json().await,
            json!({"type": "dropped", "code": "signed_out", "reason": codex::SIGNED_OUT})
        );
        device.ended("dropped").await;
    };
    let (left, ()) = tokio::join!(leaving, told);
    assert_eq!(left.unwrap(), Disconnection::Removed);
    early::until("its container is gone", || world.engine.containers() == 0).await;
    let mut again = world.talk("ann", Limits::default()).await;
    assert_eq!(again.json().await["code"], "signed_out");
}

#[tokio::test]
async fn the_passage_is_taken_from_what_the_reader_has_read() {
    let world = world().await;
    run(
        &world.store,
        "INSERT INTO reading_edition(id, series_id, source_sha256, text_version) VALUES('e1', 'b1', 'x', 'wp-epub-text-1');
                 INSERT INTO reading_resource(edition_id, href, text, sha256)
                   VALUES('e1', 'c1.xhtml', 'Alpha one.\n\nBeta two.\n\nGamma three.\n\nDelta four.', 'h');
                 INSERT INTO reading_block(edition_id, id, href, spine_index, start_utf16, end_utf16, sha256) VALUES
                   ('e1', 'p1', 'c1.xhtml', 0, 0, 10, 'h'), ('e1', 'p2', 'c1.xhtml', 0, 12, 21, 'h'),
                   ('e1', 'p3', 'c1.xhtml', 0, 23, 35, 'h'), ('e1', 'p4', 'c1.xhtml', 0, 37, 48, 'h');
                 INSERT INTO confirmed_reading_range VALUES('ann', 'e1', 'c1.xhtml', 0, 35);",
    );
    let passage = |book: &str, offset: i32| {
        world
            .store
            .read(|db| voice::passage::<Domains>(db, "ann", book, "c1.xhtml", offset))
            .map_err(|e| e.to_string())
    };
    assert_eq!(passage("b1", 30).unwrap(), "Alpha one.\n\nBeta two.\n\nGamma three.");
    assert_eq!(passage("b1", 14).unwrap(), "Alpha one.\n\nBeta two.");
    for page in [35, 40] {
        assert_eq!(
            passage("b1", page).unwrap(),
            "Alpha one.\n\nBeta two.\n\nGamma three.",
            "the open page isn't read yet, so only what comes before it is told"
        );
    }
    assert_eq!(passage("b1", 4_000).unwrap_err(), "passage_out_of_reach");
    run(&world.store, "DELETE FROM confirmed_reading_range");
    assert_eq!(passage("b1", 0).unwrap(), "", "a book that was only just opened");
    run(
        &world.store,
        "INSERT INTO reading_resource(edition_id, href, text, sha256) VALUES('e1', 'cover.xhtml', '', 'h')",
    );
    let cover = world
        .store
        .read(|db| voice::passage::<Domains>(db, "ann", "b1", "cover.xhtml", 0));
    assert_eq!(cover.unwrap(), "", "a cover that is only a picture");
    assert_eq!(passage("b2", 0).unwrap_err(), "book_not_prepared");
    run(
        &world.store,
        "INSERT INTO ai_book_policy(principal_id, book_id, revision, private) VALUES('ann','b1',1,1)",
    );
    assert_eq!(passage("b1", 30).unwrap_err(), "book_private");
}

#[tokio::test]
async fn the_everyday_record_says_why_a_talk_with_chatgpt_ended_or_never_began() {
    let world = world().await;
    world.link().await;
    let broken = json!({"threadId": THREAD, "message": PASSAGE});
    let transcript = opened("chatgpt").stdout(&note("error", &broken));
    world.engine.queue(&world.image, transcript);
    let mut device = world.talk("ann", Limits::default()).await;
    assert_eq!(device.json().await, json!({"type": "connected"}));
    assert_eq!(device.json().await["type"], "dropped");
    device.ended("dropped").await;
    device.session.await.unwrap();
    let ended = why::everyday_turn();

    world.engine.queue(&world.image, opened("apiKey"));
    let mut device = world.talk("ann", Limits::default()).await;
    assert_eq!(device.json().await["type"], "denied");
    device.session.await.unwrap();
    let refused = why::everyday_turn();

    for (turn, reason, form) in [
        (&ended, "reported_failure", "thread/realtime/error"),
        (&refused, "another_sign_in", "result"),
    ] {
        assert_eq!(turn["gen_ai.operation.name"], "talk");
        let told = why::why(turn);
        assert_eq!(
            told[1..4],
            [Some(reason), Some(form), Some("wordperch-codex")],
            "{turn:?}"
        );
        assert!(told[4].is_some() && told[5].is_some(), "{turn:?}");
        assert!(!format!("{turn:?}").contains("lighthouse"), "{turn:?}");
    }
}
