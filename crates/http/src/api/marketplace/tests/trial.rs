use super::*;

const TRIAL: &str = "wordperch-antigravity";
const TERMS: &str = "https://antigravity.google/terms/";

#[tokio::test]
async fn an_ai_off_by_default_shows_its_makers_terms_and_installs_nothing_without_them() {
    let mut world = World::new(passing()).await;
    let list = world.ok("GET", "admin/marketplace", Value::Null).await;
    assert!(!list.to_string().contains(TRIAL), "off until the operator turns it on");

    let host = Arc::clone(&world.host);
    world.server = world.home.offering(Some(shelf()), Some(host), &[TRIAL]);
    let item = world.item(TRIAL).await;
    assert_eq!(state(&item), "GET", "{item}");
    let program = &item["program"];
    assert_eq!(
        (&program["vendor"], &program["terms"], &program["accepted"]),
        (&json!("Google"), &json!(TERMS), &json!(false))
    );

    let path = format!("admin/marketplace/{TRIAL}/get");
    for terms in [Value::Null, json!("https://example.test/other-terms")] {
        let mut asked = world.asked(TRIAL).await;
        asked["terms"] = terms;
        let (status, answer) = world.send("POST", &path, asked).await;
        assert_eq!((status, &answer["code"]), (409, &json!("terms_needed")));
    }
    let plugins = world.ok("GET", "admin/plugins", Value::Null).await;
    assert!(!plugins.to_string().contains(TRIAL), "nothing was installed: {plugins}");
}

#[tokio::test]
async fn an_ai_with_its_own_program_isnt_offered_without_a_sandbox() {
    let home = Home::new();
    let host = AgentHost::unavailable(
        wordperch_agents::service::Engines::unavailable(wordperch_agents::host::NO_ENGINE),
        "daily",
        Arc::new(wordperch_agents::recipes::book::Recipes::only_bundled()),
    );
    let server = home.offering(Some(shelf()), Some(Arc::new(host)), &[TRIAL]);
    let (_, list) = send(&server, "GET", "admin/marketplace", &home.owner, Value::Null).await;
    let items = list["items"].as_array().unwrap();
    let item = items.iter().find(|item| item["id"] == TRIAL).unwrap();
    assert_eq!(state(item), "UNAVAILABLE");
    let asked = json!({ "version": item["version"], "permissions": item["permissions"], "terms": TERMS });
    let path = format!("admin/marketplace/{TRIAL}/get");
    let (status, answer) = send(&server, "POST", &path, &home.owner, asked).await;
    assert_eq!((status, &answer["code"]), (409, &json!("sandbox_unavailable")));
    let (_, plugins) = send(&server, "GET", "admin/plugins", &home.owner, Value::Null).await;
    assert!(!plugins.to_string().contains(TRIAL), "nothing was installed: {plugins}");
}
