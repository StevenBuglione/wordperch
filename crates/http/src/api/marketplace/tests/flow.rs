use super::*;

const AI: [&str; 3] = [CHATGPT, CLAUDE, "wordperch-opencode"];

#[tokio::test]
async fn a_new_server_offers_every_ai_and_has_none_installed() {
    let world = World::new(passing()).await;
    for id in AI {
        let item = world.item(id).await;
        assert_eq!(state(&item), "GET", "{item}");
        assert!(item["installed"].is_null());
        assert_eq!(item["program"]["accepted"], false);
        assert!(item["program"]["terms"].as_str().unwrap().starts_with("https://"));
    }
    let plugins = world.ok("GET", "admin/plugins", Value::Null).await;
    assert!(!plugins.to_string().contains("wordperch-claude"), "{plugins}");
    let reader = world.reader("ada").await;
    assert_eq!(world.offered(&reader).await, Vec::<String>::new());
    let settings = world.ok("GET", "admin/settings", Value::Null).await;
    assert_eq!(settings["claudeOffered"], false, "{settings}");
    assert_eq!(settings["codexOffered"], false);
}

#[tokio::test]
async fn one_request_takes_claude_from_its_terms_to_sign_in() {
    let gate = Arc::new(Semaphore::new(0));
    let world = World::new(waiting_for(&gate)).await;
    let reader = world.reader("ada").await;
    let mut refused = world.asked(CLAUDE).await;
    refused["terms"] = Value::Null;
    let path = "admin/marketplace/wordperch-claude/get";
    let (status, answer) = world.send("POST", path, refused.clone()).await;
    assert_eq!((status, &answer["code"]), (409, &json!("terms_needed")));
    refused["terms"] = json!("https://example.test/other-terms");
    assert_eq!(world.send("POST", path, refused).await.0, 409);
    assert_eq!(state(&world.item(CLAUDE).await), "GET", "nothing was installed");

    world.vendor.registry.hold_file(DOWNLOAD, 6);
    let started = world.get(CLAUDE).await;
    assert_eq!(state(&started), "INSTALLING");
    assert_eq!(step(&started, "PLUGIN"), "DONE");
    let downloading = world.until(CLAUDE, |item| item["progress"]["total"].is_number()).await;
    assert_eq!(step(&downloading, "DOWNLOAD"), "NOW");
    assert_eq!(step(&downloading, "SIGN_IN"), "WAITING");
    let progress = &downloading["progress"];
    assert!(progress["received"].as_i64() < progress["total"].as_i64());

    world.vendor.registry.release_file(DOWNLOAD);
    let checking = world
        .until(CLAUDE, |item| {
            item["progress"]["steps"][3]["state"] == "NOW" && state(item) == "INSTALLING"
        })
        .await;
    assert_eq!(step(&checking, "PREPARE"), "DONE");
    gate.add_permits(1);
    let done = world.until(CLAUDE, |item| state(item) == "INSTALLED").await;
    assert!(done["progress"].is_null());
    assert_eq!(done["program"]["installed"], "9.0.0");
    assert_eq!(done["reviewed"], true);
    assert_eq!(
        world.offered(&reader).await,
        ["claude"],
        "installing it is the only switch"
    );
    let settings = world.ok("GET", "admin/settings", Value::Null).await;
    assert_eq!(settings["claudeOffered"], true);
    assert_eq!(settings["claudeReaders"], true);
}

#[tokio::test]
async fn an_install_can_be_cancelled_and_tried_again() {
    let world = World::new(passing()).await;
    world.vendor.registry.hold_file(DOWNLOAD, 6);
    world.get(CLAUDE).await;
    let cancelled = world
        .ok("POST", "admin/marketplace/wordperch-claude/cancel", Value::Null)
        .await;
    assert_eq!(state(&cancelled), "STOPPED");
    assert_eq!(step(&cancelled, "DOWNLOAD"), "STOPPED");
    assert!(cancelled["progress"]["problem"].is_null(), "stopping is not a failure");
    assert!(world.host.images.installing().is_empty());

    world.vendor.registry.release_file(DOWNLOAD);
    let again = world.get(CLAUDE).await;
    assert_eq!(state(&again), "INSTALLING");
    world.until(CLAUDE, |item| state(item) == "INSTALLED").await;
}

