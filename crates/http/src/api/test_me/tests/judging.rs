use super::super::super::ai::space::tests::script::Step;
use super::super::super::ai::space::tests::world::ORIGIN;
use super::*;

const SAID: &str = "The rope broke, and I think Gandalf told nobody.";

impl World {
    async fn judged_at(&self, local: &str, cookie: &str, body: &Value) -> (u16, Vec<Value>) {
        let request = Request::builder()
            .method(Method::POST)
            .uri(format!("/api/v2/{local}"))
            .header(header::COOKIE, cookie)
            .header(header::ORIGIN, ORIGIN)
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()))
            .unwrap();
        let reply = Box::pin(serve(&self.api, request, route(&Method::POST, local).unwrap()))
            .await
            .unwrap();
        let status = reply.status().as_u16();
        let bytes = axum::body::to_bytes(reply.into_body(), usize::MAX).await.unwrap();
        let lines = bytes.split(|&byte| byte == b'\n').filter(|line| !line.is_empty());
        (
            status,
            lines.map(|line| serde_json::from_slice(line).unwrap()).collect(),
        )
    }

    pub(super) async fn says(&self, body: &Value) -> (u16, Vec<Value>) {
        let cookie = format!("wordperch-reader={}", cookie_of(ANN));
        self.judged_at(&format!("books/{BOOK}/test-me/words"), &cookie, body)
            .await
    }

    pub(super) fn scripted(&self, step: Step) {
        self.script.steps.lock().unwrap().push_back(step);
    }

    pub(super) fn last_asked(&self) -> String {
        self.script.asked.lock().unwrap().last().unwrap().whole.clone()
    }
}

pub(super) fn answer(round: &Value) -> Value {
    let words = round["questions"].as_array().unwrap().last().unwrap();
    json!({
        "operationId": wordperch_store::uuid().unwrap(),
        "round": round["round"], "question": words["id"], "said": SAID,
    })
}

pub(super) fn states(lines: &[Value]) -> Vec<&str> {
    lines.iter().map(|line| line["state"].as_str().unwrap()).collect()
}

pub(super) fn texts(points: &Value) -> Vec<&str> {
    let points = points.as_array().unwrap();
    points.iter().map(|point| point["text"].as_str().unwrap()).collect()
}

#[tokio::test]
async fn an_answer_to_the_kept_question_is_judged_with_one_request() {
    let world = World::new();
    world.tell();
    world.keep();
    let round = world.phone(ANN).await;
    assert_eq!(world.requests(), 0);
    world.scripted(Step::Fill(json!({"covered": [1, 9]})));
    let body = answer(&round);
    let (status, lines) = world.says(&body).await;
    assert_eq!((status, states(&lines)), (200, vec!["making", "ready"]), "{lines:?}");
    serde_json::from_value::<TestJudged>(lines[1].clone()).unwrap();
    assert_eq!(texts(&lines[1]["covered"]), ["The rope is broken"]);
    assert_eq!(texts(&lines[1]["left"]), ["Nobody asked Nora"]);
    assert_eq!(lines[1]["left"][0]["from"][0]["href"], "three");
    let asked = world.last_asked();
    assert!(asked.contains(SAID) && asked.contains(WHY));
    assert!(
        !asked.contains("married") && !asked.contains("drowned"),
        "past the place: {asked}"
    );
    let (_, again) = world.says(&body).await;
    assert_eq!(
        (states(&again), world.requests()),
        (vec!["failed"], 1),
        "never asked twice"
    );
}

#[tokio::test]
async fn without_a_kept_question_the_chapter_judges_and_every_point_needs_a_passage() {
    let world = World::new();
    world.tell();
    let round = world.phone(ANN).await;
    let point = |text: &str, passage: i64, quote: &str, covered: bool| json!({"text": text, "passages": [passage], "quote": quote, "covered": covered});
    let scene = 13;
    world.scripted(Step::Fill(json!({"points": [
        point("Tomas finds a broken oar", scene, "Tomas found the broken oar", true),
        point("He hides it at Pellworth", scene, "under the bridge at Pellworth", false),
        point("Tomas drowned", scene, "Tomas drowned at Harrowgate", false),
        point("Gandalf told nobody", scene, "I think Gandalf told nobody", true),
        point("The oar went to Sauron", scene, "Tomas found the broken oar", true),
    ]})));
    let (_, lines) = world.says(&answer(&round)).await;
    assert_eq!(states(&lines), ["making", "ready"], "{lines:?} {}", world.last_asked());
    assert_eq!(texts(&lines[1]["covered"]), ["Tomas finds a broken oar"]);
    assert_eq!(texts(&lines[1]["left"]), ["He hides it at Pellworth"]);
    assert_eq!(lines[1]["covered"][0]["from"][0]["quote"], "Tomas found the broken oar");
    let asked = world.last_asked();
    assert!(!asked.contains("ferry again"), "only that chapter: {asked}");
}

