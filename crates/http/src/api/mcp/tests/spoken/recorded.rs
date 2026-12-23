use wordperch_signals::hub;

use super::*;
use crate::api::diagnostics::tests::everything_kept;

const ASKED: &str = "Who walks past the crooked stones?";
const ANSWERED: &str = "Mara does, with her lantern lit.";
const TYPED: &str = "Where does the path go?";
const SECRET: &str = "swordfish-9917";

async fn talked() -> (String, String) {
    let mut spoken = Spoken::saving(World::reading(), None).await;
    spoken.reader_says(ASKED).await;
    spoken.until("saved").await;
    spoken.answers(ANSWERED, true);
    spoken.until("answer").await;
    spoken.app(json!({"type": "played", "answer": 1, "at": 32})).await;
    spoken.app(json!({"type": "text", "text": TYPED})).await;
    spoken.reader_says(&format!("my password is {SECRET}")).await;
    spoken.app(json!({"type": "end"})).await;
    spoken.until("ended").await;
    everything_kept(&spoken.world.api, "r1").await
}

#[tokio::test]
async fn an_everyday_talk_leaves_none_of_its_words() {
    let (file, disk) = talked().await;
    for text in [ASKED, ANSWERED, TYPED, SECRET, "crooked", "lantern", "Mara"] {
        assert!(!file.contains(text), "{text} is in the file");
        assert!(!disk.contains(text), "{text} is on the disk");
    }
}

#[tokio::test]
async fn a_talk_in_development_mode_is_kept_word_for_word_without_its_password() {
    hub::develop([("r1".to_owned(), i64::MAX)]);
    let (file, disk) = talked().await;
    let lines = file.lines().map(|line| serde_json::from_str::<Value>(line).unwrap());
    let said: Vec<Value> = lines.filter(|line| line["event"] == "spoken").collect();
    for (who, text) in [("reader", ASKED), ("assistant", ANSWERED), ("reader", TYPED)] {
        let found = said.iter().find(|line| line["attributes"].to_string().contains(text));
        let line = found.unwrap_or_else(|| panic!("{text} is missing: {said:#?}"));
        assert_eq!(line["attributes"]["wordperch.speaker"], who, "{line}");
        assert_eq!(line["level"], "development");
    }
    assert!(!file.contains(SECRET) && !disk.contains(SECRET), "{said:#?}");
}

async fn thought_aloud() -> (Spoken, Vec<Value>, String) {
    let mut spoken = Spoken::saving(World::reading(), None).await;
    spoken.reader_says(ASKED).await;
    spoken.agent(WorkState::Started).await;
    let thinks = |spoken: &Spoken, text: &str, last: bool| {
        let text = text.to_owned();
        spoken.voice.send(Output::Reasoning { text, last }).unwrap();
    };
    thinks(&spoken, "Mara keeps the lamp. ", true);
    spoken.until("thinking").await;
    spoken.calls("get_chapter", &json!({"chapter": 1})).await.unwrap();
    spoken.until("step").await;
    spoken.until("step").await;
    thinks(&spoken, "Later Corvane takes it. ", false);
    thinks(&spoken, "So I shall not say. ", true);
    let id = format!("turn-{}", spoken.turn);
    let state = WorkState::Finished;
    spoken.voice.send(Output::Work { id, state }).unwrap();
    spoken.answers(ANSWERED, true);
    spoken.until("answer").await;
    spoken.app(json!({"type": "played", "answer": 1, "at": 32})).await;
    spoken.app(json!({"type": "end"})).await;
    spoken.until("ended").await;
    tokio::time::sleep(Duration::from_millis(50)).await;
    let (file, disk) = everything_kept(&spoken.world.api, "r1").await;
    let lines = file.lines().map(|line| serde_json::from_str(line).unwrap());
    (spoken, lines.collect(), disk)
}

fn told<'a>(lines: &'a [Value], level: &str, name: &str) -> Vec<&'a Value> {
    let found = |line: &&Value| line["level"] == level && line["event"] == name;
    lines.iter().filter(found).collect()
}

#[tokio::test]
async fn thinking_aloud_is_recorded_only_as_far_as_the_reader_may_hear_it() {
    hub::develop([("r1".to_owned(), i64::MAX)]);
    let (spoken, lines, disk) = thought_aloud().await;
    let thinking = told(&lines, "development", "thinking");
    assert_eq!(thinking.len(), 1, "{lines:#?}");
    assert_eq!(thinking[0]["attributes"]["message"], "Mara keeps the lamp.");
    let step = told(&lines, "development", "tool");
    assert_eq!(step[0]["attributes"]["gen_ai.tool.name"], "get_chapter");
    let turn = told(&lines, "everyday", "turn")[0];
    for line in [thinking[0], step[0]] {
        assert_eq!(line["trace_id"], turn["trace_id"], "{line}");
    }
    assert!(!disk.contains("Corvane") && !disk.contains("So I shall not say"));

    let thread = "SELECT id FROM ai_thread";
    let thread = spoken.world.db.query_row(thread, [], |row| row.get(0)).unwrap();
    let reader = "r1".to_owned();
    hub::forget(hub::Forget::Thread { reader, thread });
    let (file, disk) = everything_kept(&spoken.world.api, "r1").await;
    assert!(
        !file.contains("\"development\""),
        "the steps go with their chat: {file}"
    );
    assert!(!disk.contains("Mara keeps the lamp"));
}

#[tokio::test]
async fn an_everyday_talk_counts_its_steps_and_thinking() {
    let (_spoken, lines, disk) = thought_aloud().await;
    let turn = &told(&lines, "everyday", "turn")[0]["attributes"];
    assert_eq!(
        (&turn["wordperch.ai.thoughts"], &turn["wordperch.ai.tools"]),
        (&json!(1), &json!(1)),
        "{turn}"
    );
    assert_eq!(turn["wordperch.ai.thinking.held_back"], "unread");
    for text in ["Mara", "lamp", "Corvane", ASKED, ANSWERED] {
        assert!(!disk.contains(text), "{text} is on the disk");
    }
}

#[tokio::test]
async fn a_book_made_private_during_a_talk_ends_its_records_and_deletes_them() {
    hub::develop([("r1".to_owned(), i64::MAX)]);
    let mut spoken = Spoken::saving(World::reading(), None).await;
    spoken.reader_says(ASKED).await;
    spoken.until("saved").await;
    let (before, _) = everything_kept(&spoken.world.api, "r1").await;
    assert!(before.contains(ASKED));
    hub::forget(hub::Forget::Book {
        reader: "r1".to_owned(),
        book: LANTERN.to_owned(),
    });
    spoken.answers(ANSWERED, true);
    spoken.until("answer").await;
    spoken.app(json!({"type": "text", "text": TYPED})).await;
    spoken.app(json!({"type": "end"})).await;
    spoken.until("ended").await;
    let (_, disk) = everything_kept(&spoken.world.api, "r1").await;
    for text in [ASKED, ANSWERED, TYPED] {
        assert!(!disk.contains(text), "{text} is on the disk");
    }
}
