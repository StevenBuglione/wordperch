use serde_json::{Value, json};

use super::world::{ANN, BOB, Sent, TV, World};

struct Listening {
    world: World,
    id: String,
    version: Value,
}

impl Listening {
    async fn new() -> Self {
        let world = World::new().await;
        let (id, book) = world.book().await;
        Self {
            version: book["version"].clone(),
            world,
            id,
        }
    }

    async fn save(&self, who: &str, at: i64, operation: &str, guard: (&str, &str)) -> Sent {
        let body = json!({"version": self.version, "part": 1, "atMs": at, "device": "Ann's phone"});
        let headers = [("idempotency-key", operation), ("wordperch-reader", ANN), guard];
        let path = format!("me/audiobooks/{}/place", self.id);
        self.world.send(who, "PUT", &path, &body, &headers).await
    }

    async fn save_on_the_tv(&self, at: i64, expected: Option<i32>) -> Sent {
        let mut body = json!({"version": self.version, "part": 0, "atMs": at});
        if let Some(expected) = expected {
            body["expectedRevision"] = json!(expected);
        }
        let path = format!("display/me/audiobooks/{}/place", self.id);
        self.world.send(TV, "PUT", &path, &body, &[]).await
    }
}

const FIRST: (&str, &str) = ("if-none-match", "*");

#[tokio::test]
async fn a_phone_and_a_tv_never_overwrite_each_others_place() {
    let listening = Listening::new().await;
    let path = format!("me/audiobooks/{}/place", listening.id);
    assert_eq!(listening.world.ask(ANN, &path).await.status, 204);
    let saved = listening.save(ANN, 5_000, "operation-0000001", FIRST).await;
    assert_eq!((saved.status, saved.header("etag")), (200, "\"1\""));
    let place = saved.json();
    assert_eq!(
        (&place["part"], &place["atMs"], &place["heardMs"], &place["savedBy"]),
        (&json!(1), &json!(5_000), &json!(65_000), &json!("Ann's phone"))
    );
    let again = listening.save(ANN, 5_000, "operation-0000001", FIRST).await;
    assert_eq!(again.json(), place);
    let tv = listening.save_on_the_tv(9_000, Some(1)).await.json();
    assert_eq!(tv["saved"], json!(true));
    assert_eq!(tv["place"]["savedBy"], json!("Living room"));
    let late = listening
        .save(ANN, 7_000, "operation-0000002", ("if-match", "\"1\""))
        .await;
    assert_eq!((late.status, late.header("etag")), (412, "\"2\""));
    assert_eq!(late.json()["code"], json!("checkpoint_changed"));
    assert_eq!(late.json()["current"], tv["place"]);
    let late = listening.save_on_the_tv(1, Some(1)).await.json();
    assert_eq!((&late["saved"], &late["place"]), (&json!(false), &tv["place"]));
    let next = listening
        .save(ANN, 7_000, "operation-0000003", ("if-match", "\"2\""))
        .await;
    assert_eq!(next.status, 200);
    let listed = listening.world.get(TV, "display/me/audiobooks").await;
    assert_eq!(listed["audiobooks"][0]["place"], next.json());
}

#[tokio::test]
async fn an_old_place_never_undoes_a_new_reading() {
    let listening = Listening::new().await;
    let world = &listening.world;
    let path = format!("me/audiobooks/{}/place", listening.id);
    let began = |sent: &Sent| sent.header("wordperch-reading-began").to_owned();
    assert_eq!(began(&world.ask(ANN, &path).await), "0");
    let first = listening.save(ANN, 5_000, "operation-0000001", FIRST).await;
    assert_eq!(began(&first), "0");
    let sends = async |at: i64, operation: &str, revision: &str, more: (&str, &str)| {
        let body = json!({"version": listening.version, "part": 0, "atMs": at});
        let headers = [
            ("idempotency-key", operation),
            ("wordperch-reader", ANN),
            ("if-match", revision),
            more,
        ];
        world.send(ANN, "PUT", &path, &body, &headers).await
    };
    let again = sends(0, "operation-0000002", "\"1\"", ("wordperch-new-reading", "true")).await;
    assert_eq!((again.status, began(&again)), (200, "2".to_owned()));
    let old = sends(9_000, "operation-0000003", "\"2\"", ("wordperch-reading-began", "0")).await;
    assert_eq!((old.status, began(&old)), (412, "2".to_owned()));
    assert_eq!(old.json()["current"], again.json());
    let on = sends(9_000, "operation-0000004", "\"2\"", ("wordperch-reading-began", "2")).await;
    assert_eq!((on.status, began(&on)), (200, "2".to_owned()));
}

#[tokio::test]
async fn a_place_needs_its_checks_and_its_own_reader() {
    let listening = Listening::new().await;
    let unguarded = listening.save(ANN, 1, "operation-0000001", ("x-none", "")).await;
    assert_eq!(unguarded.code(), (428, "checkpoint_preconditions".to_owned()));
    let other = listening.save(BOB, 1, "operation-0000001", FIRST).await;
    assert_eq!(other.code(), (409, "checkpoint_reader_changed".to_owned()));
    listening.save(ANN, 1, "operation-0000001", FIRST).await;
    let reused = listening.save(ANN, 2, "operation-0000001", FIRST).await;
    assert_eq!(reused.code(), (409, "operation_reused".to_owned()));
    let path = format!("me/audiobooks/{}/place", listening.id);
    assert_eq!(
        listening.world.ask(BOB, &path).await.status,
        204,
        "places are each reader's own"
    );
}

#[tokio::test]
async fn a_place_in_files_that_changed_is_not_taken() {
    let listening = Listening::new().await;
    listening.world.put("Tide/0.mp3", b"an opening");
    listening.world.scan().await;
    let changed = (409, "audiobook_changed".to_owned());
    let phone = listening.save(ANN, 1, "operation-0000001", FIRST).await;
    assert_eq!(phone.code(), changed);
    assert_eq!(listening.save_on_the_tv(1, None).await.code(), changed);
}
