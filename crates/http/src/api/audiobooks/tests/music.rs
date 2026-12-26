use serde_json::{Value, json};

use super::world::{ANN, BOB, TV, World};

async fn set(world: &World, who: &str, path: &str, change: &Value) -> Value {
    let sent = world.send(who, "PUT", path, change, &[]).await;
    assert_eq!(sent.status, 200, "{change}: {}", sent.json());
    sent.json()
}

#[tokio::test]
async fn a_recording_has_its_own_music_for_the_whole_and_for_chapters() {
    let world = World::new().await;
    let (id, book) = world.book().await;
    assert_eq!(book["chapters"].as_array().map(Vec::len), Some(2));
    let path = format!("me/books/{id}/music");
    assert_eq!(world.get(ANN, &path).await, json!({"on": false, "chapters": []}));

    let silence = json!({"kind": "none", "available": true});
    let on = set(&world, ANN, &path, &json!({"on": true, "set": "none"})).await;
    assert_eq!(on, json!({"on": true, "book": silence, "chapters": []}));
    let quiet = json!({"set": "none", "edition": id, "chapters": ["heard:1"]});
    let chosen = set(&world, ANN, &path, &quiet).await;
    let own = json!([{"href": "heard:1", "music": silence}]);
    assert_eq!(chosen, json!({"on": true, "book": silence, "chapters": own}));
    assert_eq!(
        world.get(TV, &format!("display/{path}?edition={id}")).await["chapters"],
        own
    );
    assert_eq!(world.get(BOB, &path).await, json!({"on": false, "chapters": []}));

    let step = json!({"edition": id, "from": "heard:0", "to": "heard:1"});
    let moved = world.send(ANN, "POST", &format!("{path}/chapter"), &step, &[]).await;
    assert_eq!(
        (moved.status, moved.json()),
        (200, json!({"music": silence, "changed": false, "started": false}))
    );

    let back = json!({"on": false, "set": "nothing", "edition": id, "chapters": ["heard:1"]});
    let chosen = set(&world, TV, &format!("display/{path}"), &back).await;
    assert_eq!(chosen, json!({"on": false, "book": silence, "chapters": []}));
}

#[tokio::test]
async fn only_chapters_the_recording_has_can_be_chosen_for() {
    let world = World::new().await;
    let (id, _) = world.book().await;
    let path = format!("me/books/{id}/music");
    for chapters in [json!([]), json!(["heard:2"]), json!(["heard:1", "two"]), json!(["1"])] {
        let odd = json!({"on": true, "set": "none", "edition": id, "chapters": chapters});
        let sent = world.send(ANN, "PUT", &path, &odd, &[]).await;
        assert_eq!(sent.code(), (422, "invalid_music_choice".to_owned()), "{odd}");
    }
    assert_eq!(world.get(ANN, &path).await, json!({"on": false, "chapters": []}));
}

#[tokio::test]
async fn a_recording_that_isnt_open_to_a_reader_keeps_no_music() {
    let world = World::new().await;
    let (id, _) = world.book().await;
    world.limit(BOB, &[]);
    let path = format!("me/books/{id}/music");
    let missing = (404, "audiobook_not_found".to_owned());
    assert_eq!(world.ask(BOB, &path).await.code(), missing);
    let sent = world.send(BOB, "PUT", &path, &json!({"on": true}), &[]).await;
    assert_eq!(sent.code(), missing);
    let step = json!({"edition": id, "from": "heard:0", "to": "heard:1"});
    let sent = world.send(BOB, "POST", &format!("{path}/chapter"), &step, &[]).await;
    assert_eq!(sent.code(), missing);
}
