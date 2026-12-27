use wordperch_intelligence_api::voice::purpose::Recap;

use super::*;
use crate::api::voice::{about, recapped};

pub(super) fn connected(frame: &Value, shows: bool, begins: Option<bool>) {
    assert_eq!((&frame["type"], &frame["shows"]), (&json!("connected"), &json!(shows)));
    assert_eq!(frame.get("speaksFirst"), begins.map(Value::from).as_ref());
}

pub(super) async fn recap(db: &rusqlite::Connection, asked: Option<&voice::Open>) -> Option<Recap> {
    let asked = asked.filter(|asked| asked.purpose.is_some())?;
    let recap = recapped(
        &about::<Tested>(db, "r1", (LANTERN, Some("e1")), asked).unwrap(),
        asked.purpose,
    );
    recap.await
}

impl Spoken {
    async fn catching_up(world: World, purpose: &str) -> Self {
        Self::for_a_reason(world, purpose, false).await
    }

    async fn for_a_reason(world: World, purpose: &str, alone: bool) -> Self {
        let asked = json!({"type": "open", "bookId": LANTERN, "href": "two", "offset": 100, "numbered": true,
            "live": true, "saves": true, "purpose": purpose});
        let Opening::Open(asked) = voice::opening(Some(&asked.to_string())) else {
            panic!("opens")
        };
        Self::with(world, Some(LANTERN), Some(asked), alone).await
    }

    fn echoes(&self, turn: u32, text: &str, last: bool) {
        let text = text.to_owned();
        self.voice.send(Output::Heard { turn, text, last }).unwrap();
    }

    async fn goes_on(&self) -> Value {
        self.calls("go_on_reading", &json!({})).await.unwrap()
    }
}

#[tokio::test]
async fn the_voice_opens_with_a_recap_of_what_was_read_and_nothing_later() {
    let mut spoken = Spoken::catching_up(World::reading(), "catchUp").await;
    let Input::Text(opening) = spoken.next_said().await else {
        panic!("the voice is asked to speak first")
    };
    assert_eq!(
        opening,
        "The reader tapped “Catch me up”. Give them the recap now. Speak English."
    );
    assert!(spoken.talk.instructions.contains("You speak first and at once"));
    assert!(!spoken.talk.instructions.contains("No greeting"));
    assert!(spoken.talk.context.contains("Jory Vale rang the ferry bell"));
    assert!(spoken.talk.work.contains("use go_on_reading once"));
    for later in ["The Fire", "Corvane", "Secret"] {
        let told = format!(
            "{} {} {}",
            spoken.talk.instructions, spoken.talk.context, spoken.talk.work
        );
        assert!(!told.contains(later), "{later} is still ahead");
    }
    assert!(spoken.said.try_recv().is_err(), "it is asked once");
}

#[tokio::test]
async fn a_yes_reads_aloud_from_the_readers_place_and_ends_the_conversation() {
    let mut spoken = Spoken::catching_up(World::reading(), "catchUp").await;
    spoken.says(1, "Jory keeps ringing the bell. Shall we go on?", true);
    spoken.until("answer").await;
    let early = spoken.goes_on().await;
    assert_eq!(early["isError"], true, "the reader said nothing yet: {early}");
    spoken.reader_says("Yes, let's go on.").await;
    let opened = spoken.goes_on().await;
    assert_eq!(opened["isError"], false, "{opened}");
    let ended = spoken.until("ended").await.pop().unwrap();
    assert_eq!(
        (&ended["reason"], &ended["place"]),
        (&json!("reading"), &json!({"href": "two", "offset": 100}))
    );
}

#[tokio::test]
async fn a_reader_who_will_read_it_themselves_is_left_in_the_book_with_nothing_playing() {
    let mut spoken = Spoken::catching_up(World::reading(), "catchUp").await;
    let early = spoken.calls("end_conversation", &json!({})).await.unwrap();
    assert_eq!(early["isError"], true, "the reader said nothing yet: {early}");
    spoken.reader_says("No, I'll read it myself.").await;
    let closed = spoken.calls("end_conversation", &json!({})).await.unwrap();
    assert_eq!(closed["isError"], false, "{closed}");
    let ended = spoken.until("ended").await.pop().unwrap();
    assert_eq!((&ended["reason"], ended.get("place")), (&json!("finished"), None));
}

#[tokio::test]
async fn a_no_or_a_question_keeps_the_conversation_open() {
    let mut spoken = Spoken::catching_up(World::reading(), "remember").await;
    for (words, reason) in [
        ("No, thanks.", "declined"),
        ("Yes, but who is Jory?", "not_asked"),
        ("Who has the bell?", "not_asked"),
    ] {
        spoken.reader_says(words).await;
        let refused = spoken.goes_on().await;
        assert_eq!(refused["isError"], true, "{words}: {refused}");
        assert!(refused.to_string().contains(reason), "{words}: {refused}");
    }
    spoken.app(json!({"type": "end"})).await;
    let ended = spoken.until("ended").await.pop().unwrap();
    assert_eq!((&ended["reason"], ended.get("place")), (&json!("ended"), None));
}

