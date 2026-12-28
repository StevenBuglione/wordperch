#![expect(clippy::expect_used, reason = "missing lab inputs must fail this test")]

mod common;

use std::sync::Arc;
use wordperch_artifacts::registry::{PullAccess, Registry, pin};
use wordperch_artifacts::signing::{Keys, decode_key, key_id};
use wordperch_core::language::Language;
use wordperch_plugins::registry::wire::Catalog;
use wordperch_plugins::registry::{CATALOG, MAX_PACKAGE};

fn fixture(name: &str) -> String {
    std::env::var(name).expect("tests/integration/plugin_private.py prepares these values")
}

#[tokio::test]
#[ignore = "requires the disposable local Zot registry"]
async fn a_private_source_requires_its_root_and_a_scoped_account_for_every_artifact() {
    let at = Registry::address(&fixture("WP_TEST_SOURCE")).unwrap();
    let ca = fixture("WP_TEST_AUTHORITY");
    let key = decode_key(&fixture("WP_TEST_PUBLISHER")).unwrap();
    let keys = Keys::from([(key_id(&key), key.to_vec())]);
    let allow = |password: &str| PullAccess::new(&at, "school/tools", Some("reader"), password).unwrap();
    let access = allow(&fixture("WP_TEST_PASSWORD"));
    let wrong_root = Registry::restricted(MAX_PACKAGE, access.clone(), None).unwrap();
    assert!(wrong_root.open(&at).await.is_err());
    let revoked = Registry::restricted(MAX_PACKAGE, allow("invalid"), Some(&ca)).unwrap();
    assert!(revoked.open(&at).await.is_err());
    let registry = Registry::restricted(MAX_PACKAGE, access, Some(&ca)).unwrap();
    let index = registry.open(&at).await.unwrap();
    assert!(index.signer(&keys).await.unwrap().is_some());
    let layer = index.only_layer().unwrap();
    assert_eq!(layer.media_type, CATALOG);
    let listing: Catalog = serde_json::from_slice(&index.blob(layer, MAX_PACKAGE).await.unwrap()).unwrap();
    let package = &listing.plugins[0].package;
    let pinned = pin(&at, &package.repository, &package.digest).unwrap();
    let artifact = registry.open(&pinned).await.unwrap();
    assert!(artifact.signer(&keys).await.unwrap().is_some());
    let bytes = artifact
        .blob(artifact.only_layer().unwrap(), MAX_PACKAGE)
        .await
        .unwrap();
    assert_eq!(
        bytes,
        include_bytes!("../../../plugins/shelf/wikipedia.wasm").as_slice()
    );
    assert!(
        registry
            .open(&pin(&at, "school/other", &package.digest).unwrap())
            .await
            .is_err()
    );
}

fn private_registry(lab: &common::Lab) -> impl Fn() -> wordperch_plugins::registry::Registries {
    use wordperch_crypto::tink::Keyset;
    use wordperch_plugins::registry::Registries;
    let publisher = decode_key(&fixture("WP_TEST_PUBLISHER")).expect("publisher public key");
    let trusted = Keys::from([(key_id(&publisher), publisher.to_vec())]);
    let key = Arc::new(Keyset::generate().expect("test key").aead().expect("test cipher"));
    move || {
        let key = Arc::clone(&key);
        Registries::new(Arc::clone(&lab.store))
            .expect("source database")
            .with_owner_key(Arc::new(move || Some(Arc::clone(&key))))
            .with_clock(|| 200)
            .trusting_for_tests(trusted.clone())
    }
}

