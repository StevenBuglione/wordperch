use wordperch_contract::types::{NoteBlockInput, NoteChangeBlock, NoteOperation, NotePage};
use wordperch_notebook_api::{Draft, Edits, NewPage, Notebook as _, Operation, Outcome, PageEdit, Step};
use wordperch_store::now_millis;

use super::*;
use crate::Ports;

const PAGE: &str = "page-about-mara";
const LINE: &str = "line-first";

fn by_hand(db: &rusqlite::Connection, step: Step) {
    let edits = Edits::by_hand(wordperch_store::uuid().unwrap(), step);
    let done = <Tested as Services>::Notebook::apply::<Ports<Tested>>(db, "r1", &edits, now_millis()).unwrap();
    assert!(matches!(done, Outcome::Applied(_)));
}

fn own_page(db: &rusqlite::Connection) {
    let block = NoteBlockInput {
        id: Some(LINE.into()),
        kind: "paragraph".into(),
        text: "Mara is hiding something.".into(),
        depth: None,
        fields: None,
        spans: None,
        sources: None,
    };
    by_hand(
        db,
        Step::Make(NewPage {
            id: Some(PAGE.into()),
            title: "Mara".into(),
            kind: Some("person".into()),
            book: Some(LANTERN.into()),
            layout: None,
            blocks: vec![Draft {
                block,
                places: Vec::new(),
            }],
            places: Vec::new(),
        }),
    );
}

fn other_page(db: &rusqlite::Connection) {
    by_hand(
        db,
        Step::Make(NewPage {
            id: None,
            title: "The bell".into(),
            kind: None,
            book: Some(LANTERN.into()),
            layout: None,
            blocks: Vec::new(),
            places: Vec::new(),
        }),
    );
}

fn links(spoken: &Spoken) -> Vec<String> {
    page(spoken).links.into_iter().map(|link| link.title).collect()
}

fn page(spoken: &Spoken) -> NotePage {
    <Tested as Services>::Notebook::page(&spoken.world.db, "r1", PAGE).unwrap()
}

fn texts(spoken: &Spoken) -> Vec<String> {
    page(spoken).blocks.into_iter().map(|block| block.text).collect()
}

fn types(spoken: &Spoken, words: &str) {
    let typed = NoteOperation::Change(NoteChangeBlock {
        r#type: "change".into(),
        block: LINE.into(),
        kind: None,
        text: Some(words.into()),
        depth: None,
        fields: None,
        spans: None,
        sources: None,
    });
    by_hand(
        &spoken.world.db,
        Step::Edit(PageEdit {
            page: PAGE.into(),
            revision: page(spoken).page.revision,
            operations: vec![Operation {
                operation: typed,
                places: Vec::new(),
            }],
        }),
    );
}

async fn on_the_page() -> Spoken {
    let world = World::new();
    world.read_into_the_second_chapter();
    own_page(&world.db);
    let asked = json!({"type": "open", "bookId": LANTERN, "numbered": true, "live": true, "thinks": true,
        "pages": true, "page": PAGE, "block": LINE});
    let Opening::Open(asked) = voice::opening(Some(&asked.to_string())) else {
        panic!("opens")
    };
    Spoken::open(world, Some(LANTERN), Some(asked)).await
}

async fn asks(spoken: &Spoken, tool: &'static str, arguments: Value) -> Value {
    spoken.calls(tool, &arguments).await.unwrap()["structuredContent"].clone()
}

impl Spoken {
    async fn writes(&mut self, tool: &'static str, arguments: Value) -> (Value, Value) {
        self.lands(tool, arguments, json!({})).await
    }

    async fn lands(&mut self, tool: &'static str, arguments: Value, place: Value) -> (Value, Value) {
        let writing = self.calls(tool, &arguments);
        let wrote = self.until("wrote").await.pop().unwrap();
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert!(!writing.is_finished(), "the agent waits until it is on screen");
        let mut painted = json!({"type": "painted", "number": wrote["number"]});
        painted
            .as_object_mut()
            .unwrap()
            .extend(place.as_object().unwrap().clone());
        self.app(painted).await;
        (wrote, writing.await.unwrap()["structuredContent"].clone())
    }
}

