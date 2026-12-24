use super::*;

const PAGE: &str = "INSERT INTO notebook_page(id,principal_id,book_id,kind,author,title,title_by,title_revision,title_change,layout,layout_by,layout_change,revision,created_at,updated_at,state_change)
        VALUES('page-mara','r1',?1,'person','agent','Mara','agent',1,'c','plain','agent','c',1,1,1,'c')";
const LINE: &str =
    "INSERT INTO notebook_block(page_id,id,sort,kind,text,author,places,revision,content_change,order_change)
        VALUES('page-mara','one','a','paragraph','Mara is hiding something from all of them.','agent','[]',1,'c','c'),
            ('page-mara','two','b','paragraph','She waits by the lantern.','agent','[]',1,'c','c')";

async fn talking() -> Spoken {
    let world = World::new();
    world.read_into_the_second_chapter();
    world.db.execute(PAGE, [LANTERN]).unwrap();
    world.db.execute(LINE, []).unwrap();
    let asked =
        json!({"type": "open", "bookId": LANTERN, "numbered": true, "live": true, "thinks": true, "pages": true});
    let Opening::Open(asked) = voice::opening(Some(&asked.to_string())) else {
        panic!("opens")
    };
    Spoken::open(world, Some(LANTERN), Some(asked)).await
}

impl Spoken {
    async fn asks(&self, tool: &'static str, arguments: Value) -> Value {
        self.calls(tool, &arguments).await.unwrap()["structuredContent"].clone()
    }

    async fn agent_says(&mut self, words: &str) {
        self.answers(words, true);
        self.until("answer").await;
        self.agent(WorkState::Finished).await;
    }

    async fn turn(&mut self, words: &str) {
        self.reader_says(words).await;
        self.agent(WorkState::Started).await;
    }
}

#[tokio::test]
async fn a_way_of_keeping_notes_is_settled_by_voice_alone() {
    let mut spoken = talking().await;
    spoken.turn("I don't know how to take notes.").await;
    let read = spoken.asks("read_note_rules", json!({})).await;
    let line = read["pageToTryOn"]["lines"][0]["line"].clone();
    assert!(line.is_string(), "{read}");
    let rule = json!({"do": "add", "words": "Keep every note to a few words"});
    let refused = spoken.asks("change_note_rules", rule.clone()).await;
    assert_eq!(refused["error"], "notebook_rule_not_asked", "{refused}");
    spoken.agent_says("Shall I keep every note to a few words?").await;

    spoken.turn("Yes please.").await;
    let kept = spoken.asks("change_note_rules", rule).await;
    assert_eq!(kept["done"], true, "{kept}");
    spoken
        .agent_says("Do you want to see your page about Mara that way?")
        .await;

    spoken.turn("Yes, show me.").await;
    let short = json!({"page": read["pageToTryOn"]["page"], "rule": kept["rules"][0]["rule"],
        "lines": [{"line": line, "text": "Mara is hiding something."}]});
    let shown = spoken.asks("try_note_rules", short).await;
    assert_eq!(shown["changedNothingYet"], true, "{shown}");
    let early = spoken.asks("keep_note_trial", json!({"keep": true})).await;
    assert_eq!(early["error"], "notebook_not_seen_yet", "{early}");
    spoken
        .agent_says("It would say: Mara is hiding something. Shall I change it?")
        .await;

    spoken.turn("Yes.").await;
    let done = spoken.asks("keep_note_trial", json!({"keep": true})).await;
    assert_eq!(
        (&done["kept"], &done["pageChanged"]),
        (&json!(true), &json!(true)),
        "{done}"
    );
    let text = "SELECT text FROM notebook_block WHERE id='one'";
    let text: String = spoken.world.db.query_row(text, [], |r| r.get(0)).unwrap();
    assert_eq!(text, "Mara is hiding something.");
}
