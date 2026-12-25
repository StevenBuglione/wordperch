use super::*;
use crate::api::plugins::install_stopped;

const OLD: &str = include_str!("../../../../../../../plugins/contract-fixtures/openlibrary.json");
const STORAGE: &str = "storage";
const KEEPS_DATA: &str = "Keep its own data on your server";

fn without_storage() -> String {
    let mut manifest: Value = serde_json::from_str(OLD).unwrap();
    let permissions = manifest["permissions"].as_array_mut().unwrap();
    permissions.retain(|asked| asked != STORAGE);
    manifest.to_string()
}

fn newest() -> Vec<u8> {
    std::fs::read(shelf().join("openlibrary.wasm")).unwrap()
}

async fn updated(home: &Home) -> String {
    let server = home.server(Some(shelf()), None);
    install_stopped::<crate::Tested>(&server.config, newest(), &[])
        .await
        .unwrap()
}

async fn details(server: &Arc<Api<crate::Tested>>, home: &Home) -> Value {
    let (_, list) = send(server, "GET", "admin/marketplace", &home.owner, Value::Null).await;
    let items = list["items"].as_array().unwrap();
    items.iter().find(|item| item["id"] == DETAILS).unwrap().clone()
}

async fn allows(server: &Arc<Api<crate::Tested>>, home: &Home, item: &Value) -> Value {
    let read = json!({"version": item["version"], "permissions": item["permissions"], "allow": true});
    let path = format!("admin/marketplace/{DETAILS}/get");
    let (status, answer) = send(server, "POST", &path, &home.owner, read).await;
    assert!((200..300).contains(&status), "{answer}");
    details(server, home).await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_server_update_renews_a_plugin_that_asks_for_nothing_new() {
    let home = Home::new();
    from_an_older_release(&home, DETAILS, "1.9.0", OLD);
    assert_eq!(updated(&home).await, "plugin openlibrary 2.1.0 is ACTIVE");
    assert_eq!(
        updated(&home).await,
        "plugin openlibrary 2.1.0 is ACTIVE",
        "twice is fine"
    );
    let server = home.server(Some(shelf()), None);
    let item = details(&server, &home).await;
    assert_eq!((state(&item), &item["installed"]), ("INSTALLED", &json!("2.1.0")));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_server_update_leaves_a_plugin_that_asks_for_more_working_and_offers_its_update() {
    let home = Home::new();
    from_an_older_release(&home, DETAILS, "1.9.0", &without_storage());
    assert_eq!(
        updated(&home).await,
        "Open Library 2.1.0 asks for more than you allowed. Version 1.9.0 keeps working. Review the update under Plugins."
    );
    let server = home.server(Some(shelf()), None);
    let item = details(&server, &home).await;
    assert_eq!((state(&item), &item["installed"]), ("UPDATE", &json!("1.9.0")));
    assert_eq!(item["asks"], json!([KEEPS_DATA]));
    let item = allows(&server, &home, &item).await;
    assert_eq!((state(&item), &item["installed"]), ("INSTALLED", &json!("2.1.0")));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_plugin_an_earlier_update_left_waiting_says_what_it_asks_and_one_press_allows_it() {
    let home = Home::new();
    from_an_older_release(&home, DETAILS, "1.9.0", OLD);
    home.db
        .execute(
            "UPDATE plugin_installation SET granted_json='[\"library:read\",\"network:openlibrary.org\"]'",
            [],
        )
        .unwrap();
    std::fs::copy(
        shelf().join("openlibrary.wasm"),
        home.state.path().join("plugins/openlibrary.wasm"),
    )
    .unwrap();
    let placed = std::fs::File::options()
        .write(true)
        .open(home.state.path().join("plugins/openlibrary.wasm"))
        .unwrap();
    placed.set_modified(std::time::UNIX_EPOCH).unwrap();
    let server = home.server(Some(shelf()), None);
    let item = details(&server, &home).await;
    assert_eq!((state(&item), &item["installed"]), ("NEEDS_APPROVAL", &json!("2.1.0")));
    assert_eq!(item["asks"], json!([KEEPS_DATA]));
    let item = allows(&server, &home, &item).await;
    assert_eq!(state(&item), "INSTALLED");
    assert_eq!(item["asks"], json!([]));
}
