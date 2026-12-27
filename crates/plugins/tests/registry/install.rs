use wordperch_core::language::Language;
use wordperch_plugins::registry::{Host, Installed};
use wordperch_testkit::registry::{Entry, Serving, Signing};

use super::{ANN, BOB, FakeHost, NOW, entry, package, refused, request, world};

#[tokio::test]
async fn an_install_checks_everything_then_records_where_it_came_from() {
    let w = world(vec![entry(
        "fixture.greeter",
        "1.0.0",
        &["storage", "network:api.example.org", "library:read"],
    )]);
    let host = FakeHost::default();
    let wanted = request(
        "fixture.greeter",
        "1.0.0",
        &["library:read", "storage", "network:api.example.org"],
    );
    let installed = w.registries.install(&w.id, &wanted, &host).await.unwrap();
    assert_eq!(installed.version, "1.0.0");
    assert_eq!(
        *host.installs.lock().unwrap(),
        [(
            "fixture.greeter".to_owned(),
            vec![
                "storage".into(),
                "network:api.example.org".into(),
                "library:read".into()
            ]
        )]
    );
    let package = entry(
        "fixture.greeter",
        "1.0.0",
        &["storage", "network:api.example.org", "library:read"],
    );
    let row: (String, String, String, String, String, String, String, i64, String) = w
        .store
        .read(|db| {
            db.query_row(
                "SELECT registry_id, registry_url, version, sha256, key_id, publisher, permissions_json, approved_at, manifest_digest FROM plugin_registry_install WHERE plugin_id='fixture.greeter'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?)),
            )
            .map_err(wordperch_store::StoreError::from)
        })
        .unwrap();
    assert_eq!(
        row,
        (
            w.id.clone(),
            w.stand_in.address(),
            "1.0.0".into(),
            package.sha256(),
            w.stand_in.key_id(),
            "Fixture Co".into(),
            r#"["library:read","network:api.example.org","storage"]"#.into(),
            NOW,
            package.digest()
        )
    );
    let again = w.registries.install(&w.id, &wanted, &host).await;
    assert_eq!(
        refused(again),
        ("plugin_installed", 409, "That version is already installed.".into())
    );
    let listing = w.registries.listing(&w.id, &host, Language::English).await.unwrap();
    assert_eq!(
        (
            listing.plugins[0].action.as_str(),
            listing.plugins[0].installed.as_deref()
        ),
        ("installed", Some("1.0.0"))
    );
}

#[tokio::test]
async fn a_package_that_differs_from_its_listing_is_never_installed() {
    let mut tampered = entry("fixture.tampered", "1.0.0", &[]);
    tampered.serving = Serving::Tampered;
    let mut mislabelled = entry("fixture.mislabelled", "1.0.0", &[]);
    mislabelled.serving = Serving::Mislabelled;
    let mut missing = entry("fixture.missing", "1.0.0", &[]);
    missing.serving = Serving::Missing;
    let mut short = entry("fixture.short", "1.0.0", &[]);
    short.size = Some(3);
    let liar = Entry::new("fixture.liar", "1.0.0", package("fixture.liar", "9.9.9", &[]));
    let garbage = Entry::new("fixture.garbage", "1.0.0", b"\0asm not json".to_vec());
    let w = world(vec![
        tampered,
        mislabelled,
        missing,
        short,
        liar,
        garbage,
        entry("fixture.greeter", "1.0.0", &["storage"]),
    ]);
    let host = FakeHost::default();
    let cases = [
        (
            "fixture.tampered",
            (
                "package_tampered",
                422,
                "The download doesn't match the digest the registry signed. Nothing was installed.",
            ),
        ),
        (
            "fixture.mislabelled",
            (
                "invalid_plugin",
                422,
                "The package isn't a WebAssembly component in the OCI format. Nothing was installed.",
            ),
        ),
        (
            "fixture.missing",
            ("registry_unreachable", 502, "The registry answered 404."),
        ),
        (
            "fixture.short",
            ("registry_too_large", 502, "The registry sent more than it listed."),
        ),
        (
            "fixture.liar",
            (
                "package_mismatch",
                422,
                "The package says something different from its listing. Nothing was installed.",
            ),
        ),
        ("fixture.garbage", ("invalid_plugin", 422, "Not a plugin: no manifest")),
    ];
    for (id, (code, status, detail)) in cases {
        let result = w.registries.install(&w.id, &request(id, "1.0.0", &[]), &host).await;
        assert_eq!(refused(result), (code, status, detail.to_owned()), "{id}");
    }
    let changed = w
        .registries
        .install(&w.id, &request("fixture.greeter", "1.0.0", &[]), &host)
        .await;
    let review = "The plugin now asks for different permissions. Review them again.";
    assert_eq!(refused(changed), ("permissions_changed", 409, review.into()));
    let gone = w
        .registries
        .install(&w.id, &request("fixture.greeter", "2.0.0", &["storage"]), &host)
        .await;
    assert_eq!(
        refused(gone),
        (
            "registry_plugin_not_found",
            404,
            "The registry no longer lists that version.".into()
        )
    );
    assert!(host.plugins().is_empty(), "nothing was installed");
}

#[tokio::test]
async fn a_package_needs_its_own_signature_from_a_trusted_key() {
    let host = FakeHost::default();
    for signing in [Signing::Unsigned, Signing::Foreign, Signing::Flipped, Signing::Another] {
        let mut package = entry("fixture.greeter", "1.0.0", &[]);
        package.signing = signing;
        let blob = package.sha256();
        let w = world(vec![package]);
        let result = w
            .registries
            .install(&w.id, &request("fixture.greeter", "1.0.0", &[]), &host)
            .await;
        assert_eq!(
            refused(result),
            (
                "package_unsigned",
                422,
                "The package isn't signed by a key you trust for this registry. Nothing was installed.".into()
            ),
            "{signing:?}"
        );
        assert!(
            !w.stand_in.requests().iter().any(|r| r.contains(&blob)),
            "an unsigned package is never downloaded"
        );
    }
    assert!(host.plugins().is_empty(), "nothing was installed");
}

