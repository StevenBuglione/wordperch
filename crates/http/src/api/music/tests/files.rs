use std::os::unix::fs::symlink;

use axum::http::header;
use serde_json::{Value, json};

use super::world::{ANN, FILES, World};

const FOLDERS: &str = "admin/plugins/wordperch-music-files/folders";
const LOOK: &str = "admin/plugins/wordperch-music-files/look";

#[tokio::test]
async fn without_a_plugin_there_is_no_music() {
    let world = World::new().await;
    std::fs::create_dir_all(world.api.config.shared.join("Quiet")).unwrap();
    assert_eq!(world.get("owner", "admin/music").await, json!({"sources": []}));
    assert_eq!(world.get(ANN, "me/music").await, json!({"sources": []}));
    let missing = (404, "plugin_not_found".to_owned());
    assert_eq!(world.refused("owner", "GET", FOLDERS, &Value::Null).await, missing);
    let choice = json!({"directory": "Quiet"});
    let refused = world.refused("owner", "POST", FOLDERS, &choice).await;
    assert_eq!(refused, (404, "plugin_folder_not_found".to_owned()));
    let readers = format!("admin/music/sources/{FILES}/readers");
    let nobody = world
        .refused("owner", "PUT", &readers, &json!({"readers": [ANN]}))
        .await;
    assert_eq!(nobody, (404, "music_source_not_found".to_owned()));
}

#[tokio::test]
async fn the_owner_chooses_folders_inside_the_shared_folder_only() {
    let world = World::with_files().await;
    let root = world.api.config.shared.clone();
    let none = world.get("owner", FOLDERS).await;
    assert_eq!((&none["reachable"], &none["folders"]), (&json!(false), &json!([])));
    std::fs::create_dir_all(root.join("Quiet")).unwrap();
    std::fs::create_dir_all(root.join("Loud")).unwrap();
    symlink("/etc", root.join("Elsewhere")).unwrap();
    let before = world.get("owner", FOLDERS).await;
    assert_eq!(
        (&before["label"], &before["available"]),
        (&json!("Music folders"), &json!(["Loud", "Quiet"]))
    );
    for directory in ["..", "../", "/etc", "Elsewhere", "Quiet/../Loud", "Missing"] {
        let choice = json!({"directory": directory});
        let refusal = world.refused("owner", "POST", FOLDERS, &choice).await;
        assert_eq!(refusal, (422, "plugin_folder_unavailable".to_owned()), "{directory}");
    }
    let chosen = world.ok("owner", "POST", FOLDERS, &json!({"directory": "Quiet"})).await;
    let id = chosen["folders"][0]["id"].as_str().unwrap();
    let whole = world.refused("owner", "POST", FOLDERS, &json!({"directory": ""})).await;
    assert_eq!(whole, (409, "plugin_folder_overlaps".to_owned()));
    let shown = world.get("owner", "admin/music").await;
    let source = &shown["sources"][0];
    assert_eq!((&source["id"], &source["readers"]), (&json!(FILES), &json!([])));
    assert_eq!(source["folders"]["folders"][0]["directory"], "Quiet");
    let one = format!("{FOLDERS}/{id}");
    for (verb, path) in [("GET", FOLDERS), ("POST", FOLDERS), ("POST", LOOK), ("DELETE", &one)] {
        assert_eq!(world.send(ANN, verb, path, &Value::Null).await.0, 403, "{verb} {path}");
    }
    world.ok("owner", "POST", LOOK, &Value::Null).await;
    let after = world.ok("owner", "DELETE", &one, &Value::Null).await;
    assert_eq!(after["folders"], json!([]));
    let again = world.refused("owner", "DELETE", &one, &Value::Null).await;
    assert_eq!(again, (404, "plugin_folder_not_found".to_owned()));
    assert!(root.join("Quiet").is_dir());
    let set = world.reply("owner", "GET", FOLDERS, &Value::Null, &[]).await;
    assert_eq!(set.headers().get(header::CACHE_CONTROL).unwrap(), "no-store");
}

#[tokio::test]
async fn the_servers_own_places_are_never_lent_to_a_plugin() {
    let world = World::new().await;
    let config = &world.api.config;
    let lent = crate::api::plugins::lent(config);
    assert_eq!(lent.root, config.shared);
    for own in [&config.state, &config.backups, &config.plugins.folder] {
        assert!(lent.never.contains(own), "{own:?}");
    }
    assert_eq!(config.key_file.as_ref(), lent.never.last());
}
