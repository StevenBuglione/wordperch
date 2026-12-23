use super::*;

impl<W: Stage> Spoken<W> {
    fn thinks(&self, text: &str, last: bool) {
        let text = text.to_owned();
        self.voice.send(Output::Reasoning { text, last }).unwrap();
    }

    async fn finishes(&mut self) -> Vec<Value> {
        let id = format!("turn-{}", self.turn);
        let state = WorkState::Finished;
        self.voice.send(Output::Work { id, state }).unwrap();
        let mut frames = Vec::new();
        while frames.last().is_none_or(|frame: &Value| frame["on"] != false) {
            frames.extend(self.until("working").await);
        }
        frames
    }

    async fn end(&mut self, heard: usize) {
        let played = json!({"type": "played", "answer": self.turn, "at": heard});
        self.app(played).await;
        self.app(json!({"type": "end"})).await;
        self.until("ended").await;
    }
}

fn thoughts(frames: &[Value]) -> Vec<&str> {
    let thinking = frames.iter().filter(|frame| frame["type"] == "thinking");
    thinking.map(|frame| frame["text"].as_str().unwrap().trim()).collect()
}

fn saved(world: &World) -> Vec<Vec<Value>> {
    let thread: String = world
        .db
        .query_row("SELECT id FROM ai_thread", [], |row| row.get(0))
        .unwrap();
    let voice = world.chat(&thread).into_iter().filter(|(role, _)| role == "assistant");
    voice.map(|(_, parts)| serde_json::from_str(&parts).unwrap()).collect()
}

fn kinds(parts: &[Value]) -> Vec<&str> {
    parts.iter().map(|part| part["type"].as_str().unwrap()).collect()
}

#[tokio::test]
async fn the_work_behind_a_spoken_question_is_shown_as_it_happens_and_saved_before_the_words() {
    let mut spoken = Spoken::saving(World::reading(), None).await;
    spoken.reader_says("Who is Mara?").await;
    spoken.agent(WorkState::Started).await;
    spoken.thinks("The reader asks ", false);
    spoken.thinks("about Mara. ", false);
    spoken.thinks("Let me look.", true);
    let thinking = spoken.until("thinking").await.pop().unwrap();
    assert_eq!(
        thinking,
        json!({"type": "thinking", "text": "The reader asks about Mara. Let me look.", "source": "summary"})
    );
    let read = spoken.calls("get_chapter", &json!({"chapter": 1})).await.unwrap();
    assert_eq!(read["isError"], false, "{read}");
    for (state, label) in [("running", "Reading chapter 1"), ("done", "Read chapter 1")] {
        let step = spoken.until("step").await.pop().unwrap();
        let call = &step["call"];
        assert_eq!(
            (&call["type"], &call["tool"], &call["label"], &call["state"]),
            (&json!("tool_call"), &json!("get_chapter"), &json!(label), &json!(state)),
            "{step}"
        );
    }
    let ahead = spoken.calls("get_chapter", &json!({"chapter": 3})).await.unwrap();
    assert_eq!(ahead["isError"], true, "{ahead}");
    spoken.until("step").await;
    let refused = spoken.until("step").await.pop().unwrap();
    assert_eq!(refused["call"]["state"], "refused", "{refused}");
    spoken.thinks("She walks early on", true);
    assert_eq!(thoughts(&spoken.until("thinking").await), ["She walks early on"]);
    assert_eq!(thoughts(&spoken.finishes().await), Vec::<&str>::new());
    spoken.answers("Mara keeps the lamp.", true);
    let frames = spoken.until("answer").await;
    assert_eq!(frames.last().unwrap()["text"], "Mara keeps the lamp.");
    assert_eq!(thoughts(&frames), Vec::<&str>::new());
    spoken.end(20).await;
    let answers = saved(&spoken.world);
    assert_eq!(answers.len(), 1, "{answers:?}");
    assert_eq!(
        kinds(&answers[0]),
        ["reasoning", "tool_call", "tool_call", "reasoning", "text"]
    );
    assert_eq!(
        (&answers[0][3]["text"], &answers[0][4]["text"]),
        (&json!("She walks early on"), &json!("Mara keeps the lamp."))
    );
}

