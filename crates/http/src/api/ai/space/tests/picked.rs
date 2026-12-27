use axum::http::Method;
use rusqlite::params;
use serde_json::{Value, json};

use super::script::{Standing, say};
use super::world::{ANN, BOOK, World};
use crate::api::ai::connected::choice_for;

const MISSING: &str = "intelligence_account_required";
const GONE: &str = "The AI account you chose isn’t connected any more. Nothing was sent.";
const PATIENCE: usize = 3000;
const PAUSE: std::time::Duration = std::time::Duration::from_millis(10);

impl World {
    fn prefers(&self, settings: &Value) {
        self.db
            .execute(
                "INSERT OR REPLACE INTO ai_preference(principal_id,revision,settings) VALUES(?,1,?)",
                params![ANN, settings.to_string()],
            )
            .unwrap();
    }

    fn stands(&self, account: &str, standing: Standing) {
        self.script
            .standing
            .lock()
            .unwrap()
            .insert(account.to_owned(), standing);
    }

    async fn puts(&self, choice: Option<&str>) -> (String, Option<String>) {
        let thread = self.chat(ANN).await;
        self.puts_in(&thread, choice).await
    }

    async fn puts_in(&self, thread: &str, choice: Option<&str>) -> (String, Option<String>) {
        self.script
            .steps
            .lock()
            .unwrap()
            .push_back(say(&["Mara is the keeper."]));
        let operation = wordperch_store::uuid().unwrap();
        let mut input = json!({"text": "Who is Mara?", "operationId": operation});
        if let Some(account) = choice {
            input["choice"] = json!({"account": account});
        }
        let path = format!("me/ai/threads/{thread}/messages");
        let mut sent = self.send(ANN, Method::POST, &path, Some(&input)).await;
        for _ in 0..PATIENCE {
            if sent.0 != 409 {
                break;
            }
            tokio::time::sleep(PAUSE).await;
            sent = self.send(ANN, Method::POST, &path, Some(&input)).await;
        }
        assert_eq!(sent.0, 200, "{}", sent.1);
        for _ in 0..PATIENCE {
            let page = self.get(ANN, &format!("me/ai/threads/{thread}")).await;
            let last = page["messages"].as_array().unwrap().last().unwrap();
            if page["thread"]["liveTask"].is_null() && last["role"] == "assistant" {
                return self.ended(last, &operation);
            }
            tokio::time::sleep(PAUSE).await;
        }
        panic!("the question never ended");
    }

    fn ended(&self, answer: &Value, operation: &str) -> (String, Option<String>) {
        let unasked = self.script.steps.lock().unwrap().pop_back().is_some();
        let parts = answer["parts"].as_array().unwrap();
        if let Some(problem) = parts.iter().find(|part| part["type"] == "problem") {
            assert!(unasked, "something was sent: {answer}");
            assert_eq!(problem["message"], GONE);
            return (String::new(), problem["code"].as_str().map(str::to_owned));
        }
        let sql = "SELECT provider->>'$.id' FROM ai_task WHERE id=?";
        (self.db.query_row(sql, [operation], |row| row.get(0)).unwrap(), None)
    }

    async fn default_of_a_new_chat(&self) -> Value {
        self.get(ANN, "me/ai/models").await["defaults"]["ask"]["account"].clone()
    }
}

fn by(account: &str) -> (String, Option<String>) {
    (account.to_owned(), None)
}

fn missing() -> (String, Option<String>) {
    (String::new(), Some(MISSING.to_owned()))
}

#[tokio::test]
async fn an_account_picked_as_default_never_becomes_another_one() {
    let world = World::new();
    assert_eq!(Box::pin(world.puts(Some("account:small"))).await, by("account:small"));
    world.prefers(&json!({"defaultModel": "account:large"}));
    assert_eq!(Box::pin(world.puts(Some("account:large"))).await, by("account:large"));

    world.stands("large", Standing::SignedOut);
    assert_eq!(world.default_of_a_new_chat().await, "account:large");
    assert_eq!(Box::pin(world.puts(None)).await, missing());
    world.db.execute("DELETE FROM ai_thread", []).unwrap();
    world.prefers(&json!({"defaultModel": "account:removed"}));
    assert_eq!(world.default_of_a_new_chat().await, "account:removed");
    assert_eq!(Box::pin(world.puts(None)).await, missing());
}

#[tokio::test]
async fn a_chat_keeps_its_own_account_when_that_is_missing() {
    let world = World::new();
    let thread = world.chat(ANN).await;
    assert_eq!(
        Box::pin(world.puts_in(&thread, Some("account:large"))).await,
        by("account:large")
    );
    world.stands("large", Standing::SignedOut);
    assert_eq!(Box::pin(world.puts_in(&thread, None)).await, missing());
    let removed = r#"UPDATE ai_thread SET choice='{"account":"account:removed"}'"#;
    world.db.execute(removed, []).unwrap();
    let shown = world.get(ANN, &format!("me/ai/threads/{thread}")).await;
    assert_eq!(shown["thread"]["choice"]["account"], "account:removed");
    assert_eq!(Box::pin(world.puts_in(&thread, None)).await, missing());
    assert_eq!(
        Box::pin(world.puts_in(&thread, Some("account:small"))).await,
        by("account:small")
    );
}

#[tokio::test]
async fn an_account_that_is_still_starting_is_not_missing() {
    let world = World::new();
    world.prefers(&json!({"defaultModel": "account:large"}));
    world.stands("large", Standing::Starting);
    assert_eq!(Box::pin(world.puts(None)).await, by("account:large"));
}

impl World {
    async fn chosen_for_recaps(&self, settings: &Value) -> Result<Option<String>, ()> {
        self.prefers(settings);
        let chosen = choice_for(&self.api, ANN, Some(BOOK), "recap", None);
        Box::pin(chosen).await.map_err(|_| ())
    }
}

#[tokio::test]
async fn automatic_goes_on_to_the_next_connected_account() {
    let world = World::new();
    world.stands("small", Standing::SignedOut);
    let found = world.chosen_for_recaps(&json!({"defaultModel": "auto"})).await;
    assert_eq!(found, Ok(Some("account:large".into())));
}

#[tokio::test]
async fn an_account_picked_for_one_task_never_becomes_the_default() {
    let world = World::new();
    let picked = json!({"defaultModel": "account:small", "tasks": {"recap": "account:large"}});
    assert_eq!(world.chosen_for_recaps(&picked).await, Ok(Some("account:large".into())));
    world.stands("large", Standing::SignedOut);
    assert_eq!(
        world.chosen_for_recaps(&picked).await,
        Err(()),
        "the picked one is missing"
    );
    let default_only = json!({"defaultModel": "account:small"});
    assert_eq!(
        world.chosen_for_recaps(&default_only).await,
        Ok(Some("account:small".into()))
    );
}
