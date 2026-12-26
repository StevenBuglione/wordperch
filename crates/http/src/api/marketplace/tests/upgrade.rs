use std::collections::BTreeMap;

use wordperch_agents::images::ImageFacts;

use super::*;

const PREFERRED: [&str; 2] = [
    r#"{"defaultModel":"account:claude","openRouterFreeOnly":false,"chatFavorites":[{"account":"account:claude","model":"opus"},{"account":"account:codex"}],"keepNotes":false}"#,
    r#"{"openRouterFreeModel":"simulated/one:free","openRouterFreeAcceptedAt":1797268100,"askAboutChapters":false}"#,
];
const AI: [&str; 3] = [CLAUDE, "wordperch-codex", "wordperch-opencode"];

struct Before {
    world: World,
    cookie: String,
    image: ImageFacts,
}

async fn before_the_upgrade() -> Before {
    let home = Home::new();
    let vendor = Vendor::start();
    vendor.publish("9.0.0", &sha256(PROGRAM));
    let (engine, host) = vendor::hosted(home.state.path(), &vendor, passing()).await;
    let terms = host.recipes.program("claude").unwrap().terms.to_string();
    let approval = wordperch_contract::types::AgentDownloadApproval { approved: true, terms };
    host.approve_download("claude", &approval).await.unwrap();
    let mut image = None;
    for _ in 0..500 {
        image = host.images.verified("claude").await.ok();
        if image.is_some() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let host = Arc::new(host);
    let plain = home.server(None, Some(Arc::clone(&host)));
    let world = World {
        home,
        server: plain,
        vendor,
        engine,
        host,
    };
    let cookie = world.reader("ada").await;
    let (_, me) = send(&world.server, "GET", "me", &cookie, Value::Null).await;
    let reader = me["id"].as_str().unwrap();
    let guest = world.reader("ben").await;
    let (_, guest) = send(&world.server, "GET", "me", &guest, Value::Null).await;
    let runtime = world.host.runtime.as_ref().unwrap();
    world
        .engine
        .keep_volume(&runtime.volume_name("claude", reader).unwrap());
    let db = &world.home.db;
    db.execute(
        "INSERT INTO server_setting(name,value) VALUES('ai.codex_operator',?)",
        [reader],
    )
    .unwrap();
    db.execute(
        "INSERT INTO reader_credential(handle,principal_id,kind,provider,method,ciphertext,created_at,updated_at)
         VALUES('h1',?,'intelligence','openrouter','api_key',x'00',1,1)",
        [reader],
    )
    .unwrap();
    for ((one, revision), settings) in [(reader, 3), (guest["id"].as_str().unwrap(), 1)]
        .into_iter()
        .zip(PREFERRED)
    {
        db.execute("INSERT INTO ai_preference VALUES(?,?,?)", (one, revision, settings))
            .unwrap();
    }
    Before {
        world,
        cookie,
        image: image.unwrap(),
    }
}

impl Before {
    fn kept(&self) -> BTreeMap<String, String> {
        let mut kept = BTreeMap::new();
        for (table, columns) in [
            ("server_setting WHERE name NOT LIKE 'plugins.%'", "name || value"),
            ("reader_credential", "handle || provider || state"),
            ("plugin_change", "plugin_id || how"),
            ("ai_preference", "principal_id || revision || settings"),
        ] {
            let query = format!("SELECT coalesce(group_concat({columns}, ' '), '') FROM {table}");
            let row = self.world.home.db.query_row(&query, [], |row| row.get(0));
            kept.insert(table.to_owned(), row.unwrap_or_default());
        }
        kept.insert("volumes".to_owned(), self.world.engine.volumes().join(" "));
        kept
    }

    async fn restart(&mut self, folder: Option<PathBuf>) {
        let host = Some(Arc::clone(&self.world.host));
        self.world.server = self.world.home.server(folder, host);
        crate::api::marketplace::adopt_signed_in(&self.world.server, &self.world.host).await;
    }

    async fn favorites(&self) -> Value {
        let (status, models) = send(&self.world.server, "GET", "me/ai/models", &self.cookie, Value::Null).await;
        assert_eq!(status, 200, "{models}");
        models["favorites"].clone()
    }

    async fn installed(&self) -> Vec<Value> {
        let list = self.world.ok("GET", "admin/plugins", Value::Null).await;
        let plugins = list["plugins"].as_array().unwrap().iter();
        plugins
            .filter(|plugin| AI.contains(&plugin["id"].as_str().unwrap()))
            .cloned()
            .collect()
    }
}

#[tokio::test]
async fn every_ai_in_use_becomes_an_installed_plugin_and_nothing_is_lost() {
    let mut before = before_the_upgrade().await;
    let kept = before.kept();
    before.restart(None).await;
    assert_eq!(before.installed().await, Vec::<Value>::new());
    assert_eq!(before.kept(), kept, "a missing shelf loses nothing");

    before.restart(Some(shelf())).await;
    let installed = before.installed().await;
    assert_eq!(installed.len(), 3, "{installed:?}");
    for plugin in &installed {
        assert_eq!(plugin["status"], "ACTIVE", "{plugin}");
        assert_eq!(plugin["reviewed"], true);
    }
    assert_eq!(before.kept(), kept, "sign-ins, choices and accounts are as they were");
    let world = &before.world;
    assert_eq!(world.host.images.verified("claude").await.unwrap(), before.image);
    assert!(world.host.images.installing().is_empty(), "nothing is downloaded again");
    assert_eq!(state(&world.item(CLAUDE).await), "INSTALLED");
    assert!(world.offered(&before.cookie).await.contains(&"codex".to_owned()));
    let favorites = before.favorites().await;
    let served = favorites.as_array().unwrap();
    assert!(
        served.contains(&json!({"account": "account:codex", "model": null})),
        "{favorites}"
    );

    before.restart(Some(shelf())).await;
    assert_eq!(before.installed().await, installed, "a second start changes nothing");
    assert_eq!(before.kept(), kept);
}

#[tokio::test]
async fn an_ai_removed_after_the_upgrade_stays_removed() {
    let mut before = before_the_upgrade().await;
    before.restart(Some(shelf())).await;
    let path = "admin/marketplace/wordperch-claude?signIns=keep";
    before.world.ok("DELETE", path, Value::Null).await;
    before.restart(Some(shelf())).await;
    let left: Vec<String> = before
        .installed()
        .await
        .iter()
        .map(|plugin| plugin["id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(left, ["wordperch-codex", "wordperch-opencode"]);
}

#[tokio::test]
async fn a_part_moved_out_of_the_server_is_on_the_plugins_page_like_any_other() {
    const FILES: &str = "wordperch-music-files";
    let mut before = before_the_upgrade().await;
    let moves = "INSERT INTO server_setting(name, value) VALUES('plugins.adopt.wordperch-music-files', 'waiting');
         INSERT INTO plugin_folder(id, plugin_id, directory, added_at, asked_at)
             VALUES('f1', 'wordperch-music-files', 'Sample', 1, 1);";
    before.world.home.db.execute_batch(moves).unwrap();
    before.restart(Some(shelf())).await;
    let world = &before.world;
    let listed = world.item(FILES).await;
    assert_eq!(state(&listed), "INSTALLED");
    assert_eq!(listed["name"], "Music files");
    assert_eq!(listed["installed"], listed["version"]);
    let updates = world.ok("GET", "admin/plugin-updates", Value::Null).await;
    let recent = &updates["recent"][0];
    assert_eq!((&recent["id"], &recent["how"]), (&json!(FILES), &json!("AUTOMATIC")));
    let sources = async || {
        let music = world.ok("GET", "admin/music", Value::Null).await;
        music["sources"].as_array().unwrap().len()
    };
    assert_eq!(sources().await, 1);

    world
        .ok("POST", &format!("admin/plugins/{FILES}/disable"), Value::Null)
        .await;
    assert_eq!((state(&world.item(FILES).await), sources().await), ("OFF", 0));
    world
        .ok("POST", &format!("admin/plugins/{FILES}/enable"), Value::Null)
        .await;
    assert_eq!((state(&world.item(FILES).await), sources().await), ("INSTALLED", 1));
    let path = format!("admin/marketplace/{FILES}?signIns=delete");
    world.ok("DELETE", &path, Value::Null).await;
    assert_eq!((state(&world.item(FILES).await), sources().await), ("GET", 0));

    before.restart(Some(shelf())).await;
    assert_eq!(
        state(&before.world.item(FILES).await),
        "GET",
        "a removed one stays removed"
    );
}
