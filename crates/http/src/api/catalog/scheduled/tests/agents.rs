use axum::body::Body;
use axum::http::{Request, header};
use serde_json::{Value, json};
use wordperch_mcp_api::turn::{TurnBudget, TurnFor};
use wordperch_testkit::library::data::{OWNER, RESTRICTED};

use super::Shelves;
use crate::api::browse::tests::linked::{bind, connect, sync};
use crate::api::mcp::turn_answer;

const PLENTY: TurnBudget = TurnBudget {
    calls: 60,
    chars: 200_000,
    seconds: 60,
    whole: 60,
    whole_chars: 200_000,
};

impl Shelves {
    fn turn_for(&self, reader: &str, book: Option<&str>) -> String {
        let asked = TurnFor {
            reader: reader.into(),
            book: book.map(str::to_owned),
            project: None,
            thread: None,
            turn: format!("turn-{reader}-{}", book.unwrap_or_default()),
            live: None,
            drawing: None,
            passage: None,
            spoken: false,
            acts: false,
            chats: false,
            helpers: false,
            result_bytes: None,
        };
        self.house.server.turns.mint(asked, PLENTY, Box::new(|_| ())).unwrap()
    }

    async fn asks(&self, turn: &str, tool: &str, arguments: Value) -> Value {
        let message = json!({
            "jsonrpc": "2.0", "id": 1, "method": "tools/call",
            "params": { "name": tool, "arguments": arguments },
        });
        let bearer = format!("Bearer {turn}");
        let sent = message.to_string();
        let (status, body) = Box::pin(turn_answer(&self.house.server, &bearer, sent.as_bytes())).await;
        assert_eq!(status, 200, "{body:?}");
        serde_json::from_str::<Value>(&body.unwrap()).unwrap()["result"].take()
    }

    async fn own_agent(&self, cookie: &str, tool: &str) -> Value {
        let made = self
            .house
            .call("POST", "me/agents", cookie, json!({"label": "Notes"}))
            .await;
        let message = json!({
            "jsonrpc": "2.0", "id": 1, "method": "tools/call",
            "params": { "name": tool, "arguments": {} },
        });
        let secret = made.body["secret"].as_str().unwrap();
        let asked = Request::post("/mcp")
            .header(header::ACCEPT, "application/json, text/event-stream")
            .header(header::AUTHORIZATION, format!("Bearer {secret}"))
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(message.to_string()))
            .unwrap();
        let mut told = self.house.send(asked).await;
        assert_eq!(told.status, 200, "{}", told.body);
        told.body["result"]["structuredContent"].take()
    }

    async fn agent_finds(&self, turn: &str) -> Vec<String> {
        let found = self.asks(turn, "search_library", json!({})).await;
        assert_eq!(found["isError"], false, "{found}");
        let books = found["structuredContent"]["books"].as_array().unwrap();
        let mut titles: Vec<String> = books.iter().map(|b| b["title"].as_str().unwrap().to_owned()).collect();
        titles.sort();
        titles
    }

    async fn agent_opens(&self, reader: &str, book: &str) -> Value {
        let turn = self.turn_for(reader, Some(book));
        let mut opened = self.asks(&turn, "list_chapters", json!({})).await;
        opened["structuredContent"]["error"].take()
    }
}

const NOT_READ_YET: &str = "passage_not_read";

#[tokio::test]
async fn an_agent_finds_what_its_reader_can_read_in_the_folders_and_nothing_else() {
    let home = Shelves::new();
    let attic = home.library("Attic", "The Lantern Road", None);
    home.library("Cellar", "The Iron Gate", None);
    let ada = home.enroll("ada").await;
    let bea = home.enroll("bea").await;
    let id = home.id("ada");
    home.library("Hers", "The Glass Orchard", Some(&home.id("bea")));
    let glass = home
        .books(&bea)
        .await
        .into_iter()
        .find(|(title, _)| title == "The Glass Orchard")
        .unwrap()
        .1;
    let books = home.books(&ada).await;
    let iron = &books.iter().find(|(title, _)| title == "The Iron Gate").unwrap().1;
    let turn = home.turn_for(&id, None);
    assert_eq!(home.agent_finds(&turn).await, ["The Iron Gate", "The Lantern Road"]);
    assert_eq!(home.agent_opens(&id, iron).await, NOT_READ_YET);
    assert_eq!(home.agent_opens(&id, &glass).await, "book_not_found", "it is only hers");
    assert_eq!(home.agent_opens(&home.id("bea"), &glass).await, NOT_READ_YET);

    home.only_sees("ada", &[&attic]);
    assert_eq!(home.agent_finds(&turn).await, ["The Lantern Road"]);
    assert_eq!(home.agent_opens(&id, iron).await, "book_not_found");

    home.change("UPDATE reader_permission SET intelligence=0", []);
    assert_eq!(home.agent_opens(&id, iron).await, "permission_denied");
    home.change("UPDATE reader_permission SET intelligence=1", []);
    home.turn_off("ada");
    assert_eq!(home.agent_opens(&id, iron).await, "sign_in_required");
}

#[tokio::test]
async fn an_agent_keeps_to_the_readers_age_limit_across_libraries() {
    let (home, _north) = Shelves::reaching(connect);
    home.library("Attic", "The Lantern Road", None);
    let ada = home.enroll("ada").await;
    let bea = home.enroll("bea").await;
    let (id, bea_id) = (home.id("ada"), home.id("bea"));
    bind(&home.house, &id, &RESTRICTED);
    bind(&home.house, &bea_id, &OWNER);
    home.books(&ada).await;
    home.rate("The Lantern Road", 16);
    home.only_sees("bea", &["@north/1"]);
    let books = home.books(&bea).await;
    let riverside = &books.iter().find(|(title, _)| title == "Riverside Tales").unwrap().1;
    assert_eq!(home.agent_opens(&bea_id, riverside).await, NOT_READ_YET);
    assert_eq!(home.agent_opens(&id, riverside).await, "book_not_found");
    let found = home.agent_finds(&home.turn_for(&id, None)).await;
    assert!(!found.contains(&"The Lantern Road".to_owned()), "{found:?}");
}

#[tokio::test]
async fn an_agent_reads_the_title_of_a_noted_book_from_an_added_or_a_lenders_library() {
    let (home, _north) = Shelves::reaching(connect);
    let cellar = home.library("Cellar", "The Iron Gate", None);
    let ada = home.enroll("ada").await;
    let bea = home.enroll("bea").await;
    let (id, bea_id) = (home.id("ada"), home.id("bea"));
    bind(&home.house, &id, &OWNER);
    home.only_sees("bea", &[&cellar]);
    sync(&home.house, &[&ada]).await;
    let lantern = home.called(&ada, "The Lantern").await;
    let lent = home.lends(&ada, &lantern, &bea_id).await;
    assert_eq!(lent.status, 201, "{}", lent.body);
    let opened = home.prepares(&bea, &lantern).await.body;
    let edition = opened["editionId"].as_str().unwrap();
    for (reader, cookie) in [(&id, &ada), (&bea_id, &bea)] {
        home.change(
            "INSERT INTO reader_note(id,principal_id,book_id,edition_id,href,start_offset,end_offset,quote,body,created_at,updated_at)
             SELECT 'note-' || ?1,?1,?2,?3,href,0,5,substr(text,1,5),'Mine',1,1 FROM reading_resource WHERE edition_id=?3
             AND length(text)>5 LIMIT 1",
            [reader, &lantern, edition],
        );
        let found = home.own_agent(cookie, "list_notes").await;
        assert_eq!(found["notes"][0]["bookTitle"], "The Lantern", "{found}");
    }
}
