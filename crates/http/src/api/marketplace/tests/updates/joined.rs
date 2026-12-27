use std::sync::atomic::{AtomicBool, Ordering};

use super::*;

const PLUGIN_PATH: &str = "admin/plugin-updates/plugin/wordperch-claude";
const OLDER: &str = "1.0.0";

fn newest() -> Value {
    let manifest = include_str!("../../../../../../../plugins/contract-fixtures/wordperch-claude.json");
    serde_json::from_str::<Value>(manifest).unwrap()["version"].clone()
}

fn older_plugin(home: &Home) {
    let bytes = std::fs::read(shelf().join("wordperch-claude.wasm")).unwrap();
    let manifest = include_str!("../../../../../../../plugins/contract-fixtures/wordperch-claude.json");
    let mut manifest: Value = serde_json::from_str(manifest).unwrap();
    manifest["version"] = json!(OLDER);
    manifest["name"] = json!("Claude from long ago");
    let older = wordperch_plugins::package::with_manifest(&bytes, &manifest.to_string());
    let file = home.state.path().join("plugins/wordperch-claude.wasm");
    std::fs::write(&file, &older).unwrap();
    let placed = std::fs::File::options().write(true).open(&file).unwrap();
    placed.set_modified(std::time::UNIX_EPOCH).unwrap();
    let digest = sha256(&older);
    let settings = json!({"providerDigest": digest}).to_string();
    let query = "UPDATE plugin_installation SET settings_json=?, reviewed_sha256=? WHERE id='wordperch-claude'";
    let changed = home.db.execute(query, [settings, digest]).unwrap();
    assert_eq!(changed, 1);
}

impl World {
    async fn aged(mut self) -> Self {
        older_plugin(&self.home);
        let host = Arc::clone(&self.host);
        self.server = self.home.server(Some(shelf()), Some(host));
        assert_eq!(self.running().await, (json!(OLDER), json!("9.0.0")));
        self
    }

    async fn running(&self) -> (Value, Value) {
        let item = self.item(CLAUDE).await;
        (item["installed"].clone(), item["program"]["installed"].clone())
    }

    async fn only_row(&self) -> Value {
        let updates = self.updates().await;
        let rows = updates["available"].as_array().unwrap();
        assert_eq!(rows.len(), 1, "{updates}");
        rows[0].clone()
    }

    async fn press(&self, row: &Value) -> (u16, Value) {
        let kind = row["kind"].as_str().unwrap().to_lowercase();
        let path = format!("admin/plugin-updates/{kind}/{}/update", row["id"].as_str().unwrap());
        let asks = row["asks"].as_array().unwrap();
        let body = json!({
            "version": row["to"],
            "permissions": row["permissions"],
            "terms": row["terms"],
            "allow": !asks.is_empty(),
        });
        self.send("POST", &path, body).await
    }

    async fn settled(&self) -> Value {
        self.once_updated(|updates| {
            let rows = updates["available"].as_array().unwrap();
            let running = |row: &Value| row["progress"].is_object() && row["progress"]["problem"].is_null();
            !rows.iter().any(running)
        })
        .await
    }
}

fn broken_while(broken: &Arc<AtomicBool>) -> SmokeFn {
    let broken = Arc::clone(broken);
    Arc::new(move |_| {
        let fails = broken.load(Ordering::Relaxed);
        Box::pin(async move {
            if fails {
                vec!["It did not start".to_owned()]
            } else {
                Vec::new()
            }
        })
    })
}

