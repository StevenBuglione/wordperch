use std::sync::Mutex;

use super::super::*;

type Told = Arc<Mutex<Vec<(String, bool)>>>;

fn streamed(event: &Value) -> Value {
    json!({"type": "stream_event", "session_id": "s-5eedc000", "parent_tool_use_id": null, "uuid": "u1", "event": event})
}

fn thinking(text: &str) -> Value {
    let delta = json!({"type": "thinking_delta", "thinking": text});
    streamed(&json!({"type": "content_block_delta", "index": 0, "delta": delta}))
}

fn answered(output: &Value) -> String {
    let whole = events("claude-sonnet-5-6", output);
    let mut lines: Vec<String> = whole.lines().map(str::to_owned).collect();
    let block = json!({"type": "thinking", "thinking": "", "signature": ""});
    let signed = json!({"type": "signature_delta", "signature": "5eed"});
    let pieces = [
        streamed(&json!({"type": "content_block_start", "index": 0, "content_block": block})),
        thinking("The reader asks "),
        thinking("why Elinor went."),
        streamed(&json!({"type": "content_block_delta", "index": 0, "delta": signed})),
        streamed(&json!({"type": "content_block_stop", "index": 0})),
    ];
    let first = lines.iter().position(|line| line.contains("\"assistant\"")).unwrap();
    for piece in pieces.iter().rev() {
        lines.insert(first, piece.to_string());
    }
    lines.join("\n") + "\n"
}

fn asking(told: &Told) -> TaskRequest {
    let mut request = TaskRequest::new("ann", "ask", vec![PASSAGE.to_owned()]);
    request.question = Some("Why did Elinor go?".to_owned());
    request.model = Some("sonnet".to_owned());
    let heard = Arc::clone(told);
    request.on_reasoning = Arc::new(move |text: &str, summary: bool| {
        heard.lock().unwrap().push((text.to_owned(), summary));
    });
    request
}

#[tokio::test]
async fn claudes_summary_of_its_thinking_arrives_in_pieces_marked_as_a_summary() {
    let world = world().await;
    let provider = world.provider();
    world.volume("ann").await;
    world.status(true, "claude.ai");
    let output = json!({"answer": "The letter asked her to."});
    let transcript = Transcript::new(0).input().stdout(&answered(&output));
    world.engine.queue(&world.image, transcript);
    let told = Told::default();
    let mut request = asking(&told);
    request.prose = true;
    let result = provider.run(request).await.unwrap();
    assert!(
        matches!(&result.draft, Draft::Prose { text, .. } if text == "The letter asked her to."),
        "{:?}",
        result.draft
    );
    let expected = ["The reader asks ", "why Elinor went.", "\n\n"].map(|text| (text.to_owned(), true));
    assert_eq!(*told.lock().unwrap(), expected);
    let command = world.claude_runs().last().unwrap()["Cmd"].to_string();
    assert!(
        command.contains("--include-partial-messages") && command.contains("showThinkingSummaries"),
        "{command}"
    );
}

#[tokio::test]
async fn thinking_behind_an_answer_that_is_not_a_chats_goes_nowhere() {
    let world = world().await;
    let provider = world.provider();
    world.volume("ann").await;
    world.status(true, "claude.ai");
    let transcript = Transcript::new(0).input().stdout(&answered(&grounded()));
    world.engine.queue(&world.image, transcript);
    let told = Told::default();
    let mut request = asking(&told);
    request.task = "explain".to_owned();
    request.question = None;
    provider.run(request).await.unwrap();
    assert_eq!(*told.lock().unwrap(), []);
}

#[tokio::test]
async fn a_blank_answer_is_empty_and_not_a_wrong_shape() {
    let world = world().await;
    let provider = world.provider();
    world.volume("ann").await;
    world.status(true, "claude.ai");
    let transcript = Transcript::new(0).input().stdout(&answered(&json!({"answer": "  "})));
    world.engine.queue(&world.image, transcript);
    let mut request = asking(&Told::default());
    request.prose = true;
    let result = provider.run(request).await.unwrap();
    assert!(
        matches!(&result.draft, Draft::Prose { text, .. } if text.trim().is_empty()),
        "{:?}",
        result.draft
    );
}
