use std::path::Path;

use wordperch_plugins_api::host::Host as _;

use super::*;
use crate::api::people::agreeing::arrange_now;
use crate::api::people::looking::{Queue, step};
use crate::api::plugins::install_stopped;

const LAB: &str = "fixture.facts-lab";
const MANIFEST: &str = include_str!("../../../../../../plugins/fixtures/facts-lab/plugin.json");
const HOST: &str = "network:127.0.0.1";

fn package() -> Vec<u8> {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins/fixtures/facts-lab/facts-lab.wasm");
    std::fs::read(file).unwrap()
}

fn supplying(version: &str, fields: &[&str]) -> Vec<u8> {
    let mut manifest: Value = serde_json::from_str(MANIFEST).unwrap();
    manifest["version"] = json!(version);
    manifest["facts"]["people"]["supplies"] = json!(fields);
    if !fields.contains(&"biography") {
        manifest["facts"]["people"]["languages"] = json!([]);
    }
    wordperch_plugins::package::with_manifest(&package(), &manifest.to_string())
}

async fn installed_by_command(shelf: &Shelf, package: Vec<u8>) {
    let server = &shelf.ada.house.server;
    let host = server.plugin_host().await.unwrap();
    host.set_developer(true).await.unwrap();
    let said = install_stopped::<crate::Tested>(&server.config, package, &[HOST.to_owned()]).await;
    assert!(said.unwrap().starts_with("plugin fixture.facts-lab "));
    host.reconcile().await.unwrap();
    let address = ("address".to_owned(), "https://127.0.0.1:1".to_owned());
    host.configure(LAB, &[address]).await.unwrap();
    assert_eq!(host.sources().len(), 1, "the plugin runs");
}

async fn asked(shelf: &Shelf) -> i64 {
    let house = &shelf.ada.house;
    house.db.execute("DELETE FROM person_record", []).unwrap();
    house.db.execute("UPDATE source_state SET rest_until=0", []).unwrap();
    arrange_now(&house.server, true).await.unwrap();
    let host = house.server.plugin_host().await.unwrap();
    let mut queue = Queue::default();
    for _ in 0..50 {
        if step(&house.server, host.sources(), &mut queue).await.unwrap() > Duration::from_secs(1) {
            return house.count("SELECT count(*) FROM person_record");
        }
    }
    panic!("the writers were never all looked up");
}

async fn switched(shelf: &Shelf, on: bool) -> (u16, Value) {
    let path = format!("admin/sources/plugins/{LAB}");
    shelf.admin("PUT", &path, json!({ "on": on })).await
}

async fn off_and_on(shelf: &Shelf) {
    for change in ["disable", "enable"] {
        let path = format!("admin/plugins/{LAB}/{change}");
        let (status, answer) = shelf.admin("POST", &path, json!({})).await;
        assert_eq!(status, 200, "{change}: {answer}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_source_that_came_installed_and_approved_asks_nothing_until_an_admin_turns_it_on() {
    let shelf = Shelf::new().await;
    installed_by_command(&shelf, package()).await;
    assert_eq!(asked(&shelf).await, 0);
    let (_, sources) = shelf.admin("GET", "admin/sources", Value::Null).await;
    assert_eq!(
        (&sources["people"][0]["id"], &sources["people"][0]["on"]),
        (&json!(LAB), &json!(false))
    );
    assert_eq!(sources["people"][0]["hosts"], json!(["127.0.0.1"]));
    let (status, sources) = switched(&shelf, true).await;
    assert_eq!((status, &sources["people"][0]["on"]), (200, &json!(true)));
    assert!(asked(&shelf).await > 0);
    assert_eq!(switched(&shelf, false).await.0, 200);
    assert_eq!(asked(&shelf).await, 0);
    off_and_on(&shelf).await;
    assert!(
        asked(&shelf).await > 0,
        "turning the plugin on in the app is an admin's word too"
    );
    assert_eq!(
        shelf
            .admin("PUT", "admin/sources/plugins/nobody", json!({ "on": true }))
            .await
            .0,
        404
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_update_that_came_by_command_and_supplies_more_asks_nothing_until_an_admin_agrees_again() {
    let shelf = Shelf::new().await;
    installed_by_command(&shelf, supplying("0.9.0", &["years"])).await;
    let approve = format!("admin/plugins/{LAB}/approve");
    let approved = shelf.admin("POST", &approve, json!({ "permissions": [HOST] })).await;
    assert_eq!(approved.0, 200, "{}", approved.1);
    assert!(asked(&shelf).await > 0, "approving in the app turns it on");
    installed_by_command(&shelf, supplying("0.9.1", &["years"])).await;
    assert!(asked(&shelf).await > 0, "the same as before");
    installed_by_command(&shelf, supplying("1.0.0", &["years", "biography"])).await;
    assert_eq!(asked(&shelf).await, 0);
    off_and_on(&shelf).await;
    assert_eq!(
        asked(&shelf).await,
        0,
        "turning the plugin on doesn't agree to more than before"
    );
    assert_eq!(switched(&shelf, true).await.0, 200);
    assert!(asked(&shelf).await > 0);
}