async fn both_waiting(smoke: SmokeFn) -> World {
    let world = World::new(smoke).await;
    world.get(CLAUDE).await;
    world.until(CLAUDE, |item| state(item) == "INSTALLED").await;
    let world = world.aged().await;
    world.publish("9.1.0", &sha256(NEXT)).await;
    world
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_ai_whose_plugin_and_program_both_changed_is_one_row_and_one_update() {
    let gate = Arc::new(Semaphore::new(1));
    let world = both_waiting(waiting_for(&gate)).await;
    let row = world.only_row().await;
    assert_eq!(
        (&row["kind"], &row["id"], &row["name"], &row["from"], &row["to"]),
        (
            &json!("PLUGIN"),
            &json!(CLAUDE),
            &json!("Claude"),
            &json!(OLDER),
            &newest()
        ),
        "{row}"
    );

    let (status, answer) = world.press(&row).await;
    assert_eq!(status, 202, "{answer}");
    let running = &answer["available"];
    assert_eq!(running.as_array().unwrap().len(), 1, "one progress bar: {answer}");
    assert_eq!(running[0]["to"], newest());
    assert!(running[0]["progress"].is_object(), "{answer}");
    let page = world.item(CLAUDE).await;
    assert_eq!(state(&page), "INSTALLING", "ChatGPT's own page says so too: {page}");
    assert_eq!(world.press(&row).await.0, 202, "a second press starts nothing more");
    assert_eq!(world.running().await, (json!(OLDER), json!("9.0.0")));

    gate.add_permits(1);
    let done = world.once_updated(none_available).await;
    assert_eq!(world.running().await, (newest(), json!("9.1.0")));
    let recent = done["recent"].as_array().unwrap();
    assert_eq!(recent.len(), 1, "{done}");
    assert_eq!(
        (
            &recent[0]["name"],
            &recent[0]["from"],
            &recent[0]["to"],
            &recent[0]["canGoBack"]
        ),
        (&json!("Claude"), &json!(OLDER), &newest(), &json!(true))
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_update_stays_on_the_page_while_its_plugin_is_being_swapped() {
    let gate = Arc::new(Semaphore::new(1));
    let world = both_waiting(waiting_for(&gate)).await;
    let row = world.only_row().await;
    assert_eq!(world.press(&row).await.0, 202);

    let connected = |on: &str| format!("admin/plugins/{CLAUDE}/{on}");
    world.ok("POST", &connected("disable"), Value::Null).await;
    let during = world.only_row().await;
    assert_eq!(
        (&during["id"], &during["from"], &during["to"]),
        (&row["id"], &row["from"], &row["to"]),
        "{during}"
    );
    assert!(during["progress"].is_object(), "{during}");

    world.ok("POST", &connected("enable"), Value::Null).await;
    gate.add_permits(1);
    let done = world.once_updated(none_available).await;
    assert_eq!(done["recent"].as_array().unwrap().len(), 1, "{done}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn going_back_returns_the_plugin_and_the_program_together() {
    let world = both_waiting(passing()).await;
    let all = world.ok("POST", "admin/plugin-updates", Value::Null).await;
    assert_eq!(all["started"], json!([CLAUDE]));
    world.once_updated(none_available).await;

    let back = world.ok("POST", &format!("{PLUGIN_PATH}/back"), Value::Null).await;
    assert_eq!(world.running().await, (json!(OLDER), json!("9.0.0")));
    let recent = back["recent"].as_array().unwrap();
    let hows: Vec<&Value> = recent.iter().map(|change| &change["how"]).collect();
    assert_eq!(hows, ["WENT_BACK", "OWNER"], "{back}");
    assert_eq!(recent[0]["to"], OLDER);
    assert!(recent.iter().all(|change| change["canGoBack"] == false), "{back}");
    let row = world.only_row().await;
    assert_eq!(
        (&row["rejected"], &row["automatic"]),
        (&json!(true), &json!(false)),
        "{row}"
    );
    let all = world.ok("POST", "admin/plugin-updates", Value::Null).await;
    assert_eq!(all["started"], json!([]), "the pair left behind stays behind");
    let again = world.send("POST", &format!("{PLUGIN_PATH}/back"), Value::Null).await;
    assert_eq!((again.0, &again.1["code"]), (409, &json!("no_earlier_version")));

    assert_eq!(world.press(&row).await.0, 202, "the owner may still choose it");
    world.once_updated(none_available).await;
    assert_eq!(world.running().await, (newest(), json!("9.1.0")));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn going_back_undoes_only_what_the_last_update_changed() {
    let world = both_waiting(passing()).await;
    world.ok("POST", "admin/plugin-updates", Value::Null).await;
    world.once_updated(none_available).await;
    let newest_program = b"a program with no plugin change beside it";
    world.vendor.registry.set_file(DOWNLOAD, newest_program);
    world.vendor.publish("9.2.0", &sha256(newest_program));
    world.vendor.follow("claude", &world.host.recipes).await;
    let row = world.only_row().await;
    assert_eq!(
        (&row["kind"], &row["name"], &row["from"], &row["to"]),
        (&json!("PROGRAM"), &json!("Claude"), &json!("9.1.0"), &json!("9.2.0"))
    );
    assert_eq!(world.press(&row).await.0, 202);
    let updates = world.once_updated(none_available).await;
    let offered: Vec<&Value> = updates["recent"]
        .as_array()
        .unwrap()
        .iter()
        .map(|change| &change["canGoBack"])
        .collect();
    assert_eq!(offered, [true, false], "only the last pair is known to work: {updates}");
    let older = world.send("POST", &format!("{PLUGIN_PATH}/back"), Value::Null).await;
    assert_eq!((older.0, &older.1["code"]), (409, &json!("no_earlier_version")));
    assert_eq!(world.running().await, (newest(), json!("9.2.0")));
    world.ok("POST", &format!("{PROGRAM_PATH}/back"), Value::Null).await;
    assert_eq!(world.running().await, (newest(), json!("9.1.0")));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_plugin_that_changed_alone_goes_back_alone() {
    let world = World::new(passing()).await;
    world.get(CLAUDE).await;
    world.until(CLAUDE, |item| state(item) == "INSTALLED").await;
    let world = world.aged().await;
    let row = world.only_row().await;
    assert_eq!((&row["kind"], &row["from"]), (&json!("PLUGIN"), &json!(OLDER)));
    assert_eq!(world.press(&row).await.0, 202);
    assert_eq!(world.running().await, (newest(), json!("9.0.0")));
    let back = world.ok("POST", &format!("{PLUGIN_PATH}/back"), Value::Null).await;
    assert_eq!(world.running().await, (json!(OLDER), json!("9.0.0")));
    assert_eq!(back["recent"][0]["how"], "WENT_BACK");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_program_that_fails_leaves_its_plugin_as_it_was_and_can_be_tried_again() {
    let broken = Arc::new(AtomicBool::new(false));
    let world = both_waiting(broken_while(&broken)).await;
    broken.store(true, Ordering::Relaxed);
    assert_eq!(world.press(&world.only_row().await).await.0, 202);
    let failed = world.settled().await;
    let row = &failed["available"][0];
    let problem = row["progress"]["problem"].as_str().unwrap();
    assert!(problem.ends_with("The version you have still works."), "{problem}");
    assert_eq!(failed["available"].as_array().unwrap().len(), 1, "{failed}");
    assert_eq!(failed["recent"], json!([]));
    assert_eq!(world.running().await, (json!(OLDER), json!("9.0.0")));
    let page = world.item(CLAUDE).await;
    assert_eq!(
        (state(&page), page["problem"].as_str()),
        ("UPDATE", Some(problem)),
        "{page}"
    );

    broken.store(false, Ordering::Relaxed);
    let fresh = world.only_row().await;
    assert_eq!(world.press(&fresh).await.0, 202);
    world.once_updated(none_available).await;
    assert_eq!(world.running().await, (newest(), json!("9.1.0")));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_plugin_that_fails_returns_its_program_to_the_version_it_runs() {
    let gate = Arc::new(Semaphore::new(1));
    let mut world = both_waiting(waiting_for(&gate)).await;
    let stock = world.home.state.path().join("shelf");
    std::fs::create_dir(&stock).unwrap();
    for file in std::fs::read_dir(shelf()).unwrap() {
        let file = file.unwrap();
        std::fs::copy(file.path(), stock.join(file.file_name())).unwrap();
    }
    let host = Arc::clone(&world.host);
    world.server = world.home.server(Some(stock.clone()), Some(host));
    let row = world.only_row().await;
    assert_eq!(world.press(&row).await.0, 202);
    let package = stock.join("wordperch-claude.wasm");
    let bytes = std::fs::read(&package).unwrap();
    std::fs::remove_file(&package).unwrap();
    gate.add_permits(1);
    world.until(CLAUDE, |item| state(item) == "INSTALLED").await;
    std::fs::write(&package, bytes).unwrap();

    let failed = world.settled().await;
    let row = &failed["available"][0];
    assert!(row["progress"]["problem"].is_string(), "{failed}");
    assert_eq!((&row["from"], &row["to"]), (&json!(OLDER), &newest()));
    assert_eq!(failed["recent"], json!([]), "nothing changed in the end");
    assert_eq!(world.running().await, (json!(OLDER), json!("9.0.0")));

    gate.add_permits(1);
    assert_eq!(world.press(row).await.0, 202);
    world.once_updated(none_available).await;
    assert_eq!(world.running().await, (newest(), json!("9.1.0")));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_update_started_on_its_own_page_updates_both_and_can_be_cancelled() {
    let gate = Arc::new(Semaphore::new(1));
    let world = both_waiting(waiting_for(&gate)).await;
    let started = world.get(CLAUDE).await;
    assert_eq!(state(&started), "INSTALLING", "{started}");
    let cancel = format!("admin/marketplace/{CLAUDE}/cancel");
    let left = world.ok("POST", &cancel, Value::Null).await;
    assert_eq!(state(&left), "UPDATE", "{left}");
    gate.add_permits(1);
    let settled = world.settled().await;
    assert_eq!(settled["recent"], json!([]));
    assert_eq!(world.running().await, (json!(OLDER), json!("9.0.0")));

    world.get(CLAUDE).await;
    gate.add_permits(1);
    world.once_updated(none_available).await;
    assert_eq!(world.running().await, (newest(), json!("9.1.0")));
    assert_eq!(state(&world.item(CLAUDE).await), "INSTALLED");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_one_row_asks_for_the_programs_new_terms_and_not_now_covers_both() {
    let world = both_waiting(passing()).await;
    world.host.recipes.withdraw("claude").unwrap();
    let row = world.only_row().await;
    assert_eq!(row["asks"].as_array().unwrap().len(), 1, "{row}");
    assert!(row["terms"].is_string());
    let plain = json!({"version": row["to"], "permissions": row["permissions"]});
    let (status, answer) = world.send("POST", &format!("{PLUGIN_PATH}/update"), plain).await;
    assert_eq!((status, &answer["code"]), (409, &json!("update_needs_approval")));
    let all = world.ok("POST", "admin/plugin-updates", Value::Null).await;
    assert_eq!(all["started"], json!([]));

    let version = json!({"version": row["to"]});
    world.ok("POST", &format!("{PLUGIN_PATH}/later"), version).await;
    let put_off = world.only_row().await;
    assert_eq!(put_off["later"], true);
    assert_eq!(world.running().await, (json!(OLDER), json!("9.0.0")));

    assert_eq!(world.press(&put_off).await.0, 202);
    world.once_updated(none_available).await;
    assert_eq!(world.running().await, (newest(), json!("9.1.0")));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_app_that_still_shows_two_rows_updates_and_goes_back_with_either() {
    let world = both_waiting(passing()).await;
    world
        .ok("POST", &format!("{PROGRAM_PATH}/update"), update("9.1.0"))
        .await;
    world.once_updated(none_available).await;
    assert_eq!(world.running().await, (newest(), json!("9.1.0")));
    world.ok("POST", &format!("{PROGRAM_PATH}/back"), Value::Null).await;
    assert_eq!(world.running().await, (json!(OLDER), json!("9.0.0")));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_quiet_night_updates_the_plugin_and_the_program_together() {
    let world = World::reviewed().await;
    world.get(CLAUDE).await;
    world.until(CLAUDE, |item| state(item) == "INSTALLED").await;
    let world = world.aged().await;
    world.turn_on().await;
    world.publish("9.1.0", &sha256(b"another file")).await;
    let mut failed = BTreeSet::new();
    assert!(idle::look(&world.server, night(1), &mut failed).await);
    assert_eq!(world.running().await, (json!(OLDER), json!("9.0.0")));
    assert_eq!(failed.len(), 1, "it isn't tried all night: {failed:?}");
    let row = world.only_row().await;
    assert!(row["progress"]["problem"].is_string(), "the morning says why: {row}");

    world.publish("9.1.1", &sha256(NEXT)).await;
    assert!(
        world.only_row().await["progress"].is_null(),
        "a newer version starts clean"
    );
    assert!(world.sleep_through(night(2)).await);
    assert_eq!(world.running().await, (newest(), json!("9.1.1")));
    let updates = world.updates().await;
    let recent = updates["recent"].as_array().unwrap();
    assert_eq!(recent.len(), 1, "{updates}");
    assert_eq!(recent[0]["how"], "AUTOMATIC");
}

#[tokio::test]
async fn changes_recorded_under_a_programs_own_name_are_read_as_the_plugin_people_know() {
    let world = World::new(passing()).await;
    for (kind, id, name, at) in [
        ("program", "codex", "Codex", 1_798_000_010),
        ("plugin", "wordperch-codex", "Codex", 1_798_000_000),
        ("plugin", "wordperch-opencode", "OpenCode", 1_797_000_000),
        ("plugin", "example.own", "Mine", 1_796_000_000),
    ]
    .into_iter()
    .rev()
    {
        let query = "INSERT INTO plugin_change(kind,subject_id,name,from_version,to_version,how,changed_at)
                     VALUES(?,?,?,'1.0.0','1.1.0','owner',?)";
        world
            .home
            .db
            .execute(query, rusqlite::params![kind, id, name, at])
            .unwrap();
    }
    let updates = world.updates().await;
    let names: Vec<&str> = updates["recent"]
        .as_array()
        .unwrap()
        .iter()
        .map(|change| change["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["ChatGPT", "OpenRouter / API keys", "Mine"], "{updates}");
}
