use std::sync::{Arc, Mutex};

use serde_json::json;
use wordperch_providers::{Draft, TaskRequest};

use crate::*;

fn thought(text: &str) -> String {
    line(
        &json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "ses_5eed",
        "update": {"sessionUpdate": "agent_thought_chunk", "content": {"type": "text", "text": text}}}}),
    )
}

async fn told(prose: bool, answer: &str) -> (Draft, Vec<(String, bool)>) {
    let world = world().await;
    let answered = generation();
    world.engine.script(&id(RELAY), relay(&[completion(&answered, 200)]));
    let turn = [
        thought("Reading "),
        thought("the excerpt"),
        chunk(answer),
        reply(2, &json!({"stopReason": "end_turn"})),
    ];
    world
        .engine
        .script(&id(OPENCODE), agent(&session(&[&pinned()], &pinned()), &turn));
    let record = router::record(&answered, MODEL, 120, 30, "0");
    world.stand_in.queue("/generation", 200, &record);
    let mut request = explain();
    if prose {
        request = TaskRequest::new("ann", "ask", vec![PASSAGE.into()]);
        request.question = Some("Why does Elinor go so early?".into());
        request.prose = true;
    }
    let heard = Arc::new(Mutex::new(Vec::new()));
    let pieces = Arc::clone(&heard);
    request.on_reasoning = Arc::new(move |text: &str, summary: bool| {
        pieces.lock().unwrap().push((text.to_owned(), summary));
    });
    let result = world.provider().run(request).await.unwrap();
    let heard = heard.lock().unwrap().clone();
    (result.draft, heard)
}

#[tokio::test]
async fn a_chat_shows_what_openrouters_model_thinks_as_it_arrives() {
    let (draft, heard) = told(true, "The letter asked her to [1].").await;
    assert!(
        matches!(&draft, Draft::Prose { text, .. } if text == "The letter asked her to [1]."),
        "{draft:?}"
    );
    assert_eq!(heard, ["Reading ", "the excerpt"].map(|text| (text.to_owned(), false)));
}

#[tokio::test]
async fn only_a_chat_shows_openrouters_thinking() {
    let grounded = json!({"meaning": "Elinor goes early.", "evidence": "walked to the harbour at dawn"});
    let (_, heard) = told(false, &grounded.to_string()).await;
    assert_eq!(heard, []);
}
