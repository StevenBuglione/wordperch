use super::*;

#[tokio::test]
async fn a_live_talk_is_saved_as_it_happens_and_goes_on_in_the_same_chat() {
    let mut spoken = Spoken::saving(World::reading(), None).await;
    assert_eq!(spoken.talk.earlier, Vec::new());
    spoken.reader_says("Who is Mara?").await;
    let saved = spoken.until("saved").await.pop().unwrap();
    let thread = saved["thread"].as_str().unwrap().to_owned();
    assert_eq!(spoken.world.texts(&thread), [line("reader", "Who is Mara?")]);

    spoken.answers("Mara keeps the lamp.", true);
    spoken.until("answer").await;
    let drawn = spoken.calls("show", &ties("knows")).await.unwrap();
    assert_eq!(drawn["isError"], false, "{drawn}");
    spoken.until("show").await;
    let question = json!({"picture": "web", "text": "Do they trust each other?", "choices": ["Yes", "No"]});
    let asked = spoken.calls("ask", &question).await.unwrap();
    assert_eq!(asked["isError"], false, "{asked}");
    spoken.until("show").await;
    spoken.app(json!({"type": "played", "answer": 1, "at": 20})).await;

    spoken.reader_says("And Jory?").await;
    spoken.answers("Jory rows out every evening.", false);
    spoken.until("answer").await;
    spoken.app(json!({"type": "played", "answer": 2, "at": 9})).await;
    spoken.app(json!({"type": "cancel"})).await;
    spoken.until("stopped").await;
    spoken.app(json!({"type": "text", "text": "Where to?"})).await;
    spoken.app(json!({"type": "end"})).await;
    spoken.until("ended").await;
    assert_eq!(
        spoken.world.texts(&thread),
        [
            line("reader", "Who is Mara?"),
            line("assistant", "Mara keeps the lamp."),
            line("reader", "And Jory?"),
            line("assistant", "Jory rows…"),
            line("reader", "Where to?"),
        ],
        "only what was heard, in the order it was said"
    );
    let parts: Value = serde_json::from_str(&spoken.world.chat(&thread)[1].1).unwrap();
    assert_eq!(
        (&parts[1]["type"], &parts[1]["kind"]),
        (&json!("card"), &json!("picture"))
    );
    let kept = &parts[1]["data"]["messages"][0]["createSurface"]["dataModel"];
    assert!(kept["nodes"].is_array() && kept.get("ask").is_none(), "{kept}");

    let again = Spoken::saving(spoken.world, Some(&thread)).await;
    let known: Vec<&str> = again.talk.earlier.iter().map(|one| one.text.as_str()).collect();
    assert_eq!(known.len(), 5);
    assert_eq!(known[0], "Who is Mara?");
    assert!(known[3].starts_with("Jory rows…"), "{}", known[3]);
}

#[tokio::test]
async fn a_chat_deleted_during_a_talk_stays_deleted() {
    let mut spoken = Spoken::saving(World::reading(), None).await;
    spoken.reader_says("Who is Mara?").await;
    spoken.until("saved").await;
    let delete = "DELETE FROM ai_thread";
    spoken.world.db.execute(delete, []).unwrap();
    spoken.reader_says("And Jory?").await;
    spoken.app(json!({"type": "end"})).await;
    spoken.until("ended").await;
    let left = "SELECT (SELECT count(*) FROM ai_thread) + (SELECT count(*) FROM ai_message)";
    let left: i64 = spoken.world.db.query_row(left, [], |row| row.get(0)).unwrap();
    assert_eq!(left, 0);
}

#[tokio::test]
async fn an_agent_that_finishes_as_the_reader_talks_over_it_leaves_only_what_was_heard() {
    let mut spoken = Spoken::saving(World::reading(), None).await;
    spoken.reader_says("Who is Mara?").await;
    let saved = spoken.until("saved").await.pop().unwrap();
    let thread = saved["thread"].as_str().unwrap().to_owned();
    spoken.agent(WorkState::Started).await;
    spoken.answers("Mara keeps the lamp. ", false);
    spoken.until("answer").await;
    let voice = spoken.voice.clone();
    let heard = |text: &str, last| Output::Heard {
        turn: 2,
        text: text.into(),
        last,
    };
    voice.send(heard("Wait", false)).unwrap();
    voice
        .send(Output::Work {
            id: "turn-1".into(),
            state: WorkState::Finished,
        })
        .unwrap();
    voice
        .send(Output::Answer {
            answer: 1,
            text: "Jory loves her.".into(),
            last: true,
        })
        .unwrap();
    voice.send(heard("Wait, who?", true)).unwrap();
    let frames = spoken.until("heard").await;
    assert!(frames.iter().any(|frame| frame["type"] == "speech"));
    let frames = spoken.until("heard").await;
    assert!(frames.iter().all(|frame| frame["type"] != "answer"), "{frames:?}");
    spoken.app(json!({"type": "played", "answer": 1, "at": 4})).await;
    spoken.app(json!({"type": "end"})).await;
    spoken.until("ended").await;
    assert_eq!(
        spoken.world.texts(&thread),
        [
            line("reader", "Who is Mara?"),
            line("assistant", "Mara…"),
            line("reader", "Wait, who?"),
        ]
    );
}
