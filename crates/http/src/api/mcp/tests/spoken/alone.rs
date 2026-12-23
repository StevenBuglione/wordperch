use super::*;

impl Spoken {
    async fn alone() -> Self {
        Self::with(World::reading(), Some(LANTERN), None, true).await
    }
}

fn working(frames: &[Value]) -> Vec<bool> {
    let working = frames.iter().filter(|frame| frame["type"] == "working");
    working.map(|frame| frame["on"] == true).collect()
}

#[tokio::test]
async fn a_voice_that_uses_the_tools_itself_reads_draws_and_acts_with_no_agent_behind_it() {
    let mut spoken = Spoken::alone().await;
    let told = &spoken.talk.instructions;
    assert!(
        told.contains("draw one picture with show") && told.contains("bookmark"),
        "{told}"
    );
    assert!(
        told.contains("so speak English until they use another language"),
        "{told}"
    );
    assert_eq!(spoken.talk.work, "", "nothing is handed on");

    spoken.reader_says("Show me how Jory Vale knows Mara.").await;
    assert_eq!(spoken.until("working").await.pop().unwrap()["on"], true);
    let read = spoken.calls("read_passage", &json!({})).await.unwrap();
    assert_eq!(read["isError"], false, "{read}");
    let shown = spoken.calls("show", &ties("rings for her")).await.unwrap();
    assert_eq!(shown["isError"], false, "{shown}");
    spoken.answers("Jory rings the bell for her.", true);
    let frames = spoken.until("show").await;
    assert_eq!(frames.last().unwrap()["surface"], "agent-web");

    spoken.reader_says("Could you take me to chapter one?").await;
    let moving = spoken.calls("go_to_chapter", &json!({"chapter": 1}));
    let action = spoken.until("action").await.pop().unwrap();
    spoken
        .app(json!({"type": "performed", "id": action["id"], "done": true, "href": "one", "offset": 0, "playing": false}))
        .await;
    assert_eq!(moving.await.unwrap()["structuredContent"]["state"], "done");
}

#[tokio::test]
async fn after_a_stop_only_the_readers_next_question_lets_the_voice_draw_again() {
    let mut spoken = Spoken::alone().await;
    spoken.reader_says("Show me how Jory Vale knows Mara.").await;
    spoken.answers("Jory rings", false);
    spoken.until("answer").await;
    spoken.app(json!({"type": "cancel"})).await;
    spoken.until("stopped").await;
    let stopped = spoken.calls("show", &ties("rings for her")).await.unwrap();
    assert_eq!(stopped["structuredContent"]["error"], "stopped");

    for noise in ["", "…", "[noise]"] {
        spoken.reader_says(noise).await;
        let still = spoken.calls("show", &ties("rings for her")).await.unwrap();
        assert_eq!(still["structuredContent"]["error"], "stopped", "{noise:?}");
    }

    spoken.reader_says("Go on, show me.").await;
    spoken.until("working").await;
    let shown = spoken.calls("show", &ties("rings for her")).await.unwrap();
    assert_eq!(shown["isError"], false, "{shown}");
    spoken.answers("Here they are.", true);
    let mut frames = spoken.until("show").await;
    spoken.answers("", true);
    frames.extend(spoken.until("answer").await);
    assert!(!working(&frames).contains(&true), "{frames:?}");
}

impl<W: Stage> Spoken<W> {
    fn hears(&self, text: &str, last: bool) {
        let text = text.to_owned();
        self.voice.send(Output::Heard { turn: 1, text, last }).unwrap();
    }

    fn ends_answer(&self, text: &str) {
        let text = text.to_owned();
        self.voice
            .send(Output::Answer {
                answer: 1,
                text,
                last: true,
            })
            .unwrap();
    }
}

#[tokio::test]
async fn an_action_asked_for_in_words_that_come_late_is_done() {
    let mut spoken = Spoken::alone().await;
    spoken.hears("", false);
    spoken.until("speech").await;
    let early = spoken.calls("go_to_chapter", &json!({"chapter": 1})).await.unwrap();
    assert_eq!(early["isError"], true, "nothing was asked yet: {early}");
    spoken.hears("Could you take me to chapter one?", true);
    spoken.until("heard").await;
    drop(spoken.calls("go_to_chapter", &json!({"chapter": 1})));
    spoken.until("action").await;
}

#[tokio::test]
async fn words_that_come_late_are_saved_where_they_were_said() {
    let mut spoken = Spoken::saving(World::reading(), None).await;
    spoken.hears("", false);
    spoken.ends_answer("");
    spoken.until("answer").await;
    spoken.hears("Where is the key?", true);
    spoken.ends_answer("By the river.");
    let saved = spoken.until("saved").await.pop().unwrap();
    let thread = saved["thread"].as_str().unwrap().to_owned();
    spoken.until("answer").await;
    spoken.app(json!({"type": "played", "answer": 1, "at": 13})).await;
    spoken.app(json!({"type": "end"})).await;
    spoken.until("ended").await;
    assert_eq!(
        spoken.world.texts(&thread),
        [line("reader", "Where is the key?"), line("assistant", "By the river.")]
    );
}
