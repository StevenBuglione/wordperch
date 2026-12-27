#![expect(clippy::expect_used, clippy::panic, reason = "tests fail by panicking")]

mod common;

use std::sync::Arc;

use common::Lab;
use wordperch_contract::types::PluginStatus;
use wordperch_core::language::Language;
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
            channel: None,
            access: None,
            label: "Live".into(),
            url: format!("{host}/{catalog}"),
            public_keys: vec![setting(key)],
        };
        registries.add(&input).unwrap().id
    };
    let id = add("example/plugins", "WORDPERCH_LIVE_KEY");
    let listing = registries.listing(&id, &lab.host, Language::English).await.unwrap();
    assert_eq!(actions(&listing), [("1.0.0", "install"), ("2.0.0", "install")]);

    let installed = registries.install(&id, &request("1.0.0"), &lab.host).await.unwrap();
    assert_eq!(
        (installed.id.as_str(), installed.status),
        (PLUGIN, PluginStatus::Active)
    );
    let listing = registries.listing(&id, &lab.host, Language::English).await.unwrap();
    assert_eq!(actions(&listing), [("1.0.0", "installed"), ("2.0.0", "update")]);

    let updated = registries.install(&id, &request("2.0.0"), &lab.host).await.unwrap();
    assert_eq!(
        (updated.version.as_str(), updated.status),
        ("2.0.0", PluginStatus::Active)
    );
    let older = registries.install(&id, &request("1.0.0"), &lab.host).await;
    assert_eq!(code(older), "plugin_downgrade");

    let shelf = add("example/shelf", "WORDPERCH_LIVE_KEY");
    let official = registries.clone().trusting_for_tests(trust("WORDPERCH_LIVE_KEY"));
    let packages = official
        .listing(&shelf, &lab.host, Language::English)
        .await
        .unwrap()
        .plugins;
    assert_eq!(packages.len(), 11);
    for item in packages {
        assert_eq!(item.action, "install", "{}: {:?}", item.id, item.problem);
        let wanted = InstallRequest {
            plugin: item.id.clone(),
            version: item.version,
            permissions: item.permissions,
        };
        let info = official.install(&shelf, &wanted, &lab.host).await.unwrap();
        assert_eq!(info.id, item.id);
    }

    let stranger = add("example/plugins:latest", "WORDPERCH_LIVE_OTHER_KEY");
    assert_eq!(
        code(registries.listing(&stranger, &lab.host, Language::English).await),
        "registry_unsigned"
    );
    let unsigned = add("example/unsigned", "WORDPERCH_LIVE_KEY");
    assert_eq!(
        code(registries.listing(&unsigned, &lab.host, Language::English).await),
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
    let clock: i64 = setting("WORDPERCH_LIVE_CLOCK").parse().unwrap();
    let mut keys = Authorities {
        curators: &trust("WORDPERCH_LIVE_OTHER_KEY"),
        publishers: &trust("WORDPERCH_LIVE_KEY"),
        verifiers: &trust("WORDPERCH_LIVE_VERIFIER"),
        evidence: Trust {
            now: clock,
            maximum_age: 8000,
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
    keys.evidence.now = clock + 7200;
    assert!(registries.verify_channel(&request, &keys).await.is_err());
    keys.evidence.now = clock;
    std::mem::swap(&mut keys.verifiers, &mut keys.publishers);
    assert!(registries.verify_channel(&request, &keys).await.is_err());
    std::mem::swap(&mut keys.verifiers, &mut keys.publishers);
    request.plugin = "wordperch-codex";
    assert!(registries.verify_channel(&request, &keys).await.is_err());
    keys.evidence.platform = Platform::LinuxAmd64;
    assert!(registries.verify_channel(&request, &keys).await.is_err());
    keys.evidence.helpers = Some(&stamp);
    let adapter = registries.verify_channel(&request, &keys).await.unwrap();
    assert_eq!(adapter.descriptor.program.as_deref(), Some("codex"));
    assert_eq!(
        adapter.recipe.as_deref(),
        Some(include_bytes!("../../agents/recipes/codex.json").as_slice())
    );
    keys.evidence.platform = Platform::LinuxArm64;
    assert!(registries.verify_channel(&request, &keys).await.is_err());
    keys.verifiers = keys.curators;
    assert!(registries.verify_channel(&request, &keys).await.is_err());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "requires the local signed Wikipedia pilot"]
async fn only_the_original_publisher_can_update_a_bundled_id_and_the_reader_can_return_to_the_shelf() {
    use wordperch_contract::types::{MarketplaceGet, MarketplaceState, PluginChangeHow};
    use wordperch_plugins::market::Market;
    use wordperch_plugins::shelf::Shelf;

    let lab = Lab::new(|_| {});
    let registries = Registries::new(Arc::clone(&lab.store))
        .unwrap()
        .allowing_loopback_http_for_tests();
    let source = registries
        .add(&RegistryInput {
            channel: None,
            access: None,
            label: "Independent pilot".into(),
            url: format!("{}/example/pilot", setting("WORDPERCH_LIVE_REGISTRY")),
            public_keys: vec![setting("WORDPERCH_LIVE_KEY")],
        })
        .unwrap();
    let refused = registries
        .listing(&source.id, &lab.host, Language::English)
        .await
        .unwrap()
        .plugins
        .remove(0);
    assert_eq!(refused.action, "unavailable");
    let request = InstallRequest {
        plugin: refused.id.clone(),
        version: refused.version.clone(),
        permissions: refused.permissions.clone(),
    };
    assert_eq!(
        code(registries.install(&source.id, &request, &lab.host).await),
        "plugin_id_reserved"
    );
    let registries = registries.trusting_for_tests(trust("WORDPERCH_LIVE_KEY"));
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins/shelf");
    let shelf = Shelf::new(Some(path), &[]);
    let original = shelf.package("wikipedia").unwrap();
    let market = Market::with_shelf(Arc::clone(&lab.store), lab.host.clone(), registries, shelf);
    let mut wanted = MarketplaceGet {
        receipt: None,
        version: original.manifest.version.clone(),
        permissions: original.manifest.permissions.clone(),
        allow: true,
        registry: None,
        terms: None,
    };
    let first = market.get("wikipedia", &wanted, PluginChangeHow::Owner).await.unwrap();
    wordperch_plugins::state::put(&lab.store, "wikipedia", "test", "keep").unwrap();
    let mut offers = market
        .offers(Language::English)
        .await
        .unwrap()
        .offers
        .into_iter()
        .map(|offer| offer.item)
        .filter(|item| item.id == "wikipedia");
    let offer = offers.next().unwrap();
    assert!(offers.next().is_none());
    assert_eq!(offer.state, MarketplaceState::Update);
    assert_eq!(offer.registry.as_deref(), Some(source.id.as_str()));
    assert_eq!(offer.asks.len(), 0);
    wanted.version = offer.version.clone();
    wanted.registry = offer.registry;
    wanted.receipt = Some(offer.release.unwrap().receipt);
    let next = market.get("wikipedia", &wanted, PluginChangeHow::Owner).await.unwrap();
    assert_eq!(next.id, first.id);
    assert_eq!(next.version, offer.version);
    assert_eq!(next.granted, first.granted);
    let restored = market.go_back("wikipedia").await.unwrap();
    assert_eq!(restored.sha256, first.sha256);
    assert_eq!(restored.granted, first.granted);
    assert_eq!(restored.status, first.status);
    assert_eq!(restored.version, first.version);
    let state = wordperch_plugins::state::get(&lab.store, "wikipedia", "test").unwrap();
    assert_eq!(state.as_deref(), Some("keep"));
    let retry = market.get("wikipedia", &wanted, PluginChangeHow::Automatic).await;
    assert_eq!(code(retry), "update_rejected");
}

fn rotation_source() -> RegistryInput {
    use wordperch_contract::types::PluginChannel;
    let stamp = "1".repeat(64);
    RegistryInput {
        access: None,
        public_keys: vec![setting("WORDPERCH_RETIRED_KEY"), setting("WORDPERCH_LIVE_KEY")],
        label: "Reading room".into(),
        url: format!("{}/example/selection:beta", setting("WORDPERCH_LIVE_REGISTRY")),
        channel: Some(PluginChannel {
            namespace: "example".into(),
            name: "beta".into(),
            plugins: vec!["wikipedia".into()],
            curators: vec![setting("WORDPERCH_LIVE_OTHER_KEY")],
            verifiers: vec![setting("WORDPERCH_LIVE_VERIFIER")],
            host: stamp.clone(),
            policy: stamp.clone(),
            sdk: stamp.clone(),
            runner: stamp,
            helpers: None,
            maximum_age: 8000,
        }),
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "requires the signed loopback channel"]
async fn channel_marketplace_rechecks_approval_and_accepts_an_overlapping_key_rotation() {
    use wordperch_contract::types::{MarketplaceGet, PluginChangeHow};
    use wordperch_plugins::market::Market;
    use wordperch_plugins::shelf::Shelf;
    let lab = Lab::new(|_| {});
    let clock: i64 = setting("WORDPERCH_LIVE_CLOCK").parse().unwrap();
    let registries = Registries::new(Arc::clone(&lab.store))
        .unwrap()
        .allowing_loopback_http_for_tests()
        .with_clock(move || clock)
        .trusting_for_tests(trust("WORDPERCH_LIVE_KEY"));
    let mut input = rotation_source();
    let first = registries.add(&input).unwrap();
    let listing = registries
        .listing(&first.id, &lab.host, Language::English)
        .await
        .unwrap();
    assert_eq!(listing.plugins[0].name, "Wikipedia");
    registries.remove(&first.id).unwrap();
    let current = input.public_keys.pop().unwrap();
    let retired = registries.add(&input).unwrap();
    assert!(
        registries
            .listing(&retired.id, &lab.host, Language::English)
            .await
            .is_err()
    );
    registries.remove(&retired.id).unwrap();
    input.public_keys = vec![current];
    let source = registries.add(&input).unwrap();
    let market = Market::with_shelf(
        Arc::clone(&lab.store),
        lab.host.clone(),
        registries.clone(),
        Shelf::new(None, &[]),
    );
    let offer = market
        .offers(Language::English)
        .await
        .unwrap()
        .offers
        .into_iter()
        .find(|offer| offer.item.registry.as_deref() == Some(&source.id))
        .unwrap()
        .item;
    let release = offer.release.unwrap();
    assert_eq!(release.channel, "beta");
    let mut wanted = MarketplaceGet {
        registry: Some(source.id),
        receipt: Some(release.receipt),
        version: offer.version,
        permissions: offer.permissions,
        allow: true,
        terms: None,
    };
    let expired = Market::with_shelf(
        Arc::clone(&lab.store),
        lab.host.clone(),
        registries.with_clock(move || clock + 7200),
        Shelf::new(None, &[]),
    );
    assert!(expired.get("wikipedia", &wanted, PluginChangeHow::Owner).await.is_err());
    assert_eq!(
        code(market.get("wikipedia", &wanted, PluginChangeHow::Automatic).await),
        "update_not_automatic"
    );
    let approved = wanted.receipt.replace("wrong".into());
    assert_eq!(
        code(market.get("wikipedia", &wanted, PluginChangeHow::Owner).await),
        "plugin_release_changed"
    );
    wanted.receipt = approved;
    let installed = market.get("wikipedia", &wanted, PluginChangeHow::Owner).await.unwrap();
    assert_eq!(installed.version, wanted.version);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "requires a separately signed sample on the disposable registry"]
async fn a_community_publisher_can_install_a_new_id_without_an_official_signing_key() {
    let lab = Lab::new(|_| {});
    let registries = Registries::new(Arc::clone(&lab.store))
        .unwrap()
        .allowing_loopback_http_for_tests();
    let input = RegistryInput {
        channel: None,
        access: None,
        label: "Community".into(),
        url: format!("{}/example/community", setting("WORDPERCH_LIVE_REGISTRY")),
        public_keys: vec![setting("WORDPERCH_COMMUNITY_KEY")],
    };
    let source = registries.add(&input).unwrap();
    let listing = registries
        .listing(&source.id, &lab.host, Language::English)
        .await
        .unwrap();
    assert_eq!(listing.plugins.len(), 1);
    let offered = &listing.plugins[0];
    assert_eq!(offered.id, setting("WORDPERCH_COMMUNITY_ID"));
    assert_eq!(offered.action, "install");
    let wanted = InstallRequest {
        plugin: offered.id.clone(),
        version: offered.version.clone(),
        permissions: offered.permissions.clone(),
    };
    let installed = registries.install(&source.id, &wanted, &lab.host).await.unwrap();
    assert_eq!(installed.id, wanted.plugin);
    assert_eq!(installed.version, wanted.version);
    assert_eq!(installed.status, PluginStatus::Active);
}