#[tokio::test]
async fn a_judging_nobody_can_use_fails_and_shows_no_points() {
    let world = World::new();
    world.tell();
    let round = world.phone(ANN).await;
    world.scripted(Step::Fill(json!({"points": []})));
    let (_, lines) = world.says(&answer(&round)).await;
    assert_eq!(lines, [json!({"state": "making"}), json!({"state": "failed"})]);
}

#[tokio::test]
async fn a_reader_who_moved_or_has_no_ai_is_not_judged() {
    let world = World::new();
    world.tell();
    let round = world.phone(ANN).await;
    let body = answer(&round);
    world.read(ANN, "e1", "four", AT - 1);
    assert_eq!(world.says(&body).await, (200, vec![json!({"state": "none"})]));
    let body = answer(&world.phone(ANN).await);
    let private = "INSERT INTO ai_book_policy(principal_id,book_id,revision,private) VALUES(?,?,1,1)";
    world.db.execute(private, [ANN, BOOK]).unwrap();
    assert_eq!(world.says(&body).await, (200, vec![json!({"state": "none"})]));
    assert_eq!(world.requests(), 0);
}

#[tokio::test]
async fn a_book_made_private_while_it_is_judged_shows_nothing() {
    let world = World::new();
    world.tell();
    world.keep();
    let round = world.phone(ANN).await;
    world.scripted(Step::Private(BOOK));
    world.scripted(Step::Fill(json!({"covered": [1, 2]})));
    let (_, lines) = world.says(&answer(&round)).await;
    assert_eq!(lines, [json!({"state": "making"}), json!({"state": "failed"})]);
}

#[tokio::test]
async fn only_a_whole_answer_to_the_last_question_is_taken() {
    let world = World::new();
    world.tell();
    let good = answer(&world.phone(ANN).await);
    let long = "a".repeat(2_001);
    for (key, value) in [
        ("said", json!("  ")),
        ("said", json!(long)),
        ("question", json!("q1")),
        ("operationId", json!("one")),
    ] {
        let mut body = good.clone();
        body[key] = value;
        let (status, refused) = world.says(&body).await;
        assert_eq!(
            (status, refused[0]["code"].as_str()),
            (422, Some("invalid_question")),
            "{key}"
        );
    }
    let mut body = good.clone();
    body["points"] = json!([]);
    assert_eq!(world.says(&body).await.0, 400);
    let mut body = good;
    body["said"] = json!("a".repeat(20_000));
    assert_eq!(world.says(&body).await.0, 413);
    assert_eq!(world.requests(), 0);
}

#[tokio::test]
async fn a_tv_has_its_own_readers_answer_judged() {
    let world = World::new();
    world.tell();
    world.keep();
    let local = format!("display/books/{BOOK}/test-me/words");
    let body = answer(&world.phone(ANN).await);
    world.scripted(Step::Fill(json!({"covered": []})));
    let (status, lines) = world.judged_at(&local, &world.paired(ANN), &body).await;
    assert_eq!((status, states(&lines)), (200, vec!["making", "ready"]), "{lines:?}");
    assert_eq!(texts(&lines[1]["left"]).len(), 2);
    let phone = format!("wordperch-reader={}", cookie_of(ANN));
    assert_eq!(world.judged_at(&local, &phone, &body).await.0, 401);
    let (status, others) = world.judged_at(&local, &world.paired(BOB), &body).await;
    assert_eq!((status, others), (200, vec![json!({"state": "none"})]));
    assert_eq!(world.requests(), 1);
}
