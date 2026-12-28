mod common;

use std::sync::Arc;
use wordperch_core::language::Language;

use common::{LAB, LAB_PERMISSIONS, Lab, fixture};
use wordperch_contract::types::PluginStatus;
use wordperch_plugins::registry::wire::{InstallRequest, RegistryInput};
use wordperch_plugins::registry::{Error, Registries};
use wordperch_testkit::registry::{Entry, Registry};

fn entry(id: &str, bytes: &[u8], permissions: &[&str]) -> Entry {
    let mut entry = Entry::new(id, "1.0.0", bytes.to_vec());
    entry.permissions = permissions.iter().map(|p| (*p).to_owned()).collect();
    entry
}

fn request(id: &str, permissions: &[&str]) -> InstallRequest {
    InstallRequest {
        plugin: id.into(),
        version: "1.0.0".into(),
        permissions: permissions.iter().map(|p| (*p).to_owned()).collect(),
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_registry_installs_through_the_host() {
    let lab = Lab::new(|_| {});
    let stand_in = Registry::start(vec![
        entry(LAB, &fixture("host-lab"), LAB_PERMISSIONS),
        entry("fixture.junk", b"PK\x03\x04 not a component", &[]),
        entry("fixture.liar", &fixture("probe"), &[]),
    ])
    .unwrap();
    let registries = Registries::new(Arc::clone(&lab.store))
        .unwrap()
        .allowing_loopback_http_for_tests();
    let input = RegistryInput {
        channel: None,
        access: None,
        label: "Stand-in".into(),
        url: stand_in.address(),
        public_keys: vec![stand_in.public_key()],
    };
    let id = registries.add(&input).unwrap().id;

    wordperch_plugins::reviewed::set_developer(&lab.store, false).unwrap();
    match registries.install(&id, &request(LAB, LAB_PERMISSIONS), &lab.host).await {
        Err(Error::Refused(failure)) => assert_eq!(failure.code, "developer_plugins_off", "{}", failure.detail),
        other => panic!("{other:?}"),
    }
    assert!(lab.host.plugin(LAB).is_none());
    wordperch_plugins::reviewed::set_developer(&lab.store, true).unwrap();

    let info = registries
        .install(&id, &request(LAB, LAB_PERMISSIONS), &lab.host)
        .await
        .unwrap();
    assert_eq!((info.id.as_str(), info.status), (LAB, PluginStatus::Active));
    let mut granted: Vec<String> = LAB_PERMISSIONS.iter().map(|p| (*p).to_owned()).collect();
    granted.sort();
    assert_eq!(info.granted, Some(granted));
    assert!(lab.host.plugin(LAB).is_some());
    let listing = registries.listing(&id, &lab.host, Language::English).await.unwrap();
    let listed = serde_json::to_value(&listing).unwrap();
    let lab_entry = listed["plugins"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == LAB)
        .unwrap()
        .clone();
    assert_eq!(
        (lab_entry["installed"].as_str(), lab_entry["action"].as_str()),
        (Some("1.0.0"), Some("installed"))
    );

    let refusal = |result: Result<_, Error>| match result {
        Err(Error::Refused(failure)) => (failure.code, failure.detail),
        other => panic!("{other:?}"),
    };
    assert_eq!(
        refusal(registries.install(&id, &request("fixture.junk", &[]), &lab.host).await),
        ("invalid_plugin", "The file is not a WebAssembly component.".to_owned())
    );
    let (code, _) = refusal(registries.install(&id, &request("fixture.liar", &[]), &lab.host).await);
    assert_eq!(code, "package_mismatch");
    assert_eq!(lab.host.list().unwrap().len(), 1, "nothing refused was installed");
}
