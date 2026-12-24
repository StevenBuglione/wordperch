use serde_json::{Value, json};

use super::script::{Step, say};
use super::world::{ANN, BOOK, World};

const WAY: &str = "me/notebook/way";

struct Talk {
    world: World,
    thread: String,
}

impl Talk {
    async fn new() -> Self {
        let world = World::new();
        world.read(ANN, "e1", "one", 2_000);
        world
            .db
            .execute_batch(&format!(
                "INSERT INTO notebook_page(id,principal_id,book_id,kind,author,title,title_by,title_revision,title_change,layout,layout_by,layout_change,revision,created_at,updated_at,state_change)
                    VALUES('page-mara','{ANN}','{BOOK}','person','agent','Mara','agent',1,'c','plain','agent','c',1,1,1,'c');
                 INSERT INTO notebook_block(page_id,id,sort,kind,text,author,places,revision,content_change,order_change) VALUES
                    ('page-mara','one','a','paragraph','Mara walked past the stones and she did not stop.','agent','[]',1,'c','c'),
                    ('page-mara','two','b','paragraph','I like her.','reader','[]',1,'c','c');"
            ))
            .unwrap();
        let thread = world.chat(ANN).await;
        Self { world, thread }
    }

    async fn says(&self, words: &str, steps: Vec<Step>) -> Value {
        self.world.ask(ANN, &self.thread, words, steps).await;
        self.world.last_told()
    }

    async fn asks(&self, words: &str, tool: &'static str, arguments: Value, reply: &'static str) -> Value {
        let steps = vec![
            Step::Call("read_note_rules", json!({})),
            Step::Call(tool, arguments),
            say(&[reply]),
        ];
        self.says(words, steps).await
    }

    async fn way(&self) -> Value {
        self.world.get(ANN, WAY).await
    }

    async fn first_line(&self) -> Value {
        let page = self.world.get(ANN, "me/notebook/pages/page-mara").await;
        page["blocks"][0]["text"].clone()
    }
}

#[tokio::test]
async fn from_not_knowing_how_to_take_notes_to_a_way_of_keeping_them() {
    let talk = Talk::new().await;
    let steps = vec![
        Step::Call("read_note_rules", json!({})),
        say(&["One short sentence for each note could suit you. Shall I keep your notes that way?"]),
    ];
    let read = talk.says("I don't know how to take notes.", steps).await;
    assert_eq!((&read["layout"], &read["rules"]), (&json!("plain"), &json!([])));
    assert!(read["guide"].as_str().unwrap().contains("search the web"));
    let lines = read["pageToTryOn"]["lines"].as_array().unwrap();
    assert_eq!((lines.len(), &lines[1]["by"]), (2, &json!("reader")));
    let line = lines[0]["line"].clone();

    let rule = json!({"do": "add", "words": "Keep every note to one short sentence"});
    let kept = talk
        .asks(
            "Yes please.",
            "change_note_rules",
            rule,
            "Done. Want to see it on Mara's page?",
        )
        .await;
    assert_eq!(kept["done"], true, "{kept}");
    let key = kept["rules"][0]["rule"].clone();
    let way = talk.way().await;
    assert_eq!(way["rules"][0]["words"], "Keep every note to one short sentence");
    assert_eq!(way["rules"][0]["author"], "agent");

    let page = read["pageToTryOn"]["page"].clone();
    let short = json!({"page": page, "rule": key, "lines": [{"line": line, "text": "Mara walked past the stones."}]});
    let steps = vec![
        Step::Call("read_note_rules", json!({})),
        Step::Call("try_note_rules", short),
        Step::Call("keep_note_trial", json!({"keep": true})),
        say(&["It would say: Mara walked past the stones. Shall I change the page?"]),
    ];
    let early = talk.says("Yes, show me.", steps).await;
    assert_eq!(
        early["error"], "notebook_not_seen_yet",
        "not in the answer that shows it: {early}"
    );
    let before = "Mara walked past the stones and she did not stop.";
    assert_eq!(talk.first_line().await, before);
    assert_eq!(
        talk.way().await["trial"]["blocks"][0]["text"],
        "Mara walked past the stones."
    );

    let no = talk
        .asks(
            "What else would change?",
            "keep_note_trial",
            json!({"keep": true}),
            "Nothing else. Shall I?",
        )
        .await;
    assert_eq!(no["error"], "notebook_not_seen_yet", "a question isn't a yes: {no}");
    let done = talk
        .asks("Yes, do it.", "keep_note_trial", json!({"keep": true}), "Done.")
        .await;
    assert_eq!(
        (&done["kept"], &done["pageChanged"]),
        (&json!(true), &json!(true)),
        "{done}"
    );
    assert_eq!(talk.first_line().await, "Mara walked past the stones.");
    let undone = talk.asks("Undo that.", "undo_page_change", json!({}), "Undone.").await;
    assert_eq!(
        (&undone["undone"], talk.first_line().await),
        (&json!(true), json!(before))
    );
}

