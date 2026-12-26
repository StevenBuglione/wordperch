use serde_json::{Value, json};
use wordperch_mcp_api::turn::{TurnBudget, TurnFor};
use wordperch_testkit::library::data::{OWNER, RESTRICTED};

use super::Shelves;
use crate::api::browse::tests::linked::{bind, connect};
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
            thread: None,
            turn: format!("turn-{reader}-{}", book.unwrap_or_default()),
            live: None,
            drawing: None,
            passage: None,
            spoken: false,
            acts: false,
            chats: false,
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
