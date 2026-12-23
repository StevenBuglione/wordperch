use super::*;

async fn installed() -> World {
    let world = World::new(passing()).await;
    world.get(CLAUDE).await;
    world.until(CLAUDE, |item| state(item) == "INSTALLED").await;
    world
}

async fn signed_in(world: &World) -> String {
    let cookie = world.reader("ada").await;
    let (_, me) = send(&world.server, "GET", "me", &cookie, Value::Null).await;
    let id = me["id"].as_str().unwrap();
    let runtime = world.host.runtime.as_ref().unwrap();
    world.engine.keep_volume(&runtime.volume_name("claude", id).unwrap());
    world
        .home
        .db
        .execute(
            "INSERT INTO reader_credential(handle,principal_id,kind,provider,method,ciphertext,created_at,updated_at)
             VALUES('h1',?,'intelligence','claude','oauth',x'00',1,1)",
            [id],
        )
        .unwrap();
    cookie
}

fn sign_ins(world: &World) -> (usize, i64) {
    let query = "SELECT count(*) FROM reader_credential";
    let kept = world.home.db.query_row(query, [], |row| row.get(0)).unwrap();
    (world.engine.volumes().len(), kept)
}

#[tokio::test]
async fn removing_an_ai_asks_what_happens_to_its_sign_ins() {
    let world = installed().await;
    let reader = signed_in(&world).await;
    let path = "admin/marketplace/wordperch-claude";
    let (status, answer) = world.send("DELETE", path, Value::Null).await;
    assert_eq!((status, &answer["code"]), (400, &json!("sign_ins_choice_needed")));
    assert_eq!(state(&world.item(CLAUDE).await), "INSTALLED");

    world.ok("DELETE", &format!("{path}?signIns=keep"), Value::Null).await;
    assert_eq!(state(&world.item(CLAUDE).await), "GET");
    assert_eq!(sign_ins(&world), (1, 1), "the sign-in is kept for next time");
    let left = world.host.images.images().await.remove("claude").unwrap_or_default();
    assert!(left.current.is_none() && left.previous.is_none(), "its program is gone");
    assert_eq!(world.offered(&reader).await, Vec::<String>::new());

    world.get(CLAUDE).await;
    world.until(CLAUDE, |item| state(item) == "INSTALLED").await;
    world.ok("DELETE", &format!("{path}?signIns=delete"), Value::Null).await;
    assert_eq!(sign_ins(&world), (0, 0));
    let (status, _) = world.send("DELETE", &format!("{path}?signIns=keep"), Value::Null).await;
    assert_eq!(status, 404);
}

#[tokio::test]
async fn sign_ins_are_never_said_to_be_deleted_when_they_cannot_be() {
    let home = Home::new();
    let world = World::at(home, passing()).await;
    world.get(CLAUDE).await;
    world.until(CLAUDE, |item| state(item) == "INSTALLED").await;
    let without = AgentHost::unavailable(
        wordperch_agents::service::Engines::unavailable(wordperch_agents::host::NO_ENGINE),
        "daily",
        Arc::new(wordperch_agents::recipes::book::Recipes::only_bundled()),
    );
    let server = world.home.server(Some(shelf()), Some(Arc::new(without)));
    let path = "admin/marketplace/wordperch-claude?signIns=delete";
    let (status, answer) = send(&server, "DELETE", path, &world.home.owner, Value::Null).await;
    assert_eq!((status, &answer["code"]), (409, &json!("sign_ins_not_deleted")));
    let (_, plugins) = send(&server, "GET", "admin/plugins", &world.home.owner, Value::Null).await;
    assert!(plugins.to_string().contains(CLAUDE), "it stays installed");
}

#[tokio::test]
async fn deleting_sign_ins_keeps_those_of_another_server_on_the_same_podman() {
    let world = installed().await;
    signed_in(&world).await;
    let other = format!("wp-agent-claude-{}", "0f".repeat(16));
    world.engine.keep_volume(&other);
    let path = "admin/marketplace/wordperch-claude?signIns=delete";
    world.ok("DELETE", path, Value::Null).await;
    assert_eq!(world.engine.volumes(), [other]);
}