#[tokio::test]
async fn chatgpt_connects_with_one_request_and_can_be_cancelled_and_tried_again() {
    let world = World::with_chatgpt().await;
    let second = "/vendor/codex-companion";
    world.vendor.registry.hold_file(second, 6);
    assert_eq!(state(&world.get(CHATGPT).await), "INSTALLING");
    let downloading = world.until(CHATGPT, |item| step(item, "DOWNLOAD") == "NOW").await;
    assert_eq!(step(&downloading, "PLUGIN"), "DONE");
    let cancel = "admin/marketplace/wordperch-codex/cancel";
    assert_eq!(state(&world.ok("POST", cancel, Value::Null).await), "STOPPED");

    world.vendor.registry.set_file(second, b"not what the vendor published");
    world.vendor.registry.release_file(second);
    world.get(CHATGPT).await;
    let failed = world.until(CHATGPT, |item| state(item) == "STOPPED").await;
    assert_eq!(
        failed["progress"]["problem"],
        "The file from OpenAI wasn't the one WordPerch expected, so it was thrown away. Try again later."
    );

    world.vendor.publish_chatgpt("9.0.0");
    world.get(CHATGPT).await;
    let done = world.until(CHATGPT, |item| state(item) == "INSTALLED").await;
    assert!(done["progress"].is_null(), "{done}");
    assert_eq!(done["program"]["installed"], "9.0.0");
    let settings = world.ok("GET", "admin/settings", Value::Null).await;
    assert_eq!(settings["codexOffered"], true, "installing it is the only switch");
}

#[tokio::test]
async fn a_changed_download_says_what_happened_in_plain_words() {
    let world = World::new(passing()).await;
    world
        .vendor
        .registry
        .set_file(DOWNLOAD, b"not what the vendor published");
    world.get(CLAUDE).await;
    let stopped = world.until(CLAUDE, |item| state(item) == "STOPPED").await;
    let problem = stopped["progress"]["problem"].as_str().unwrap();
    assert_eq!(
        problem,
        "The file from Anthropic wasn't the one WordPerch expected, so it was thrown away. Try again later."
    );
    let spanish = world.item_in_spanish(CLAUDE).await;
    assert_eq!(
        spanish["progress"]["problem"],
        "El archivo de Anthropic no era el que WordPerch esperaba, así que se descartó. Vuelve a intentarlo más tarde."
    );
    assert_eq!(
        spanish["stops"],
        "Nadie podrá preguntarle nada. Los chats ya guardados se conservan."
    );
}

#[tokio::test]
async fn a_download_that_never_arrives_points_at_the_connection() {
    let world = World::new(passing()).await;
    world.vendor.registry.lose_file(DOWNLOAD);
    world.get(CLAUDE).await;
    let stopped = world.until(CLAUDE, |item| state(item) == "STOPPED").await;
    assert_eq!(
        stopped["progress"]["problem"],
        "The download from Anthropic didn't finish. Check this server's internet connection, then try again."
    );
    let spanish = world.item_in_spanish(CLAUDE).await;
    assert_eq!(
        spanish["progress"]["problem"],
        "La descarga de Anthropic no terminó. Revisa la conexión a internet de este servidor y vuelve a intentarlo."
    );
}

