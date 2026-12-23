use std::sync::{Arc, Mutex};

use serde_json::json;
use wordperch_intelligence_api::providers::BoxFuture;
use wordperch_intelligence_api::voice::acts::{Answer, Call, Hands, Source, Typed};

use super::script::{Step, say};
use super::world::{ANN, BOOK, World};

#[derive(Default)]
struct App(Mutex<(Vec<String>, Vec<Call>)>);

impl Hands for App {
    fn book(&self) -> &str {
        BOOK
    }

    fn turn(&self) -> u64 {
        0
    }

    fn wrote(&self, message: &str) {
        self.0.lock().unwrap().0.push(message.to_owned());
    }

    fn call(&self, call: Call) -> BoxFuture<'static, Answer> {
        self.0.lock().unwrap().1.push(call);
        Box::pin(async { Ok(json!({"action": "bookmark", "state": "saved"})) })
    }
}

#[tokio::test]
async fn a_chat_message_is_the_request_its_own_turn_acts_on() {
    let world = World::new();
    let app = Arc::new(App::default());
    let hands: Arc<dyn Hands> = Arc::<App>::clone(&app);
    let seat = world.api.floor.take(ANN, hands);
    let thread = world.chat(ANN).await;
    let steps = vec![Step::Call("bookmark_passage", json!({})), say(&["Saved."])];
    world.ask(ANN, &thread, "Bookmark this.", steps).await;
    drop(seat);
    let page = world.get(ANN, &format!("me/ai/threads/{thread}")).await;
    let message = page["messages"][0]["id"].as_str().unwrap().to_owned();
    let (written, calls) = std::mem::take(&mut *app.0.lock().unwrap());
    assert_eq!(written, std::slice::from_ref(&message), "noted as it arrived");
    let text = "Bookmark this.".to_owned();
    let sources: Vec<Source> = calls.into_iter().map(|call| call.source).collect();
    assert_eq!(sources, [Source::Typed(Typed { message, text })]);
}
