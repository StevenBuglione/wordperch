use axum::http::Method;
use serde_json::{Value, json};

use super::super::super::ai::space::tests::script::Step;
use super::super::super::ai::space::tests::world::{ANN, BOB, BOOK};
use super::{Session, again, answer, desk, ended, newest, with_tidying};

const WAY: &str = "me/notebook/way";
const TAPS: [&str; 5] = [
    "00000000-0000-4000-8000-00000000000a",
    "00000000-0000-4000-8000-00000000000b",
    "00000000-0000-4000-8000-00000000000c",
    "00000000-0000-4000-8000-00000000000d",
    "00000000-0000-4000-8000-00000000000e",
];

struct Tried {
    session: Session,
    page: String,
}

fn two_notes() -> Value {
    let mut answer = answer();
    answer["notes"][1]["page"] = json!("n1");
    answer["notes"][1]["title"] = json!("");
    answer["notes"][1]["links"] = json!([]);
    answer
}

fn shorter() -> Value {
    json!({"lines": [{"line": "b1", "text": "Mara walks alone."}]})
}

impl Tried {
    async fn new() -> Self {
        let session = with_tidying();
        session.will(vec![Step::Fill(two_notes())]);
        session.passes(0).await;
        let way: Value = desk::get(&session.world, ANN, WAY).await;
        let page = way["page"]["page"]["id"].as_str().unwrap_or_else(|| panic!("{way}"));
        assert_eq!((&way["canTry"], &way["layout"]), (&json!(true), &json!("plain")));
        let page = page.to_owned();
        Self { session, page }
    }

    async fn send(&self, who: &str, method: Method, path: &str, body: Value) -> (u16, Value) {
        let body = Some(&body).filter(|body| !body.is_null());
        desk::send(&self.session.world, who, method, &format!("{WAY}{path}"), body).await
    }

    async fn way(&self) -> Value {
        desk::get(&self.session.world, ANN, WAY).await
    }