#[tokio::test]
async fn thinking_aloud_keeps_to_the_readers_place() {
    let mut spoken = Spoken::saving(World::reading(), None).await;
    spoken.reader_says("Who has the lamp?").await;
    spoken.agent(WorkState::Started).await;
    spoken.thinks("Mara has it. ", false);
    spoken.thinks("Later Corvane takes it. ", false);
    spoken.thinks("So I shall not say. ", true);
    spoken.answers("Mara does.", true);
    let frames = spoken.until("answer").await;
    assert_eq!(thoughts(&frames), ["Mara has it."]);
    spoken.finishes().await;
    spoken.end(10).await;
    let answers = saved(&spoken.world);
    assert_eq!(answers[0][0]["text"], "Mara has it.");
    assert!(!format!("{answers:?}").contains("Corvane"), "{answers:?}");
}

#[tokio::test]
async fn interrupting_ends_the_thinking_at_once_and_keeps_what_was_shown() {
    let mut spoken = Spoken::saving(World::reading(), None).await;
    spoken.reader_says("Who is Mara?").await;
    spoken.agent(WorkState::Started).await;
    spoken.thinks("Mara keeps the lamp. She ", false);
    spoken.until("thinking").await;
    spoken.app(json!({"type": "cancel"})).await;
    spoken.until("stopped").await;
    spoken.thinks("has it still. ", false);
    spoken.reader_says("Never mind. Hello?").await;
    spoken.thinks("Still going on. ", false);
    spoken.answers("Hello.", true);
    let frames = spoken.until("answer").await;
    assert_eq!(thoughts(&frames), Vec::<&str>::new());
    spoken.end(6).await;
    let answers = saved(&spoken.world);
    assert_eq!(answers.len(), 2, "{answers:?}");
    assert_eq!(
        (kinds(&answers[0]), &answers[0][0]["text"]),
        (vec!["reasoning"], &json!("Mara keeps the lamp."))
    );
    assert_eq!(kinds(&answers[1]), ["text"]);
}

#[tokio::test]
async fn an_app_that_never_asked_for_thinking_gets_none_of_the_new_frames() {
    let asked = json!({"type": "open", "bookId": LANTERN, "numbered": true, "live": true, "saves": true});
    let Opening::Open(asked) = voice::opening(Some(&asked.to_string())) else {
        panic!("opens")
    };
    let mut spoken = Spoken::open(World::reading(), Some(LANTERN), Some(asked)).await;
    spoken.reader_says("Who is Mara?").await;
    spoken.agent(WorkState::Started).await;
    spoken.thinks("Mara keeps the lamp. ", true);
    spoken.calls("get_chapter", &json!({"chapter": 1})).await.unwrap();
    let mut frames = spoken.finishes().await;
    spoken.answers("She keeps the lamp.", true);
    frames.extend(spoken.until("answer").await);
    let new = |frame: &&Value| frame["type"] == "thinking" || frame["type"] == "step";
    assert_eq!(frames.iter().find(new), None, "{frames:?}");
    spoken.end(19).await;
    assert_eq!(
        kinds(&saved(&spoken.world)[0]),
        ["reasoning", "tool_call", "text"],
        "a newer app still finds them in the chat"
    );
}

#[tokio::test]
async fn a_voice_that_shares_no_words_shows_its_steps() {
    let mut spoken = Spoken::with(World::reading(), Some(LANTERN), None, true).await;
    spoken.reader_says("Who is Mara?").await;
    spoken.until("working").await;
    spoken.thinks("Mara keeps the lamp. ", true);
    spoken.calls("get_chapter", &json!({"chapter": 1})).await.unwrap();
    let mut frames = spoken.until("step").await;
    frames.extend(spoken.until("step").await);
    assert_eq!(frames.last().unwrap()["call"]["state"], "done");
    assert_eq!(thoughts(&frames), Vec::<&str>::new());
}
