use super::*;

const FILES: &str = "wordperch-music-files";
const OLDER: &str = "0.9.0";
const FOLDERS: &str = "admin/plugins/wordperch-music-files/folders";
const UPDATE: &str = "admin/plugin-updates/plugin/wordperch-music-files";

fn manifest() -> Value {
    serde_json::from_str(include_str!(
        "../../../../../../../plugins/contract-fixtures/wordperch-music-files.json"
    ))
    .unwrap()
}

fn older_music_files(home: &Home) {
    let bytes = std::fs::read(shelf().join("wordperch-music-files.wasm")).unwrap();
    let mut manifest = manifest();
    manifest["version"] = json!(OLDER);
    let older = wordperch_plugins::package::with_manifest(&bytes, &manifest.to_string());
    let folder = home.state.path().join("plugins");
    std::fs::create_dir_all(&folder).unwrap();
    let placed = std::fs::File::create(folder.join("wordperch-music-files.wasm")).unwrap();
    std::io::Write::write_all(&mut &placed, &older).unwrap();
    placed.set_modified(std::time::UNIX_EPOCH).unwrap();
    home.db
        .execute(
            "INSERT INTO plugin_installation(id,enabled,granted_json,settings_json,updated_at,reviewed_sha256)
             VALUES(?,1,?,'{}',1,?)",
            rusqlite::params![FILES, manifest["permissions"].to_string(), sha256(&older)],
        )
        .unwrap();
}

impl World {
    async fn music(&self) -> (Value, Value, Value) {
        let music = self.ok("GET", "admin/music", Value::Null).await;
        let source = &music["sources"][0];
        let folder = &source["folders"]["folders"][0];
        (
            source["readers"].clone(),
            folder["id"].clone(),
            folder["directory"].clone(),
        )
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn music_files_updates_and_goes_back_with_its_folder_and_readers() {
    let home = Home::new();
    older_music_files(&home);
    let world = World::at(home, passing()).await;
    let installed = async || world.item(FILES).await["installed"].clone();
    assert_eq!(installed().await, OLDER);

    let quiet = world.server.config.shared.join("Quiet");
    std::fs::create_dir_all(&quiet).unwrap();
    let ada = world.reader("ada").await;
    let me = send(&world.server, "GET", "me", &ada, Value::Null).await.1["id"].clone();
    world.ok("POST", FOLDERS, json!({"directory": "Quiet"})).await;
    let readers = format!("admin/music/sources/{FILES}/readers");
    world.ok("PUT", &readers, json!({"readers": [me]})).await;
    let music = world.music().await;
    assert_eq!((&music.0, &music.2), (&json!([me]), &json!("Quiet")));

    let version = manifest()["version"].clone();
    let waiting = world.updates().await;
    let row = &waiting["available"][0];
    assert_eq!(
        (&row["id"], &row["from"], &row["to"], &row["asks"]),
        (&json!(FILES), &json!(OLDER), &version, &json!([])),
        "{waiting}"
    );
    let chosen = json!({"version": row["to"], "permissions": row["permissions"], "terms": row["terms"]});
    world.ok("POST", &format!("{UPDATE}/update"), chosen).await;
    let done = world.once_updated(none_available).await;
    assert_eq!(
        (&done["recent"][0]["id"], &done["recent"][0]["how"]),
        (&json!(FILES), &json!("OWNER"))
    );
    assert_eq!(installed().await, version);
    assert_eq!(world.music().await, music);

    world.ok("POST", &format!("{UPDATE}/back"), Value::Null).await;
    assert_eq!(installed().await, OLDER);
    assert_eq!(world.music().await, music);
}