#[tokio::test]
async fn a_rule_needs_the_readers_own_words_and_a_clash_is_said() {
    let talk = Talk::new().await;
    let long = json!({"do": "add", "words": "Write long notes with every detail"});
    let refused = talk
        .asks("Who is Mara?", "change_note_rules", long.clone(), "She walks.")
        .await;
    assert_eq!(refused["error"], "notebook_rule_not_asked", "{refused}");
    talk.asks("Always write long notes.", "change_note_rules", long, "Done.")
        .await;
    let short = json!({"do": "add", "words": "Keep notes short"});
    let kept = talk
        .asks("Keep my notes short.", "change_note_rules", short, "Done.")
        .await;
    assert_eq!(
        kept["goesAgainst"],
        json!(["Write long notes with every detail"]),
        "{kept}"
    );
    assert_eq!(kept["rules"][0]["setAsideFor"], "Keep notes short");
    let gone = json!({"do": "remove", "rule": kept["rules"][1]["rule"]});
    let left = talk
        .asks("Remove the rule about short notes.", "change_note_rules", gone, "Gone.")
        .await;
    assert_eq!(left["rules"].as_array().unwrap().len(), 1);
    assert_eq!(left["rules"][0]["setAsideFor"], Value::Null, "it is followed again");
}

#[tokio::test]
async fn an_agent_cannot_show_what_the_reader_has_not_read_or_change_their_words() {
    let talk = Talk::new().await;
    let read = talk
        .asks("Which rules do I have?", "read_note_rules", json!({}), "None.")
        .await;
    let line = |at: usize| read["pageToTryOn"]["lines"][at]["line"].clone();
    let page = read["pageToTryOn"]["page"].clone();
    let cards = |lines: Value| json!({"page": page, "layout": "cards", "lines": lines});
    for (lines, why) in [
        (
            json!([{"line": line(1), "question": "Do you like her?"}]),
            "trial_line_not_its_own",
        ),
        (
            json!([{"line": line(0), "question": "Who is Corvane?"}]),
            "trial_past_the_reader",
        ),
    ] {
        let refused = talk
            .asks("Show me cards.", "try_note_rules", cards(lines), "I can't.")
            .await;
        assert_eq!(refused["error"], why, "{refused}");
    }
    let asked = cards(json!([{"line": line(0), "question": "Does Mara stop?", "name": "The stones"}]));
    let shown = talk
        .asks("Show me cards.", "try_note_rules", asked, "Shall I use cards?")
        .await;
    assert_eq!(shown["wouldRead"][0]["name"], "The stones", "{shown}");
    assert_eq!(talk.way().await["layout"], "plain");
    talk.asks("Yes.", "keep_note_trial", json!({"keep": true}), "Done.")
        .await;
    assert_eq!(talk.way().await["layout"], "cards");

    let hide =
        format!("INSERT INTO ai_book_policy(principal_id,book_id,revision,private) VALUES('{ANN}','{BOOK}',1,1)");
    talk.world.db.execute_batch(&hide).unwrap();
    let open = talk.world.chat_about(ANN, None).await;
    let steps = vec![Step::Call("read_note_rules", json!({})), say(&["Nothing."])];
    talk.world.ask(ANN, &open, "Which rules do I have?", steps).await;
    assert_eq!(
        talk.world.last_told()["pageToTryOn"],
        Value::Null,
        "a private book's page isn't there"
    );
}