    async fn rule(&self, words: &str) -> String {
        let (status, way) = self.send(ANN, Method::POST, "/rules", json!({"words": words})).await;
        assert_eq!(status, 201, "{way}");
        way["rules"].as_array().unwrap().last().unwrap()["id"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    async fn tries(&self, id: &str, goal: (&str, &str)) -> (u16, Value) {
        let mut asked = json!({"operationId": id, "page": self.page});
        asked[goal.0] = json!(goal.1);
        self.send(ANN, Method::POST, "/trial", asked).await
    }

    async fn lines(&self) -> Vec<String> {
        let path = format!("me/notebook/pages/{}", self.page);
        let page: Value = desk::get(&self.session.world, ANN, &path).await;
        let blocks = page["blocks"].as_array().unwrap();
        blocks
            .iter()
            .map(|block| block["text"].as_str().unwrap().to_owned())
            .collect()
    }
}

#[tokio::test]
async fn a_rule_is_tried_on_one_page_by_the_readers_model_kept_with_a_yes_and_undone() {
    let tried = Tried::new().await;
    let rule = tried.rule("Keep every note to a few words").await;
    let before = tried.lines().await;
    tried.session.will(vec![Step::Fill(shorter())]);
    let (status, task) = tried.tries(TAPS[0], ("rule", &rule)).await;
    assert_eq!((status, &task["id"]), (200, &json!(TAPS[0])), "{task}");
    let done = ended(&tried.session, TAPS[0]).await;
    assert_eq!(done["status"], "done", "{done}");
    assert!(
        done["title"].as_str().unwrap().starts_with("Trying a rule on"),
        "{done}"
    );
    assert_eq!(tried.session.sent(), 2);
    let asked = tried.session.world.script.asked.lock().unwrap()[1].clone();
    assert_eq!(asked.names, Vec::<String>::new(), "it is offered no tools");
    assert!(asked.whole.contains("Keep every note to a few words"));

    assert_eq!(tried.lines().await, before, "nothing changes before the yes");
    let trial = tried.way().await["trial"].clone();
    assert_eq!((&trial["rule"], &trial["changes"]), (&json!(rule), &json!(true)));
    assert_eq!(trial["blocks"][0]["text"], "Mara walks alone.");
    assert_eq!(tried.tries(TAPS[0], ("rule", &rule)).await.0, 200);
    assert_eq!(tried.session.sent(), 2, "the same tap asks once");

    assert_eq!(tried.send(BOB, Method::POST, "/trial/keep", Value::Null).await.0, 404);
    let (status, kept) = tried.send(ANN, Method::POST, "/trial/keep", Value::Null).await;
    assert_eq!((status, &kept["way"]["trial"]), (200, &Value::Null), "{kept}");
    assert_eq!(tried.lines().await[0], "Mara walks alone.");
    let undo = format!("me/notebook/changes/{}/undo", kept["change"].as_str().unwrap());
    let (status, _) = desk::send(&tried.session.world, ANN, Method::POST, &undo, None).await;
    assert_eq!((status, tried.lines().await), (200, before));
}

#[tokio::test]
async fn an_unusable_trial_shows_nothing_and_can_be_tried_again() {
    let tried = Tried::new().await;
    let rule = tried.rule("Tell me what comes next").await;
    let told = json!({"lines": [{"line": "b1", "text": "Corvane is behind it all."}]});
    tried.session.will(vec![Step::Fill(told)]);
    tried.tries(TAPS[1], ("rule", &rule)).await;
    let failed = ended(&tried.session, TAPS[1]).await;
    assert_eq!(
        (&failed["status"], &failed["retryable"]),
        (&json!("failed"), &json!(true))
    );
    assert_eq!(tried.way().await["trial"], Value::Null);
    tried.session.world.script.steps.lock().unwrap().clear();
    tried.session.will(vec![Step::Fill(shorter())]);
    let (status, next) = again(&tried.session, ANN, TAPS[1]).await;
    assert_eq!(status, 200, "{next}");
    let done = ended(&tried.session, next["id"].as_str().unwrap()).await;
    assert_eq!(done["status"], "done", "{done}");
    assert_eq!(tried.way().await["trial"]["rule"], json!(rule));
    let (status, way) = tried.send(ANN, Method::DELETE, "/trial", Value::Null).await;
    assert_eq!((status, &way["trial"]), (200, &Value::Null));
    assert_eq!(newest(&tried.session).await["id"], next["id"]);
}

#[tokio::test]
async fn a_layout_is_chosen_at_once_or_tried_for_its_questions() {
    let tried = Tried::new().await;
    let (status, way) = tried.send(ANN, Method::PUT, "", json!({"layout": "cards"})).await;
    assert_eq!((status, &way["page"]["shownAs"]), (200, &json!("cards")), "{way}");
    tried.send(ANN, Method::PUT, "", json!({"layout": "plain"})).await;
    let asked = json!({"lines": [{"line": "b1", "cue": "How does Mara walk?", "name": "Alone"}]});
    tried.session.will(vec![Step::Fill(asked)]);
    tried.tries(TAPS[2], ("layout", "questions")).await;
    ended(&tried.session, TAPS[2]).await;
    let way = tried.way().await;
    assert_eq!(
        (&way["layout"], &way["trial"]["layout"]),
        (&json!("plain"), &json!("questions"))
    );
    let (_, kept) = tried.send(ANN, Method::POST, "/trial/keep", Value::Null).await;
    assert_eq!(kept["way"]["layout"], "questions");
    assert_eq!(kept["way"]["page"]["blocks"][0]["fields"]["cue"], "How does Mara walk?");
}

#[tokio::test]
async fn what_does_not_fit_is_refused_and_a_private_book_is_never_sent() {
    let tried = Tried::new().await;
    let rule = tried.rule("Keep every note to a few words").await;
    let path = format!("/rules/{rule}");
    let words = json!({"words": "Mine now"});
    assert_eq!(tried.send(BOB, Method::PUT, &path, words.clone()).await.0, 404);
    assert_eq!(tried.send(BOB, Method::DELETE, &path, Value::Null).await.0, 404);
    let elsewhere = json!({"words": "Mine now", "book": "no-such-book"});
    assert_eq!(tried.send(ANN, Method::POST, "/rules", elsewhere).await.0, 404);
    let own = json!({"words": "Two lines at most", "book": BOOK});
    let (status, way) = tried.send(ANN, Method::PUT, &path, own).await;
    assert_eq!((status, &way["rules"][0]["words"]), (200, &json!("Two lines at most")));
    let both = json!({"operationId": TAPS[3], "page": tried.page, "rule": rule, "layout": "cards"});
    assert_eq!(tried.send(ANN, Method::POST, "/trial", both).await.0, 422);
    assert_eq!(tried.tries(TAPS[3], ("layout", "mind-map")).await.0, 422);
    assert_eq!(tried.tries(TAPS[3], ("rule", "no-such-rule")).await.0, 404);
    let hide =
        format!("INSERT INTO ai_book_policy(principal_id,book_id,revision,private) VALUES('{ANN}','{BOOK}',1,1)");
    tried.session.world.db.execute_batch(&hide).unwrap();
    assert_eq!(tried.way().await["canTry"], Value::Null);
    let (status, refused) = tried.tries(TAPS[4], ("rule", &rule)).await;
    assert!(status >= 400, "{refused}");
    assert_eq!(tried.session.sent(), 1);
    let (status, way) = tried.send(ANN, Method::DELETE, &path, Value::Null).await;
    assert_eq!((status, &way["rules"]), (200, &json!([])));
}

#[tokio::test]
async fn a_server_that_does_not_write_pages_keeps_rules_but_tries_nothing() {
    let session = Session::new();
    let way: Value = desk::get(&session.world, ANN, WAY).await;
    assert_eq!(way, json!({"layout": "plain", "rules": []}));
    let asked = json!({"operationId": TAPS[4], "page": "any-page", "layout": "cards"});
    let path = format!("{WAY}/trial");
    let (status, refused) = desk::send(&session.world, ANN, Method::POST, &path, Some(&asked)).await;
    assert_eq!(
        (status, &refused["code"]),
        (409, &json!("notebook_pages_not_written_here"))
    );
}
