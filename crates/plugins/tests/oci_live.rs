#![expect(clippy::expect_used, clippy::panic, reason = "tests fail by panicking")]

mod common;

use std::sync::Arc;

use common::Lab;
use wordperch_contract::types::PluginStatus;
use wordperch_plugins::registry::wire::{InstallRequest, Listing, RegistryInput};
use wordperch_plugins::registry::{Error, Registries};

const PLUGIN: &str = "fixture.greeter";
const PERMISSIONS: &[&str] = &["storage"];

fn setting(name: &str) -> String {
    std::env::var(name).expect("tests/integration/plugin_registry.py sets this")
}

fn request(version: &str) -> InstallRequest {
    InstallRequest {
        plugin: PLUGIN.into(),
        version: version.into(),
        permissions: PERMISSIONS.iter().map(|p| (*p).to_owned()).collect(),
    }
}

fn actions(listing: &Listing) -> Vec<(&str, &str)> {
    listing
        .plugins
        .iter()
        .map(|entry| (entry.version.as_str(), entry.action.as_str()))
        .collect()
}

fn code<T: std::fmt::Debug>(result: Result<T, Error>) -> &'static str {
    match result {
        Err(Error::Refused(failure)) => failure.code,
        other => panic!("{other:?}"),
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "needs a registry filled by tests/integration/plugin_registry.py"]
async fn what_the_standard_tools_publish_installs_and_updates() {
    let lab = Lab::new(|_| {});
    let registries = Registries::new(Arc::clone(&lab.store))
        .unwrap()
        .allowing_loopback_http_for_tests();
    let host = setting("WORDPERCH_LIVE_REGISTRY");
    let add = |catalog: &str, key: &str| {
        let input = RegistryInput {
            access: None,
            label: "Live".into(),
            url: format!("{host}/{catalog}"),
            public_keys: vec![setting(key)],
        };
        registries.add(&input).unwrap().id
    };
    let id = add("example/plugins", "WORDPERCH_LIVE_KEY");
    let listing = registries.listing(&id, &lab.host).await.unwrap();
    assert_eq!(actions(&listing), [("1.0.0", "install"), ("2.0.0", "install")]);

    let installed = registries.install(&id, &request("1.0.0"), &lab.host).await.unwrap();
    assert_eq!(
        (installed.id.as_str(), installed.status),
        (PLUGIN, PluginStatus::Active)
    );
    let listing = registries.listing(&id, &lab.host).await.unwrap();
    assert_eq!(actions(&listing), [("1.0.0", "installed"), ("2.0.0", "update")]);

    let updated = registries.install(&id, &request("2.0.0"), &lab.host).await.unwrap();
    assert_eq!(
        (updated.version.as_str(), updated.status),
        ("2.0.0", PluginStatus::Active)
    );
    let older = registries.install(&id, &request("1.0.0"), &lab.host).await;
    assert_eq!(code(older), "plugin_downgrade");

    let shelf = add("example/shelf", "WORDPERCH_LIVE_KEY");
    let packages = registries.listing(&shelf, &lab.host).await.unwrap().plugins;
    assert_eq!(packages.len(), 11);
    for item in packages {
        assert_eq!(item.action, "install", "{}: {:?}", item.id, item.problem);
        let wanted = InstallRequest {
            plugin: item.id.clone(),
            version: item.version,
            permissions: item.permissions,
        };
        let info = registries.install(&shelf, &wanted, &lab.host).await.unwrap();
        assert_eq!(info.id, item.id);
    }

    let stranger = add("example/plugins:latest", "WORDPERCH_LIVE_OTHER_KEY");
    assert_eq!(
        code(registries.listing(&stranger, &lab.host).await),
        "registry_unsigned"
    );
    let unsigned = add("example/unsigned", "WORDPERCH_LIVE_KEY");
    assert_eq!(
        code(registries.listing(&unsigned, &lab.host).await),
        "registry_unsigned"
    );
}

fn trust(name: &str) -> wordperch_artifacts::signing::Keys {
    use wordperch_artifacts::signing::{Keys, decode_key, key_id};

    let point = decode_key(&setting(name)).expect("a disposable cosign key");
    Keys::from([(key_id(&point), point.to_vec())])
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "needs a registry filled by tests/integration/plugin_registry.py"]
async fn a_channel_cannot_replace_the_release_its_verifier_tested() {
    use wordperch_plugins::registry::channel::{Authorities, Request};
    use wordperch_plugins::release::Platform;
    use wordperch_plugins::release::evidence::Trust;

    let lab = Lab::new(|_| {});
    let registries = Registries::new(Arc::clone(&lab.store))
        .unwrap()
        .allowing_loopback_http_for_tests();
    let stamp = "1".repeat(64);
    let mut keys = Authorities {
        curators: &trust("WORDPERCH_LIVE_OTHER_KEY"),
        publishers: &trust("WORDPERCH_LIVE_KEY"),
        verifiers: &trust("WORDPERCH_LIVE_VERIFIER"),
        evidence: Trust {
            now: 100,
            maximum_age: 100,
            runner: &stamp,
            host: &stamp,
            policy: &stamp,
            sdk: &stamp,
            helpers: None,
            platform: Platform::Wasm,
        },
    };
    let mut request = Request {
        address: &format!("{}/example/selection:beta", setting("WORDPERCH_LIVE_REGISTRY")),
        namespace: "example",
        channel: "beta",
        plugin: "wikipedia",
        previous: None,
    };
    let verified = registries.verify_channel(&request, &keys).await.unwrap();
    assert_eq!(verified.serial, 3);
    assert!(verified.descriptor.program.is_none());
    assert_eq!(verified.descriptor.sha256, wordperch_artifacts::sha256(&verified.bytes));
    request.previous = Some((4, &verified.channel_digest));
    assert!(registries.verify_channel(&request, &keys).await.is_err());
    request.previous = Some((3, "different"));
    assert!(registries.verify_channel(&request, &keys).await.is_err());
    request.previous = Some((3, &verified.channel_digest));
    keys.evidence.now = 150;
    assert!(registries.verify_channel(&request, &keys).await.is_err());
    keys.evidence.now = 100;
    std::mem::swap(&mut keys.verifiers, &mut keys.publishers);
    assert!(registries.verify_channel(&request, &keys).await.is_err());
    keys.verifiers = keys.curators;
    assert!(registries.verify_channel(&request, &keys).await.is_err());
}
