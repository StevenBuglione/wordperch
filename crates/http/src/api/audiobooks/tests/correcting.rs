use serde_json::{Value, json};

use super::shelving::Shelf;

#[tokio::test]
async fn an_admin_corrects_the_chapters_everyone_sees() {
    let shelf = Shelf::new(None).await;
    let recording = shelf.only().await["recording"]["id"].as_str().unwrap().to_owned();
    let path = format!("admin/audiobooks/{recording}/chapters");
    let owner = shelf.house.owner.clone();
    let told = shelf.ask(&owner, "GET", &path, Value::Null).await;
    assert_eq!((told.status, &told.body["revision"]), (200, &json!(0)));
    let version = told.body["version"].clone();
    let rename = json!({"version": version, "revision": 0, "kind": "title", "chapter": 1, "title": "The Storm"});

    for (method, body) in [("GET", Value::Null), ("POST", rename.clone())] {
        let refused = shelf.ask(&shelf.ann, method, &path, body).await;
        assert_eq!(refused.status, 403, "{method}: {}", refused.body);
    }
    let named = shelf.ask(&owner, "POST", &path, rename.clone()).await;
    assert_eq!(
        (named.status, &named.body["revision"]),
        (200, &json!(1)),
        "{}",
        named.body
    );
    let seen = shelf.get(&format!("me/audiobooks/{recording}")).await;
    assert_eq!(seen["chapters"], named.body["chapters"]);
    assert_eq!(seen["chapters"][1]["title"], json!("The Storm"));
    assert_eq!(seen["version"], version);

    let again = shelf.ask(&owner, "POST", &path, rename).await;
    assert_eq!((again.status, &again.body["code"]), (409, &json!("audiobook_changed")));
    for odd in [
        json!({"kind": "title", "chapter": 1}),
        json!({"kind": "undo", "chapter": 1}),
        json!({"kind": "remove", "chapter": 1}),
        json!({"kind": "start", "chapter": 0, "startMs": 500}),
    ] {
        let mut odd = odd;
        odd["version"] = version.clone();
        odd["revision"] = json!(1);
        let refused = shelf.ask(&owner, "POST", &path, odd.clone()).await;
        assert_eq!(refused.status, 400, "{odd}: {}", refused.body);
    }
    let undo = json!({"version": version, "revision": 1, "kind": "undo"});
    let back = shelf.ask(&owner, "POST", &path, undo).await;
    assert_eq!(back.body, told.body);
    let missing = shelf
        .ask(&owner, "GET", "admin/audiobooks/nothing/chapters", Value::Null)
        .await;
    assert_eq!(missing.status, 404);
}
