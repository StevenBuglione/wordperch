use super::common::fixture;
use wordperch_core::language::Language;

use super::*;

pub(super) async fn shown(market: &Market, id: &str) -> MarketplaceGet {
    let item = item(market, id).await;
    let permissions: Vec<&str> = item.permissions.iter().map(String::as_str).collect();
    asked(&item.version, &permissions)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_part_of_the_server_in_use_becomes_a_plugin_once_and_one_not_in_use_is_only_offered() {
    let shop = Shop::new();
    let none = Vec::<String>::new();
    let parts = [(KAVITA, false), (S3_STORAGE, true), (VOICE_SERVICE, true)];
    let missing = shop.market(Path::new("/nowhere/shelf"), &[]);
    missing.settle(&parts).unwrap();
    assert_eq!(code(missing.adopt_waiting().await), "shelf_unavailable");
    assert_eq!(shop.lab.host.list().unwrap(), []);

    let market = shop.shipping();
    market.settle(&parts).unwrap();
    assert_eq!(market.adopt_waiting().await.unwrap(), [S3_STORAGE, VOICE_SERVICE]);
    for id in [S3_STORAGE, VOICE_SERVICE] {
        assert_eq!(market.need(id, Language::English).unwrap(), None);
        assert_eq!(item(&market, id).await.keeps, None, "its settings are the server's own");
        let info = shop.lab.host.info(id).unwrap().unwrap();
        assert_eq!((info.status, info.granted), (PluginStatus::Active, info.permissions));
    }
    let need = market.need(KAVITA, Language::English).unwrap().unwrap();
    assert_eq!((need.name.as_str(), need.state), ("Kavita", MarketplaceState::Get));

    market.settle(&parts).unwrap();
    assert_eq!(market.adopt_waiting().await.unwrap(), none);
    shop.lab.host.set_enabled(S3_STORAGE, false).await.unwrap();
    assert_eq!(
        market.need(S3_STORAGE, Language::English).unwrap().unwrap().state,
        MarketplaceState::Off
    );
    shop.lab.host.uninstall(S3_STORAGE, true).await.unwrap();
    market.settle(&[(KAVITA, true), (S3_STORAGE, true)]).unwrap();
    assert_eq!(market.adopt_waiting().await.unwrap(), none);
    assert_eq!(
        shop.lab.host.info(S3_STORAGE).unwrap(),
        None,
        "a removed one stays removed"
    );
    assert_eq!(shop.lab.host.info(KAVITA).unwrap(), None);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_restored_backup_gets_back_the_plugins_it_ran_and_none_that_were_removed() {
    let shop = Shop::new();
    let market = shop.shipping();
    for id in [KAVITA, S3_STORAGE, VOICE_SERVICE] {
        market.get(id, &shown(&market, id).await, OWNER).await.unwrap();
    }
    shop.lab.host.uninstall(S3_STORAGE, true).await.unwrap();
    for id in [KAVITA, VOICE_SERVICE] {
        std::fs::remove_file(shop.lab.dir.path().join("plugins").join(format!("{id}.wasm"))).unwrap();
    }
    shop.lab.host.reconcile().await.unwrap();
    assert_eq!(shop.lab.host.list().unwrap(), []);
    assert_eq!(market.adopt_waiting().await.unwrap(), Vec::<String>::new());

    wordperch_plugins::versions::note_restore(&shop.lab.store).unwrap();
    assert_eq!(market.adopt_waiting().await.unwrap(), [KAVITA, VOICE_SERVICE]);
    assert_eq!(market.need(KAVITA, Language::English).unwrap(), None);
    shop.lab.host.uninstall(KAVITA, true).await.unwrap();
    assert_eq!(market.adopt_waiting().await.unwrap(), Vec::<String>::new());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_voice_service_set_under_live_voice_needs_nothing_from_its_plugins_page() {
    let shop = Shop::new();
    let market = shop.shipping();
    let request = shown(&market, VOICE_SERVICE).await;
    assert!(shop.lab.host.voice_format(VOICE_SERVICE).is_none());
    let info = market.get(VOICE_SERVICE, &request, OWNER).await.unwrap();
    assert_eq!(
        (info.status, info.settings.unwrap_or_default()),
        (PluginStatus::Active, Vec::new())
    );
    assert!(shop.lab.host.voice_format(VOICE_SERVICE).is_some());
    assert_eq!(shop.lab.host.voices().len(), 0);
    shop.lab.host.set_enabled(VOICE_SERVICE, false).await.unwrap();
    assert!(shop.lab.host.voice_format(VOICE_SERVICE).is_none());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_part_of_the_server_in_use_becomes_a_plugin_once_and_the_owner_can_see_it() {
    let shop = Shop::new();
    let none = Vec::<String>::new();
    assert_eq!(shop.shipping().adopt_waiting().await.unwrap(), none);
    assert_eq!(shop.lab.host.list().unwrap(), []);
    let waits = format!("INSERT INTO server_setting(name, value) VALUES('plugins.adopt.{FILES}', 'waiting')");
    let set = |tx: &rusqlite::Transaction<'_>| -> wordperch_store::Result<usize> { Ok(tx.execute(&waits, [])?) };
    shop.lab.store.write(set).unwrap();
    let missing = shop.market(Path::new("/nowhere/shelf"), &[]);
    assert_eq!(code(missing.adopt_waiting().await), "shelf_unavailable");
    let without = shop.stocked("1.0.0", LAB_PERMISSIONS);
    assert_eq!(without.adopt_waiting().await.unwrap(), none);
    assert_eq!(shop.lab.host.list().unwrap(), []);

    let market = shop.shipping();
    assert_eq!(market.adopt_waiting().await.unwrap(), [FILES]);
    let info = shop.lab.host.info(FILES).unwrap().unwrap();
    assert_eq!(info.status, PluginStatus::Active);
    let granted = ["folders:read".to_owned(), "storage".to_owned()];
    assert_eq!(info.granted, Some(granted.to_vec()));
    let recent = market.recent().unwrap();
    let shown: Vec<_> = recent
        .iter()
        .map(|change| (change.name.as_str(), change.from.as_deref(), change.how))
        .collect();
    assert_eq!(shown, [("Music files", None, ALONE)]);

    assert_eq!(market.adopt_waiting().await.unwrap(), none);
    shop.lab.host.uninstall(FILES, false).await.unwrap();
    assert_eq!(market.adopt_waiting().await.unwrap(), none);
    assert_eq!(shop.lab.host.info(FILES).unwrap(), None, "a removed one stays removed");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_part_that_cannot_move_yet_never_holds_up_another() {
    let mut shop = Shop::new();
    let wordperch = Registry::start(Vec::new()).unwrap();
    shop.trust(&wordperch);
    let market = shop.stocked("1.0.0", LAB_PERMISSIONS);
    let list = serde_json::json!({"versions": [{"plugin": LAB, "version": "1.0.0", "reason": "It lost notes."}]});
    shop.block(1, &list, Some(&wordperch));
    market.refresh_blocks().await.unwrap();
    let catalog = shop.shelf.path().join(CATALOG_FILE);
    let read = |path: &Path| -> serde_json::Value { serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap() };
    let shipped = read(&repository().join(CATALOG_FILE));
    let files = shipped["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["id"] == FILES)
        .unwrap();
    let mut both = read(&catalog);
    both["items"].as_array_mut().unwrap().push(files.clone());
    std::fs::write(&catalog, both.to_string()).unwrap();
    let name = files["file"].as_str().unwrap();
    std::fs::copy(repository().join(name), shop.shelf.path().join(name)).unwrap();
    let waits = "INSERT INTO server_setting(name, value) VALUES('plugins.adopt.' || ?, 'waiting')";
    for id in [LAB, FILES] {
        let set = |tx: &rusqlite::Transaction<'_>| -> wordperch_store::Result<usize> { Ok(tx.execute(waits, [id])?) };
        shop.lab.store.write(set).unwrap();
    }
    assert_eq!(market.adopt_waiting().await.unwrap(), [FILES]);
    assert_eq!(shop.lab.host.info(FILES).unwrap().unwrap().status, PluginStatus::Active);
    assert_eq!(shop.lab.host.info(LAB).unwrap(), None);
    shop.block(2, &serde_json::json!({}), Some(&wordperch));
    market.refresh_blocks().await.unwrap();
    assert_eq!(market.adopt_waiting().await.unwrap(), [LAB]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn settings_and_keys_a_migration_wrote_come_along_and_off_stays_off() {
    const SERVICE: &str = "fixture.service";
    for (enabled, status) in [(1, PluginStatus::Active), (0, PluginStatus::Disabled)] {
        let shop = Shop::new();
        let market = shop.stocked_with(SERVICE, &fixture("service-lab"));
        let kept = r#"{"service.address":"https://storage.example","service.key":"synthetic-key"}"#;
        let migrate = |tx: &rusqlite::Transaction<'_>| -> wordperch_store::Result<()> {
            tx.execute(
                "INSERT INTO plugin_installation(id, enabled, granted_json, settings_json, updated_at)
                 VALUES(?1, ?2, '[]', ?3, 1)",
                rusqlite::params![SERVICE, enabled, kept],
            )?;
            let waits = "INSERT INTO server_setting(name, value) VALUES('plugins.adopt.' || ?1, 'waiting')";
            tx.execute(waits, [SERVICE])?;
            Ok(())
        };
        shop.lab.store.write(migrate).unwrap();
        assert_eq!(market.adopt_waiting().await.unwrap(), [SERVICE]);
        let info = shop.lab.host.info(SERVICE).unwrap().unwrap();
        assert_eq!((info.status, info.problem), (status, None));
        assert_eq!(info.granted.unwrap(), ["network:service"]);
        let stored = wordperch_plugins::state::record(&shop.lab.store, SERVICE)
            .unwrap()
            .unwrap();
        assert_eq!(stored.setting("service.address"), Some("https://storage.example"));
        assert_eq!(stored.setting("service.key"), Some("synthetic-key"));
        assert_eq!(market.recent().unwrap().len(), 1);
        assert_eq!(item(&market, SERVICE).await.keeps, Some(true));
    }
}

#[tokio::test]
async fn a_package_left_from_before_a_restore_is_taken_over_by_the_next_upgrade() {
    let shop = Shop::new();
    let waits = format!("INSERT INTO server_setting(name, value) VALUES('plugins.adopt.{FILES}', 'waiting')");
    let restored = |tx: &rusqlite::Transaction<'_>| -> wordperch_store::Result<()> {
        tx.execute("DELETE FROM server_setting WHERE name LIKE 'plugins.adopt.%'", [])?;
        tx.execute("DELETE FROM plugin_record WHERE plugin_id = ?1", [FILES])?;
        tx.execute("DELETE FROM plugin_installation WHERE id = ?1", [FILES])?;
        tx.execute(&waits, [])?;
        Ok(())
    };
    shop.lab.store.write(restored).unwrap();
    assert_eq!(shop.shipping().adopt_waiting().await.unwrap(), [FILES]);
    shop.lab.store.write(restored).unwrap();
    shop.lab.host.reconcile().await.unwrap();
    let left = shop.lab.host.info(FILES).unwrap().unwrap();
    assert_eq!(left.status, PluginStatus::AwaitingApproval);

    assert_eq!(shop.shipping().adopt_waiting().await.unwrap(), [FILES]);
    let info = shop.lab.host.info(FILES).unwrap().unwrap();
    assert_eq!(info.status, PluginStatus::Active);
}
