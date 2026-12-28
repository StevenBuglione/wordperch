use wordperch_contract::types::{PluginChangeHow, PluginChannel};
use wordperch_core::language::Language;
use wordperch_plugins::registry::wire::RegistryInput;
use wordperch_plugins::registry::{Consent, Error};
use wordperch_plugins::release::Platform;
use wordperch_testkit::registry::{Role, Signing};

use super::signed::{CODEX, Draft, GREETER, Offer, RIVAL, STAMP};
use super::{FakeHost, NOW, World, refused, request, world};

const INVALID: &str = "Check the channel name, plugin list, trust roles and build fingerprints.";

fn source(w: &World) -> RegistryInput {
    RegistryInput {
        label: "Reading room".into(),
        url: format!("{}/plugins/channel:stable", w.stand_in.host()),
        public_keys: vec![w.stand_in.public_key(), w.stand_in.public_key_of(Role::Rival)],
        access: None,
        channel: Some(PluginChannel {
            namespace: "plugins".into(),
            name: "stable".into(),
            plugins: vec![GREETER.into()],
            curators: vec![w.stand_in.public_key_of(Role::Curator)],
            verifiers: vec![w.stand_in.public_key_of(Role::Verifier)],
            maximum_age: 5000,
            host: STAMP.into(),
            sdk: STAMP.into(),
            runner: STAMP.into(),
            policy: STAMP.into(),
            helpers: None,
        }),
    }
}

fn with(w: &World, change: impl FnOnce(&mut PluginChannel)) -> RegistryInput {
    let mut input = source(w);
    change(input.channel.as_mut().unwrap());
    input
}

fn policies(w: &World) -> i64 {
    let count = "SELECT count(*) FROM server_setting WHERE name LIKE 'plugin.registry.%.channel'";
    w.store
        .read(|db| {
            db.query_row(count, [], |row| row.get(0))
                .map_err(wordperch_store::StoreError::from)
        })
        .unwrap()
}

fn change(w: &World, sql: &str) {
    w.store
        .write(|db| db.execute_batch(sql).map_err(wordperch_store::StoreError::from))
        .unwrap();
}

#[tokio::test]
async fn a_saved_channel_lists_what_its_packages_say_and_leaves_with_its_source() {
    let w = world(Vec::new());
    Draft::good().publish(&w);
    let id = w.registries.add(&source(&w)).unwrap().id;
    assert_eq!(policies(&w), 1);
    let host = FakeHost::default();
    let listing = w.registries.listing(&id, &host, Language::English).await.unwrap();
    assert_eq!(listing.name.as_deref(), Some("Reading room"));
    let [plugin] = listing.plugins.as_slice() else {
        unreachable!("one plugin")
    };
    assert_eq!(
        (plugin.id.as_str(), plugin.name.as_str(), plugin.version.as_str()),
        (GREETER, "Greeter", "1.0.0")
    );
    assert_eq!(
        (plugin.publisher.as_str(), plugin.description.as_str()),
        ("Fixture Co", "Says hello.")
    );
    assert_eq!(plugin.action, "install");
    assert_eq!(plugin.signed_by.as_deref(), Some(w.stand_in.key_id().as_str()));
    assert!(w.registries.remove(&id).unwrap());
    assert_eq!(policies(&w), 0);
}