#[tokio::test]
async fn what_the_reader_says_is_on_the_open_page_before_the_agent_says_so_and_can_be_undone() {
    let mut spoken = on_the_page().await;
    assert!(spoken.talk.work.contains("a page of their notebook open"));
    spoken.reader_says("I think Mara already knew about the lantern.").await;
    spoken.agent(WorkState::Started).await;
    let read = asks(&spoken, "read_page", json!({})).await;
    assert_eq!((&read["title"], &read["open"]), (&json!("Mara"), &json!(true)));
    let line = read["lines"][0]["line"].clone();
    assert_eq!((&read["chosen"], &read["lines"][0]["by"]), (&line, &json!("reader")));
    let (wrote, told) = spoken
        .writes(
            "change_page",
            json!({"changes": [
                {"do": "add", "kind": "heading", "text": "What she knows", "after": line},
                {"do": "add", "text": "Mara already knew about the lantern."},
                {"do": "reword", "line": line, "text": "Mara is hiding what she knows."},
            ]}),
        )
        .await;
    assert_eq!((&told["done"], &told["onScreen"]), (&json!(true), &json!(true)));
    assert_eq!(told["linesNow"].as_array().unwrap().len(), 3);
    let after = [
        "Mara is hiding what she knows.",
        "What she knows",
        "Mara already knew about the lantern.",
    ];
    assert_eq!(texts(&spoken), after);
    assert_eq!(wrote["revision"], page(&spoken).page.revision);
    spoken.agent(WorkState::Finished).await;

    spoken.reader_says("Undo that.").await;
    spoken.agent(WorkState::Started).await;
    let (_, undone) = spoken.writes("undo_page_change", json!({})).await;
    assert_eq!((&undone["undone"], &undone["leftAlone"]), (&json!(true), &json!([])));
    assert_eq!(texts(&spoken), ["Mara is hiding something."]);
}

#[tokio::test]
async fn the_agent_is_told_when_a_note_landed_where_the_reader_is_not_looking() {
    let mut spoken = on_the_page().await;
    spoken.reader_says("I think Mara already knew about the lantern.").await;
    spoken.agent(WorkState::Started).await;
    let write = json!({"changes": [{"do": "add", "text": "Mara already knew about the lantern."}]});
    let (_, told) = spoken
        .lands("change_page", write.clone(), json!({"outOfSight": "below"}))
        .await;
    assert_eq!((&told["done"], &told["onScreen"]), (&json!(true), &json!(false)));
    let place = told["where"].as_str().unwrap();
    assert!(place.starts_with("Further down the page"), "{place}");

    let (_, told) = spoken.writes("change_page", write).await;
    assert_eq!((&told["onScreen"], told.get("where")), (&json!(true), None));
    spoken.agent(WorkState::Finished).await;

    spoken.reader_says("Undo that.").await;
    spoken.agent(WorkState::Started).await;
    let (_, undone) = spoken
        .lands("undo_page_change", json!({}), json!({"outOfSight": "above"}))
        .await;
    assert_eq!((&undone["undone"], &undone["onScreen"]), (&json!(true), &json!(false)));
    assert!(undone["where"].as_str().unwrap().starts_with("Further up the page"));
}

