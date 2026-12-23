use std::collections::BTreeMap;

use wordperch_agents::images::ImageFacts;

use super::*;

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
            (
                "server_setting WHERE name NOT LIKE 'plugins.connector.%'",
                "name || value",
            ),
            ("reader_credential", "handle || provider || state"),
            ("plugin_change", "plugin_id || how"),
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