#[test]
fn a_policy_that_could_not_protect_anyone_is_never_saved() {
    let w = world(Vec::new());
    let (publisher, rival) = (w.stand_in.public_key(), w.stand_in.public_key_of(Role::Rival));
    let curator = w.stand_in.public_key_of(Role::Curator);
    let inputs = [
        ("bundled", with(&w, |p| p.name = "bundled".into())),
        ("catalog", with(&w, |p| p.name = "catalog".into())),
        ("no name", with(&w, |p| p.name = String::new())),
        ("long name", with(&w, |p| p.name = "n".repeat(129))),
        ("spaced name", with(&w, |p| p.name = "two words".into())),
        ("dots", with(&w, |p| p.name = "..".into())),
        ("climbing", with(&w, |p| p.namespace = "plugins/../other".into())),
        ("open namespace", with(&w, |p| p.namespace = "plugins/".into())),
        ("no plugins", with(&w, |p| p.plugins.clear())),
        (
            "33 plugins",
            with(&w, |p| p.plugins = (0..33).map(|n| format!("p{n}")).collect()),
        ),
        ("repeated plugin", with(&w, |p| p.plugins.push(GREETER.into()))),
        ("odd plugin", with(&w, |p| p.plugins.push("a/b".into()))),
        ("no age", with(&w, |p| p.maximum_age = 0)),
        ("over 90 days", with(&w, |p| p.maximum_age = 7_776_001)),
        ("host", with(&w, |p| p.host = "1".repeat(63))),
        ("runner", with(&w, |p| p.runner = "G".repeat(64))),
        ("sdk", with(&w, |p| p.sdk = "A".repeat(64))),
        ("policy", with(&w, |p| p.policy = String::new())),
        ("helpers", with(&w, |p| p.helpers = Some("1".into()))),
        ("no curator", with(&w, |p| p.curators.clear())),
        ("no verifier", with(&w, |p| p.verifiers.clear())),
        (
            "six curators",
            with(&w, |p| p.curators = vec![p.curators[0].clone(); 6]),
        ),
        ("unreadable key", with(&w, |p| p.verifiers = vec!["AAAA".into()])),
        ("publisher curates", with(&w, |p| p.curators.push(publisher))),
        ("publisher verifies", with(&w, |p| p.verifiers.push(rival))),
        ("curator verifies", with(&w, |p| p.verifiers.push(curator))),
    ];
    let before = w.registries.registries().unwrap().registries.len();
    for (name, input) in inputs {
        let expected = ("plugin_release_refused", 422, INVALID.to_owned());
        assert_eq!(refused(w.registries.add(&input)), expected, "{name}");
    }
    assert_eq!(w.registries.registries().unwrap().registries.len(), before);
    assert_eq!(policies(&w), 0);
    w.registries.add(&source(&w)).unwrap();
}

#[tokio::test]
async fn a_damaged_or_weakened_policy_never_falls_back_to_an_ordinary_catalog() {
    let host = FakeHost::default();
    for damage in [
        "UPDATE server_setting SET value='{}' WHERE name LIKE 'plugin.registry.%'",
        "UPDATE server_setting SET value=json_set(value,'$.name','catalog') WHERE name LIKE 'plugin.registry.%'",
        "UPDATE server_setting SET value=json_set(value,'$.verifiers',json_extract(value,'$.curators')) \
         WHERE name LIKE 'plugin.registry.%'",
    ] {
        let w = world(Vec::new());
        Draft::good().publish(&w);
        let id = w.registries.add(&source(&w)).unwrap().id;
        w.registries.listing(&id, &host, Language::English).await.unwrap();
        change(&w, damage);
        let expected = ("plugin_release_refused", 422, INVALID.to_owned());
        assert_eq!(
            refused(w.registries.listing(&id, &host, Language::English).await),
            expected,
            "{damage}"
        );
    }
}

#[tokio::test]
async fn the_limits_in_the_policy_are_the_ones_applied() {
    let host = FakeHost::default();
    let evidence = "Evidence does not match the trusted platform, tools or policy.";
    let stale = "The channel is stale or does not match this source.";
    let other = || "2".repeat(64);
    let w = world(Vec::new());
    Draft::good().publish(&w);
    let cases = [
        (with(&w, |p| p.host = other()), evidence),
        (with(&w, |p| p.runner = other()), evidence),
        (with(&w, |p| p.sdk = other()), evidence),
        (with(&w, |p| p.policy = other()), evidence),
        (with(&w, |p| p.maximum_age = 1099), stale),
        (with(&w, |p| p.name = "beta".into()), stale),
        (
            with(&w, |p| p.plugins.push("fixture.missing".into())),
            "The channel does not include this plugin.",
        ),
    ];
    for (input, detail) in cases {
        let id = w.registries.add(&input).unwrap().id;
        let expected = ("plugin_release_refused", 422, detail.to_owned());
        assert_eq!(
            refused(w.registries.listing(&id, &host, Language::English).await),
            expected
        );
        w.registries.remove(&id).unwrap();
    }
    let id = w.registries.add(&source(&w)).unwrap().id;
    let later = w.registries.clone().with_clock(|| NOW + 1000);
    assert_eq!(refused(later.listing(&id, &host, Language::English).await).2, stale);
    w.registries.listing(&id, &host, Language::English).await.unwrap();
}