fn private_input() -> wordperch_plugins::registry::wire::RegistryInput {
    use wordperch_contract::types::PluginPullAccess;
    use wordperch_plugins::registry::wire::RegistryInput;
    let grant = PluginPullAccess {
        path: "school/tools".to_owned(),
        username: Some("reader".to_owned()),
        secret: fixture("WP_TEST_PASSWORD"),
        ca: Some(fixture("WP_TEST_AUTHORITY")),
        expires_at: Some(300),
    };
    RegistryInput {
        channel: None,
        url: fixture("WP_TEST_SOURCE"),
        label: "Private collection".to_owned(),
        public_keys: vec![fixture("WP_TEST_PUBLISHER")],
        access: Some(grant),
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "requires the disposable local Zot registry"]
async fn rotation_recovery_and_revocation_preserve_an_installed_package() {
    use wordperch_plugins::registry::wire::InstallRequest;
    let lab = common::Lab::new(|_| {});
    let restart = private_registry(&lab);
    let input = private_input();
    let grant = input.access.clone().unwrap();
    let private = restart().add(&channel(&input)).unwrap();
    let selection = restart()
        .listing(&private.id, &lab.host, Language::English)
        .await
        .unwrap();
    assert_eq!(selection.plugins[0].name, "Wikipedia");
    restart().change_access(&private.id, None).unwrap();
    assert!(
        restart()
            .listing(&private.id, &lab.host, Language::English)
            .await
            .is_err()
    );
    restart().remove(&private.id).unwrap();
    let source = restart().add(&input).unwrap();
    assert!(!format!("{input:?}").contains(&grant.secret));
    let registries = restart();
    let public_list = serde_json::to_string(&registries.registries().unwrap()).unwrap();
    assert!(!public_list.contains(&grant.secret));
    assert!(!public_list.contains("CERTIFICATE"));
    let id = source.id;
    let listing = registries.listing(&id, &lab.host, Language::English).await.unwrap();
    let entry = &listing.plugins[0];
    let request = InstallRequest {
        plugin: entry.id.clone(),
        version: entry.version.clone(),
        permissions: entry.permissions.clone(),
    };
    let plugin = registries.install(&id, &request, &lab.host).await.unwrap();
    assert_eq!(plugin.id, "wikipedia");
    let mut wrong = grant.clone();
    wrong.secret = "invalid".into();
    registries.change_access(&id, Some(&wrong)).unwrap();
    assert!(restart().listing(&id, &lab.host, Language::English).await.is_err());
    registries.change_access(&id, Some(&grant)).unwrap();
    assert!(restart().listing(&id, &lab.host, Language::English).await.is_ok());
    assert!(
        restart()
            .with_clock(|| 300)
            .listing(&id, &lab.host, Language::English)
            .await
            .is_err()
    );
    registries.change_access(&id, None).unwrap();
    assert!(restart().listing(&id, &lab.host, Language::English).await.is_err());
    assert!(registries.remove(&id).unwrap());
    assert!(
        wordperch_plugins::registry::Host::plugins(&lab.host)
            .iter()
            .any(|p| p.id == plugin.id)
    );
}

#[tokio::test]
#[ignore = "requires the disposable local Zot registry"]
async fn program_instructions_evidence_and_blocks_use_the_same_private_grant() {
    let at = Registry::address(&fixture("WP_TEST_SOURCE")).unwrap();
    let ca = fixture("WP_TEST_AUTHORITY");
    let publisher = decode_key(&fixture("WP_TEST_PUBLISHER")).unwrap();
    let keys = Keys::from([(key_id(&publisher), publisher.to_vec())]);
    let client = |secret: &str| {
        let access = PullAccess::new(&at, "school/tools", Some("reader"), secret).unwrap();
        Registry::restricted(MAX_PACKAGE, access, Some(&ca)).unwrap()
    };
    let valid = client(&fixture("WP_TEST_PASSWORD"));
    let denied = client("withdrawn");
    for (tag, media) in [
        ("INSTRUCTIONS", "application/vnd.wordperch.agent.recipe.v1+json"),
        ("EVIDENCE", "application/vnd.in-toto+json"),
        ("BLOCKED", wordperch_plugins::registry::BLOCKED),
    ] {
        let hash = fixture(&format!("WP_TEST_{tag}"));
        let address = pin(&at, "school/tools", &hash).unwrap();
        assert!(denied.open(&address).await.is_err());
        let object = valid.open(&address).await.unwrap();
        assert_eq!(object.digest(), hash);
        assert!(object.signer(&keys).await.unwrap().is_some());
        let layer = object.only_layer().unwrap();
        assert_eq!(layer.media_type, media);
        let body = object.blob(layer, 65536).await.unwrap();
        let value: serde_json::Value = serde_json::from_slice(&body).unwrap();
        if tag == "BLOCKED" {
            assert_eq!(value["format"], 1);
        } else {
            assert_eq!(value["fixture"], tag.to_lowercase());
        }
    }
}

fn channel(
    input: &wordperch_plugins::registry::wire::RegistryInput,
) -> wordperch_plugins::registry::wire::RegistryInput {
    let stamp = "1".repeat(64);
    let mut private = input.clone();
    private.url.push_str("/selection");
    private.channel = Some(wordperch_contract::types::PluginChannel {
        namespace: "school/tools".into(),
        name: "private".into(),
        plugins: vec!["wikipedia".into()],
        curators: vec![fixture("WP_TEST_CURATOR")],
        verifiers: vec![fixture("WP_TEST_VERIFIER")],
        maximum_age: 100,
        host: stamp.clone(),
        runner: stamp.clone(),
        sdk: stamp.clone(),
        policy: stamp,
        helpers: None,
    });
    private
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "requires the disposable local Zot registry"]
async fn private_wikipedia_upgrades_and_rolls_back_without_access_to_the_registry() {
    use wordperch_contract::types::{MarketplaceGet, MarketplaceState, PluginChangeHow};
    use wordperch_plugins::market::Market;
    use wordperch_plugins::shelf::Shelf;
    let lab = common::Lab::new(|_| {});
    let restart = private_registry(&lab);
    let mut input = private_input();
    input.url.push_str("/upgrade");
    let shelf = || {
        Shelf::new(
            Some(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins/shelf")),
            &[],
        )
    };
    let market = || Market::with_shelf(Arc::clone(&lab.store), lab.host.clone(), restart(), shelf());
    let original = shelf().package("wikipedia").unwrap();
    let mut wanted = MarketplaceGet {
        registry: None,
        receipt: Some(original.sha256.clone()),
        version: original.manifest.version.clone(),
        permissions: original.manifest.permissions.clone(),
        allow: true,
        terms: None,
    };
    let id = "wikipedia";
    let first = market().get(id, &wanted, PluginChangeHow::Owner).await.unwrap();
    wordperch_plugins::state::put(&lab.store, id, "reference", "keep").unwrap();
    let source = restart().add(&input).unwrap();
    let offer = market()
        .offers(Language::English)
        .await
        .unwrap()
        .offers
        .into_iter()
        .find(|x| x.item.id == id)
        .unwrap()
        .item;
    assert_eq!(offer.registry.as_deref(), Some(source.id.as_str()));
    assert_eq!(offer.state, MarketplaceState::Update);
    wanted.registry = offer.registry;
    wanted.receipt = Some(offer.release.unwrap().receipt);
    wanted.version = offer.version;
    let updated = market().get(id, &wanted, PluginChangeHow::Owner).await.unwrap();
    assert_ne!(first.version, updated.version);
    assert_eq!(first.granted, updated.granted);
    restart().change_access(&source.id, None).unwrap();
    assert!(
        restart()
            .listing(&source.id, &lab.host, Language::English)
            .await
            .is_err()
    );
    let previous = market().go_back(id).await.unwrap();
    assert_eq!(previous.version, first.version);
    assert_eq!(previous.granted, first.granted);
    assert_eq!(
        wordperch_plugins::state::get(&lab.store, id, "reference")
            .unwrap()
            .as_deref(),
        Some("keep")
    );
}