#[tokio::test]
async fn lines_move_and_go_when_the_reader_says_so() {
    let mut spoken = on_the_page().await;
    spoken
        .reader_says("Write down that Mara knew, and that Jory rang the bell.")
        .await;
    spoken.agent(WorkState::Started).await;
    let more = json!({"changes": [{"do": "add", "text": "Mara knew."}, {"do": "add", "text": "Jory rang the bell."}]});
    let (_, told) = spoken.writes("change_page", more).await;
    assert_eq!(told["done"], true, "{told}");
    let read = asks(&spoken, "read_page", json!({})).await;
    let (first, last) = (read["lines"][0]["line"].clone(), read["lines"][2]["line"].clone());
    spoken.agent(WorkState::Finished).await;

    spoken
        .reader_says("Move the bell to the top and remove the first line.")
        .await;
    spoken.agent(WorkState::Started).await;
    let changes = json!({"changes": [{"do": "move", "line": last, "after": "start"}, {"do": "remove", "line": first}]});
    let (_, told) = spoken.writes("change_page", changes).await;
    assert_eq!((&told["done"], &told["onScreen"]), (&json!(true), &json!(true)));
    assert_eq!(texts(&spoken), ["Jory rang the bell.", "Mara knew."]);
}

#[tokio::test]
async fn a_link_the_reader_asks_for_is_on_the_open_page_before_the_agent_says_so() {
    let mut spoken = on_the_page().await;
    other_page(&spoken.world.db);
    spoken.reader_says("Link this page to the one about the bell.").await;
    spoken.agent(WorkState::Started).await;
    let listed = asks(&spoken, "list_pages", json!({})).await;
    let pages = listed["pages"].as_array().unwrap();
    let bell = pages.iter().find(|page| page["title"] == "The bell").unwrap()["page"].clone();
    let (wrote, told) = spoken.writes("link_pages", json!({"to": bell})).await;
    assert_eq!(
        (&told["done"], &told["onScreen"]),
        (&json!(true), &json!(true)),
        "{told}"
    );
    assert_eq!(wrote["revision"], page(&spoken).page.revision);
    assert_eq!(links(&spoken), ["The bell"]);
    spoken.agent(WorkState::Finished).await;

    spoken.reader_says("Undo that.").await;
    spoken.agent(WorkState::Started).await;
    let (_, undone) = spoken.writes("undo_page_change", json!({})).await;
    assert_eq!(undone["undone"], true, "{undone}");
    assert_eq!(links(&spoken), Vec::<String>::new());
    assert_eq!(texts(&spoken), ["Mara is hiding something."]);
}

#[tokio::test]
async fn an_undo_tells_the_agent_which_line_it_left_as_the_reader_typed_it() {
    let mut spoken = on_the_page().await;
    spoken
        .reader_says("Say that better, and write that Jory rang the bell.")
        .await;
    spoken.agent(WorkState::Started).await;
    let read = asks(&spoken, "read_page", json!({})).await;
    let line = read["lines"][0]["line"].clone();
    let changes = json!({"changes": [
        {"do": "reword", "line": line, "text": "Mara keeps a secret."},
        {"do": "add", "text": "Jory rang the bell."},
    ]});
    let (_, told) = spoken.writes("change_page", changes).await;
    assert_eq!(told["done"], true, "{told}");
    spoken.agent(WorkState::Finished).await;
    types(&spoken, "Mara is lying to Jory.");

    spoken.reader_says("Undo that.").await;
    spoken.agent(WorkState::Started).await;
    let (_, undone) = spoken.writes("undo_page_change", json!({})).await;
    assert_eq!(undone["leftAlone"].as_array().unwrap().len(), 1, "{undone}");
    assert!(
        undone["leftAlone"].to_string().contains("Mara is lying to Jory."),
        "{undone}"
    );
    assert_eq!(texts(&spoken), ["Mara is lying to Jory."]);
}