#[tokio::test]
async fn one_listing_has_one_publisher() {
    let w = world(Vec::new());
    let (first, second) = (Offer::wasm(GREETER), Offer::wasm("fixture.second"));
    let input = with(&w, |p| p.plugins.push("fixture.second".into()));
    let id = w.registries.add(&input).unwrap().id;
    let host = FakeHost::default();
    Draft::of(vec![first.clone(), second.clone()]).publish(&w);
    assert_eq!(
        w.registries
            .listing(&id, &host, Language::English)
            .await
            .unwrap()
            .plugins
            .len(),
        2
    );
    change(&w, "DELETE FROM server_setting WHERE name LIKE 'plugin.channel.%'");
    let mut rival = second;
    rival.signing = RIVAL;
    rival.release.signing = RIVAL;
    Draft::of(vec![first, rival]).publish(&w);
    assert_eq!(
        refused(w.registries.listing(&id, &host, Language::English).await).2,
        "A channel needs one consistent revision, publisher and curator."
    );
}

#[tokio::test]
async fn a_program_is_checked_for_the_machine_the_server_runs_on() {
    let here = if cfg!(target_arch = "aarch64") {
        Platform::LinuxArm64
    } else {
        Platform::LinuxAmd64
    };
    let elsewhere = if here == Platform::LinuxAmd64 {
        Platform::LinuxArm64
    } else {
        Platform::LinuxAmd64
    };
    let w = world(Vec::new());
    let input = with(&w, |p| {
        p.plugins = vec![CODEX.into()];
        p.helpers = Some(STAMP.into());
    });
    let id = w.registries.add(&input).unwrap().id;
    let host = FakeHost::default();
    Draft::of(vec![Offer::native(elsewhere)]).publish(&w);
    assert_eq!(
        refused(w.registries.listing(&id, &host, Language::English).await).2,
        "No qualification is available for this platform."
    );
    Draft::of(vec![Offer::native(here)]).publish(&w);
    assert_eq!(
        w.registries
            .listing(&id, &host, Language::English)
            .await
            .unwrap()
            .plugins[0]
            .id,
        CODEX
    );
}

#[tokio::test]
async fn a_channel_release_is_installed_only_after_someone_reviewed_it() {
    let w = world(Vec::new());
    Draft::good().publish(&w);
    let id = w.registries.add(&source(&w)).unwrap().id;
    let host = FakeHost::default();
    let wanted = request(GREETER, "1.0.0", &["storage"]);
    let consent = |how| Consent { allow: true, how };
    let attempts = [
        (PluginChangeHow::Automatic, None, "update_not_automatic"),
        (PluginChangeHow::Owner, None, "plugin_release_changed"),
        (PluginChangeHow::Owner, Some("wrong"), "plugin_release_changed"),
    ];
    for (how, receipt, code) in attempts {
        let result = w
            .registries
            .install_with(&id, &wanted, &host, consent(how), receipt)
            .await;
        assert_eq!(refused(result).0, code);
    }
    Draft::good()
        .offering(|offer| offer.signing = Signing::Foreign)
        .publish(&w);
    let result = w.registries.install(&id, &wanted, &host).await;
    assert!(matches!(result, Err(Error::Refused(failure)) if failure.code == "package_unsigned"));
    assert!(host.installs.lock().unwrap().is_empty(), "nothing was installed");
}