#[tokio::test]
async fn an_ai_is_not_installed_without_a_sandbox() {
    let home = Home::new();
    let host = AgentHost::unavailable(
        wordperch_agents::service::Engines::unavailable(wordperch_agents::host::NO_ENGINE),
        "daily",
        Arc::new(wordperch_agents::recipes::book::Recipes::only_bundled()),
    );
    let server = home.server(Some(shelf()), Some(Arc::new(host)));
    let (_, list) = send(&server, "GET", "admin/marketplace", &home.owner, Value::Null).await;
    let items = list["items"].as_array().unwrap();
    let item = items.iter().find(|item| item["id"] == CLAUDE).unwrap();
    assert_eq!(state(item), "UNAVAILABLE");
    let asked = json!({
        "version": item["version"], "permissions": item["permissions"], "terms": item["program"]["terms"],
    });
    let path = "admin/marketplace/wordperch-claude/get";
    let (status, answer) = send(&server, "POST", path, &home.owner, asked).await;
    assert_eq!((status, &answer["code"]), (409, &json!("sandbox_unavailable")));
    let (_, plugins) = send(&server, "GET", "admin/plugins", &home.owner, Value::Null).await;
    assert!(
        !plugins.to_string().contains(CLAUDE),
        "nothing was installed: {plugins}"
    );
}

#[tokio::test]
async fn only_an_admin_of_this_server_may_use_the_marketplace() {
    let world = World::new(passing()).await;
    let reader = world.reader("ada").await;
    for (verb, path) in [
        ("GET", "admin/marketplace"),
        ("POST", "admin/marketplace/wordperch-claude/get"),
        ("POST", "admin/marketplace/wordperch-claude/cancel"),
        ("DELETE", "admin/marketplace/wordperch-claude?signIns=delete"),
        ("GET", "admin/plugin-updates"),
        ("PUT", "admin/plugin-updates"),
        ("POST", "admin/plugin-updates"),
        ("POST", "admin/plugin-updates/program/claude/back"),
    ] {
        let (status, _) = send(&world.server, verb, path, &reader, json!({})).await;
        assert_eq!(status, 403, "{verb} {path}");
    }
    let elsewhere = Request::builder()
        .method("POST")
        .uri("/api/v2/admin/marketplace/wordperch-claude/cancel")
        .header(header::ORIGIN, "https://elsewhere.example.test")
        .header(header::COOKIE, &world.home.owner)
        .body(Body::empty())
        .unwrap();
    let refused = Box::pin(world.server.serve(elsewhere)).await.unwrap();
    assert_eq!(refused.status(), 403);
    let (status, _) = world
        .send(
            "POST",
            "admin/marketplace/no-such-plugin/get",
            json!({"version": "1.0.0", "permissions": []}),
        )
        .await;
    assert_eq!(status, 404);
}

#[tokio::test]
async fn chatgpt_belongs_to_the_admin_who_reads_with_it() {
    let world = World::new(passing()).await;
    world
        .home
        .db
        .execute(
            "INSERT INTO plugin_setup(plugin_id,program,asked_by,state,problem,updated_at)
             VALUES('wordperch-codex','codex',NULL,'ready',NULL,1)",
            [],
        )
        .unwrap();
    let operator = || -> Option<String> {
        let query = "SELECT value FROM server_setting WHERE name='ai.codex_operator'";
        world.home.db.query_row(query, [], |row| row.get(0)).ok()
    };
    let reader = world.reader("ada").await;
    send(&world.server, "GET", "me/ai", &reader, Value::Null).await;
    assert_eq!(operator(), None, "a reader who isn't an admin never becomes its user");
    let both = format!("{reader}; {}", world.home.owner);
    send(&world.server, "GET", "me/ai", &both, Value::Null).await;
    assert!(operator().is_some());
}

#[tokio::test]
async fn a_download_allowed_on_todays_admin_page_connects_the_ai_too() {
    let world = World::new(passing()).await;
    let terms = world.item(CLAUDE).await["program"]["terms"].clone();
    let path = "admin/agent-runtime/claude/downloads";
    let refused = json!({"approved": true, "terms": "https://example.test/other"});
    assert_eq!(world.send("PUT", path, refused).await.0, 422);
    assert_eq!(state(&world.item(CLAUDE).await), "GET");
    world.ok("PUT", path, json!({"approved": true, "terms": terms})).await;
    world.until(CLAUDE, |item| state(item) == "INSTALLED").await;
    let reader = world.reader("ada").await;
    assert_eq!(world.offered(&reader).await, ["claude"]);
}