#[tokio::test]
async fn nothing_is_written_when_the_reader_only_asks_or_has_stopped_it() {
    let mut spoken = on_the_page().await;
    let write = json!({"changes": [{"do": "add", "text": "Written because the book said so."}]});
    spoken.reader_says("Who is Jory Vale?").await;
    spoken.agent(WorkState::Started).await;
    let refused = asks(&spoken, "change_page", write.clone()).await;
    assert_eq!(refused["error"], "notebook_not_asked", "{refused}");
    spoken.agent(WorkState::Finished).await;

    spoken.reader_says("Write that Jory rang the bell.").await;
    spoken.agent(WorkState::Started).await;
    spoken.app(json!({"type": "cancel"})).await;
    spoken.until("stopped").await;
    let refused = asks(&spoken, "change_page", write).await;
    assert_eq!(refused["error"], "notebook_not_asked", "{refused}");
    assert_eq!(texts(&spoken), ["Mara is hiding something."]);
}

#[tokio::test]
async fn a_line_the_reader_typed_meanwhile_is_kept_and_comes_back_to_the_agent() {
    let mut spoken = on_the_page().await;
    spoken.reader_says("Say that better, please.").await;
    spoken.agent(WorkState::Started).await;
    let read = asks(&spoken, "read_page", json!({})).await;
    let line = read["lines"][0]["line"].clone();
    types(&spoken, "Mara is lying to Jory.");
    let reword = json!({"changes": [{"do": "reword", "line": line, "text": "Mara keeps a secret."}]});
    let clashed = asks(&spoken, "change_page", reword).await;
    assert_eq!(clashed["done"], false);
    assert_eq!(clashed["linesNow"][0]["text"], "Mara is lying to Jory.");
    assert_eq!(texts(&spoken), ["Mara is lying to Jory."]);
    let more = json!({"changes": [{"do": "add", "text": "And Mara knows it."}]});
    let (_, told) = spoken.writes("change_page", more).await;
    assert_eq!(told["done"], true);
    assert_eq!(texts(&spoken), ["Mara is lying to Jory.", "And Mara knows it."]);
}

#[tokio::test]
async fn nothing_past_the_readers_place_and_no_invented_quote_reaches_a_page() {
    let mut spoken = on_the_page().await;
    spoken.reader_says("Write down what happens with the lantern.").await;
    spoken.agent(WorkState::Started).await;
    for (line, reason) in [
        (
            json!({"do": "add", "text": "It ends badly for Corvane."}),
            "notebook_past_place",
        ),
        (
            json!({"do": "add", "kind": "quote", "text": "Mara threw the lantern away"}),
            "notebook_quote_not_found",
        ),
    ] {
        let refused = asks(&spoken, "change_page", json!({"changes": [line]})).await;
        assert_eq!(refused["error"], reason, "{refused}");
    }
    let quote = json!({"changes": [{"do": "add", "kind": "quote", "text": "Mara walked past the stones"}]});
    let (_, told) = spoken.writes("change_page", quote).await;
    assert_eq!(told["done"], true);
    let kept = page(&spoken).blocks.pop().unwrap();
    assert_eq!(kept.kind, "passage");
    assert_eq!(kept.sources.unwrap()[0].href.as_deref(), Some("one"));
}

#[tokio::test]
async fn leaving_the_page_ends_what_this_page_means() {
    let mut spoken = on_the_page().await;
    spoken.app(json!({"type": "page"})).await;
    assert!(matches!(spoken.next_said().await, Input::Noticed(told) if told.contains("left the page")));
    spoken.reader_says("Mara is the one who lied to him.").await;
    spoken.agent(WorkState::Started).await;
    let refused = asks(&spoken, "read_page", json!({})).await;
    assert_eq!(refused["error"], "notebook_which_page");
    let new = json!({"title": "Lies", "lines": [{"text": "Mara lied to him."}]});
    let refused = asks(&spoken, "write_page", new.clone()).await;
    assert_eq!(
        refused["error"], "notebook_not_asked",
        "talk isn't dictation without a page"
    );
    spoken.agent(WorkState::Finished).await;
    spoken.reader_says("Make a page about that.").await;
    spoken.agent(WorkState::Started).await;
    let told = asks(&spoken, "write_page", new).await;
    assert_eq!((&told["done"], &told["onScreen"]), (&json!(true), &json!(false)));
}
