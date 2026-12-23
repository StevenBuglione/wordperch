use std::sync::Mutex;

use super::super::*;

#[tokio::test]
async fn codexs_summary_of_its_reasoning_reaches_a_chat_marked_as_a_summary() {
    let world = world().await;
    world.link(&auth("acct-1", 1)).await;
    let provider = world.provider(quick());
    let told: Arc<Mutex<Vec<(String, bool)>>> = Arc::default();
    let mut request = TaskRequest::new("ann", "ask", vec![PASSAGE.to_owned()]);
    request.question = Some("Why did Elinor go?".to_owned());
    let heard = Arc::clone(&told);
    request.on_reasoning = Arc::new(move |text: &str, summary: bool| {
        heard.lock().unwrap().push((text.to_owned(), summary));
    });
    let mut chat = request.clone();
    chat.prose = true;
    let transcript = Transcript::new(0).input().stdout(&events("The letter asked her to."));
    world.engine.queue(&world.image, transcript);
    let result = provider.run(chat).await.unwrap();
    assert!(
        matches!(&result.draft, Draft::Prose { text, .. } if text == "The letter asked her to."),
        "{:?}",
        result.draft
    );
    let expected = ["Reading the excerpt", "\n\n"].map(|text| (text.to_owned(), true));
    assert_eq!(*told.lock().unwrap(), expected);
    let created = world.engine.created();
    let ran = created.iter().rev().find(|made| made["Cmd"][0] == "exec").unwrap();
    assert!(ran["Cmd"].to_string().contains("model_reasoning_summary"), "{ran}");

    told.lock().unwrap().clear();
    let mut explain = request;
    explain.task = "explain".to_owned();
    explain.question = None;
    let transcript = Transcript::new(0).input().stdout(&events(&grounded()));
    world.engine.queue(&world.image, transcript);
    provider.run(explain).await.unwrap();
    assert_eq!(*told.lock().unwrap(), [], "only a chat shows its thinking");
}