#[tokio::test]
async fn a_package_kept_in_another_store_installs() {
    let mut moved = entry("fixture.moved", "1.0.0", &[]);
    moved.serving = Serving::Redirect;
    let w = world(vec![moved]);
    let host = FakeHost::default();
    let wanted = request("fixture.moved", "1.0.0", &[]);
    let result = w.registries.install(&w.id, &wanted, &host).await;
    assert_eq!(result.unwrap().version, "1.0.0");
}

#[tokio::test]
async fn updates_go_up_from_the_same_registry_only() {
    let w = world(vec![entry("fixture.greeter", "1.0.0", &["storage"])]);
    let host = FakeHost::default();
    w.registries
        .install(&w.id, &request("fixture.greeter", "1.0.0", &["storage"]), &host)
        .await
        .unwrap();
    w.stand_in.set_entries(vec![
        entry("fixture.greeter", "1.1.0", &["storage", "text:read"]),
        entry("fixture.greeter", "0.9.0", &["storage"]),
        Entry::new(
            "fixture.greeter",
            "1.0.0",
            package("fixture.greeter", "1.0.0", &["storage", "x"]),
        ),
    ]);
    let listing = w.registries.listing(&w.id, &host, Language::English).await.unwrap();
    let verdicts: Vec<_> = listing
        .plugins
        .iter()
        .map(|p| (p.action.as_str(), p.new_permissions.clone(), p.problem.as_deref()))
        .collect();
    assert_eq!(
        verdicts,
        [
            ("update", vec!["text:read".to_owned()], None),
            ("unavailable", vec![], Some("Older than the installed 1.0.0.")),
            (
                "unavailable",
                vec![],
                Some("The registry lists a different package for the installed version.")
            ),
        ]
    );
    let update = request("fixture.greeter", "1.1.0", &["storage", "text:read"]);
    assert_eq!(
        w.registries.install(&w.id, &update, &host).await.unwrap().version,
        "1.1.0"
    );
    let other = world(vec![entry("fixture.greeter", "2.0.0", &[])]);
    let refusal = other
        .registries
        .install(&other.id, &request("fixture.greeter", "2.0.0", &[]), &host)
        .await;
    assert_eq!(
        refused(refusal),
        (
            "plugin_id_taken",
            409,
            "A plugin you installed another way already uses this id.".into()
        )
    );
}

#[tokio::test]
async fn readers_turn_registry_plugins_on_and_the_gate_follows() {
    let direct = Installed {
        id: "fixture.direct".into(),
        name: "Direct".into(),
        version: "1.0.0".into(),
        description: String::new(),
        granted: Vec::new(),
        active: true,
    };
    let w = world(vec![entry("fixture.greeter", "1.0.0", &["storage"])]);
    let host = FakeHost::with(direct);
    assert!(
        w.registries.gate(false, Some(ANN)).unwrap().serves("fixture.greeter"),
        "no registry plugins yet"
    );
    w.registries
        .install(&w.id, &request("fixture.greeter", "1.0.0", &["storage"]), &host)
        .await
        .unwrap();
    let plugins = serde_json::to_string(&w.registries.for_reader(ANN, &host).unwrap()).unwrap();
    assert_eq!(
        plugins,
        r#"{"plugins":[{"id":"fixture.greeter","name":"fixture.greeter","version":"1.0.0","description":"","publisher":"Fixture Co","permissions":["storage"],"on":false}]}"#
    );
    let gate = |owner, reader| w.registries.gate(owner, reader).unwrap();
    assert!(!gate(false, Some(ANN)).serves("fixture.greeter"));
    assert!(gate(false, Some(ANN)).serves("fixture.direct"));
    assert!(gate(true, None).serves("fixture.greeter"));
    assert!(!gate(false, None).serves("fixture.greeter"));
    assert!(w.registries.choose(ANN, "fixture.greeter", true, &host).unwrap().on);
    assert!(
        w.registries.choose(ANN, "fixture.greeter", true, &host).unwrap().on,
        "twice is the same"
    );
    assert!(gate(false, Some(ANN)).serves("fixture.greeter"));
    assert!(
        !gate(false, Some(BOB)).serves("fixture.greeter"),
        "only the reader who turned it on"
    );
    let unknown = w.registries.choose(ANN, "fixture.direct", true, &host);
    assert_eq!(
        refused(unknown),
        ("plugin_not_found", 404, "That plugin isn't available.".into())
    );
    w.registries.uninstalled("fixture.greeter", false).unwrap();
    let kept: i64 = w
        .store
        .read(|db| {
            db.query_row("SELECT count(*) FROM plugin_reader_choice", [], |r| r.get(0))
                .map_err(wordperch_store::StoreError::from)
        })
        .unwrap();
    assert_eq!(kept, 1, "an uninstall keeps readers' choices unless the data goes");
    w.registries.uninstalled("fixture.greeter", true).unwrap();
    let kept: i64 = w
        .store
        .read(|db| {
            db.query_row("SELECT count(*) FROM plugin_reader_choice", [], |r| r.get(0))
                .map_err(wordperch_store::StoreError::from)
        })
        .unwrap();
    assert_eq!(kept, 0);
    assert!(
        gate(false, Some(BOB)).serves("fixture.greeter"),
        "no longer a registry plugin"
    );
}
