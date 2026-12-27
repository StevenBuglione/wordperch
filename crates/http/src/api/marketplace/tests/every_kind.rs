use std::collections::BTreeSet;

use wordperch_backup_storage_api::Place;
use wordperch_plugins::Kind;
use wordperch_plugins_api::host::{Host as _, KAVITA, S3_STORAGE};
use wordperch_testkit::library::data::{OWNER, READER};
use wordperch_testkit::library::{ContractIds, ProtocolServer};

use super::*;

type Host = <crate::Tested as crate::Services>::PluginHost;

const SAMPLES: [&str; 5] = [
    "hello-library",
    "hello-talk",
    "hello-music",
    "hello-video",
    "hello-voice",
];

const fn example(kind: Kind) -> &'static str {
    match kind {
        Kind::Library => KAVITA,
        Kind::Assistant => CLAUDE,
        Kind::ReadingAloud => "hello-voice",
        Kind::Voice => "hello-talk",
        Kind::Music => "hello-music",
        Kind::BackupStorage => S3_STORAGE,
        Kind::Facts => "wikipedia",
        Kind::Video => "hello-video",
    }
}

async fn works(world: &World, host: &Host, kind: Kind, id: &str) -> bool {
    match kind {
        Kind::Library => host.library_provider(id, "http://127.0.0.1:9", None).await.is_some(),
        Kind::Assistant => {
            let market = world.server.plugin_market().await.unwrap();
            market.connectors().iter().any(|one| one.plugin == id)
        }
        Kind::ReadingAloud => host.speakers().iter().any(|one| one.id == id),
        Kind::Voice => host.voice_format(id).is_some() || host.voices().iter().any(|one| one.plugin == id),
        Kind::Music => host.music("").iter().any(|one| one.id == id),
        Kind::BackupStorage => {
            let place = Place {
                address: "http://127.0.0.1:9".to_owned(),
                bucket: "bucket".to_owned(),
                region: "synthetic-1".to_owned(),
                key_id: "SYNTHETIC".to_owned(),
                secret: "synthetic".to_owned(),
            };
            host.backup_storage(id, &place).is_ok()
        }
        Kind::Video => host.video().iter().any(|one| one.id == id),
        Kind::Facts => host.sources().iter().any(|one| one.introduction().id == id),
    }
}

fn package_ids() -> BTreeSet<String> {
    let catalog: Value = serde_json::from_slice(&std::fs::read(shelf().join("shelf.json")).unwrap()).unwrap();
    let shelved = catalog["items"].as_array().unwrap();
    let shelved = shelved.iter().map(|item| item["id"].as_str().unwrap().to_owned());
    shelved.chain(SAMPLES.map(str::to_owned)).collect()
}

async fn running(world: &World, host: &Host) -> BTreeSet<String> {
    let loaded = host.list().unwrap().into_iter().map(|info| info.id);
    let known: BTreeSet<String> = package_ids().into_iter().chain(loaded).collect();
    let mut running = BTreeSet::new();
    for id in known {
        let mut works_as_any = host.plugin(&id).is_some();
        for kind in Kind::ALL {
            works_as_any = works_as_any || works(world, host, kind, &id).await;
        }
        if works_as_any {
            running.insert(id);
        }
    }
    running
}

async fn listed(world: &World, path: &str, key: &str) -> BTreeSet<String> {
    let list = world.ok("GET", path, Value::Null).await;
    let items = list[key].as_array().unwrap().clone();
    let on = |item: &&Value| {
        ["INSTALLED", "UPDATE", "ACTIVE", "INSTALLING"]
            .contains(&item["state"].as_str().or(item["status"].as_str()).unwrap())
    };
    items
        .iter()
        .filter(on)
        .map(|item| item["id"].as_str().unwrap().to_owned())
        .collect()
}

fn hidden(running: &BTreeSet<String>, listed: &BTreeSet<String>) -> Vec<String> {
    running.difference(listed).cloned().collect()
}

async fn nothing_is_hidden(world: &World, host: &Host) -> BTreeSet<String> {
    let running = running(world, host).await;
    for (path, key) in [("admin/marketplace", "items"), ("admin/plugins", "plugins")] {
        let missing = hidden(&running, &listed(world, path, key).await);
        assert!(missing.is_empty(), "{missing:?} runs and isn't on in {path}");
    }
    running
}

