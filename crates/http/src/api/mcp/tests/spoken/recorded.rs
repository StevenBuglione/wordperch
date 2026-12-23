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