#[tokio::test]
async fn a_conversation_without_a_purpose_has_no_way_to_end_itself() {
    let mut spoken = Spoken::begin(Some(LANTERN)).await;
    assert!(!spoken.talk.instructions.contains("You speak first"));
    assert!(
        spoken
            .talk
            .instructions
            .contains("No greeting or follow-up question unless asked.")
    );
    let list = json!({"jsonrpc": "2.0", "id": 3, "method": "tools/list"});
    let (_, listed) = spoken.world.rpc(&spoken.token, &list).await;
    assert!(!listed.to_string().contains("go_on_reading") && !listed.to_string().contains("end_conversation"));
    assert!(spoken.said.try_recv().is_err(), "nothing is asked of the voice");
}

#[tokio::test]
async fn the_recap_is_kept_in_the_chat_and_gone_on_with_by_typing() {
    let mut spoken = Spoken::catching_up(World::reading(), "catchUp").await;
    let Input::Text(opening) = spoken.next_said().await else {
        panic!("the voice is asked to speak first")
    };
    let (begins, _) = opening.split_at(30);
    spoken.echoes(1, begins, false);
    spoken.echoes(1, &opening, true);
    spoken.says(1, "You left Jory at the ferry bell.", true);
    spoken.echoes(1, &opening, true);
    let shown = spoken.until("answer").await;
    assert!(shown.iter().all(|frame| frame["type"] != "heard"), "{shown:?}");
    spoken.app(json!({"type": "played", "answer": 1, "at": 32})).await;
    spoken.app(json!({"type": "text", "text": "Who is Jory?"})).await;
    let saved = spoken.until("saved").await.pop().unwrap();
    let thread = saved["thread"].as_str().unwrap().to_owned();
    spoken.app(json!({"type": "end"})).await;
    spoken.until("ended").await;
    assert_eq!(
        spoken.world.texts(&thread),
        [
            line("assistant", "You left Jory at the ferry bell."),
            line("reader", "Who is Jory?")
        ],
        "the opening line WordPerch sent isn't the reader's"
    );
    let again = Spoken::saving(spoken.world, Some(&thread)).await;
    let known: Vec<&str> = again.talk.earlier.iter().map(|one| one.text.as_str()).collect();
    assert_eq!(known.len(), 2, "{known:?}");
    assert!(known[0].starts_with("You left Jory at the ferry bell.") && known[1] == "Who is Jory?");
    assert!(known.iter().all(|text| !text.contains("tapped")), "{known:?}");
    let told = again.calls("read_conversation", &json!({})).await.unwrap().to_string();
    assert!(told.contains("Who is Jory?") && !told.contains("tapped"), "{told}");
    let everything = "SELECT count(*) FROM ai_message WHERE parts LIKE '%tapped%'";
    let kept: i64 = again.world.db.query_row(everything, [], |row| row.get(0)).unwrap();
    assert_eq!(kept, 0);
}

#[tokio::test]
async fn a_voice_that_cannot_begin_waits_for_catch_me_up_and_then_ends_the_same_way() {
    let mut spoken = Spoken::for_a_reason(World::reading(), "catchUp", true).await;
    let told = &spoken.talk.instructions;
    assert!(told.contains("The reader speaks first") && !told.contains("You speak first"));
    assert!(told.contains("Jory Vale rang the ferry bell"), "it has the recap ready");
    for later in ["The Fire", "Corvane", "Secret"] {
        assert!(!told.contains(later), "{later} is still ahead");
    }
    assert!(spoken.said.try_recv().is_err(), "nothing is typed to it");
    spoken.reader_says("Catch me up").await;
    spoken.says(1, "Jory keeps ringing the bell. Ready to go on?", true);
    spoken.until("answer").await;
    spoken.reader_says("Yes.").await;
    assert_eq!(spoken.goes_on().await["isError"], false);
    assert_eq!(spoken.until("ended").await.pop().unwrap()["reason"], "reading");
    let typed = std::iter::from_fn(|| spoken.said.try_recv().ok()).any(|said| matches!(said, Input::Text(_)));
    assert!(!typed, "not even at the end");
}

#[tokio::test]
async fn an_interrupted_recap_is_told_where_to_go_on_and_ends_at_the_readers_place() {
    let recap = "Jory Vale rang the ferry bell. Nobody came, so Mara walked past the stones.";
    let heard = "Jory Vale rang the ferry bell.";
    let mut spoken = Spoken::catching_up(World::reading(), "catchUp").await;
    assert!(matches!(spoken.next_said().await, Input::Text(_)), "it speaks first");
    spoken.says(1, recap, true);
    spoken.until("answer").await;
    spoken.reader_says("Who is Jory?").await;
    spoken
        .app(json!({"type": "played", "answer": 1, "at": heard.len()}))
        .await;
    let Input::Noticed(told) = spoken.next_said().await else {
        panic!("the voice is told what was heard")
    };
    assert!(
        told.contains(&format!("“{heard}”")) && told.contains("go on from about there"),
        "{told}"
    );
    assert!(!told.contains("Mara"), "the rest wasn't heard: {told}");

    spoken.says(
        2,
        "He keeps the ferry. Mara walked past the stones. Ready to go on?",
        true,
    );
    spoken.until("answer").await;
    spoken.reader_says("Yes.").await;
    let agreed = spoken.goes_on().await;
    assert_eq!(agreed["isError"], false, "{agreed}");
    let ended = spoken.until("ended").await.pop().unwrap();
    assert_eq!(
        (&ended["reason"], &ended["place"]),
        (&json!("reading"), &json!({"href": "two", "offset": 100}))
    );
}