async fn installed(world: &World, id: &str) {
    if SAMPLES.contains(&id) {
        let host = world.server.plugin_host().await.unwrap();
        let bytes = std::fs::read(shelf().join(format!("../samples/{id}/{id}.wasm"))).unwrap();
        let info = host.install(bytes.into()).await.unwrap();
        let asked = info.permissions.unwrap();
        host.approve(id, &asked).await.unwrap();
        let address = [("service.address".to_owned(), "http://127.0.0.1:9".to_owned())];
        if info.settings.is_some_and(|settings| !settings.is_empty()) {
            host.configure(id, &address).await.unwrap();
        }
    } else {
        world.get(id).await;
    }
}

#[tokio::test]
async fn a_plugin_of_every_kind_is_listed_and_can_be_turned_off_and_removed() {
    let world = World::new(passing()).await;
    crate::api::plugins::with_drafts(&world.server).await;
    let host = world.server.plugin_host().await.unwrap();
    host.set_developer(true).await.unwrap();
    assert_eq!(
        nothing_is_hidden(&world, &host).await,
        BTreeSet::new(),
        "a new server runs no plugin"
    );
    for kind in Kind::ALL {
        let id = example(kind);
        assert!(
            !works(&world, &host, kind, id).await,
            "{id} runs before it is installed"
        );
        installed(&world, id).await;
        assert!(works(&world, &host, kind, id).await, "{id} doesn't run as {kind:?}");
        assert!(nothing_is_hidden(&world, &host).await.contains(id));
        let stops = world.item(id).await["stops"].clone();
        assert!(stops.as_str().is_some_and(|text| text.ends_with('.')), "{id}: {stops}");

        world
            .ok("POST", &format!("admin/plugins/{id}/disable"), Value::Null)
            .await;
        assert!(
            !works(&world, &host, kind, id).await,
            "{id} runs after it is turned off"
        );
        assert_eq!(state(&world.item(id).await), "OFF");
        assert_eq!(nothing_is_hidden(&world, &host).await, BTreeSet::new());
        world
            .ok("POST", &format!("admin/plugins/{id}/enable"), Value::Null)
            .await;
        assert!(works(&world, &host, kind, id).await, "{id} doesn't start again");

        world
            .ok("DELETE", &format!("admin/marketplace/{id}?signIns=keep"), Value::Null)
            .await;
        assert!(!works(&world, &host, kind, id).await, "{id} runs after it is removed");
        assert_eq!(nothing_is_hidden(&world, &host).await, BTreeSet::new());
        assert_eq!(host.info(id).unwrap(), None);
    }
}

#[tokio::test]
async fn a_library_nobody_knows_is_added_and_linked_under_its_own_name() {
    let mut world = World::new(passing()).await;
    Arc::get_mut(&mut world.server).unwrap().config.identity.allow_http = true;
    let host = world.server.plugin_host().await.unwrap();
    host.set_developer(true).await.unwrap();
    installed(&world, "hello-library").await;
    let library = ProtocolServer::start(ContractIds::Text).await.unwrap();

    let offered = world.ok("GET", "admin/libraries", Value::Null).await;
    let kinds = offered["kinds"].as_array().unwrap();
    let kind = kinds.iter().find(|kind| kind["id"] == "wasm:hello-library").unwrap();
    assert_eq!(kind["name"], "Hello Library");
    let added = json!({
        "provider": kind["id"], "name": "The Quay", "location": library.base(), "credential": OWNER.secret,
        "readerAccounts": true,
    });
    world.ok("POST", "admin/libraries", added).await;

    let ann = world.reader("ann").await;
    let (_, mine) = send(&world.server, "GET", "me/libraries", &ann, Value::Null).await;
    let quay = mine["libraries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|one| one["name"] == "The Quay");
    let quay = quay.unwrap_or_else(|| panic!("{mine}"));
    assert_eq!(quay["state"], "not_linked");
    let link = format!("me/libraries/{}", quay["id"].as_str().unwrap());
    let (status, linked) = send(&world.server, "PUT", &link, &ann, json!({"secret": READER.secret})).await;
    assert_eq!(status, 200, "{linked}");
    let quay = linked["libraries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|one| one["name"] == "The Quay");
    assert_eq!(quay.unwrap()["state"], "linked");
}

#[test]
fn a_running_plugin_that_is_not_listed_is_found() {
    let ids = |ids: &[&str]| ids.iter().map(|id| (*id).to_owned()).collect::<BTreeSet<_>>();
    assert_eq!(hidden(&ids(&[KAVITA, S3_STORAGE]), &ids(&[KAVITA])), [S3_STORAGE]);
    assert_eq!(
        hidden(&ids(&[KAVITA]), &ids(&[KAVITA, S3_STORAGE])),
        Vec::<String>::new()
    );
}
