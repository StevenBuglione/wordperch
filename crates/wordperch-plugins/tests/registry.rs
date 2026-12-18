//! The registries against the loopback stand-in (`wordperch_testkit::registry`), ported from Kotlin's
//! `PluginRegistryTest` where no route is needed (#269, slice 3): adding registries, listings and their refusals,
//! installs and every check before one, readers' choices and the gate, over the same rows Kotlin keeps.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::sync::{Arc, Mutex};

use serde_json::json;
use sha2::{Digest, Sha256};
use tempfile::TempDir;
use wordperch_plugins::registry::wire::{InstallRequest, RegistryInput};
use wordperch_plugins::registry::{Error, Failure, Host, Installed, ListingFields, PackageManifest, Registries};
use wordperch_store::{Connection, DATABASE_FILE, Store, migrations};
use wordperch_testkit::registry::{Entry, Registry, Serving, Signing};

const NOW: i64 = 1_766_000_000;
const ANN: &str = "5eef3000-0000-4000-8000-000000000001";
const BOB: &str = "5eef3000-0000-4000-8000-000000000002";

/// A plugin host stand-in: packages are their manifest as JSON, and installs are kept in memory.
#[derive(Default)]
struct FakeHost {
    plugins: Mutex<Vec<Installed>>,
    installs: Mutex<Vec<(String, Vec<String>)>>,
}

impl FakeHost {
    fn with(plugin: Installed) -> Self {
        let host = Self::default();
        host.plugins.lock().unwrap().push(plugin);
        host
    }
}

impl Host for FakeHost {
    type Info = Installed;

    fn plugins(&self) -> Vec<Installed> {
        self.plugins.lock().unwrap().clone()
    }

    fn listing_problems(&self, listing: &ListingFields<'_>) -> Vec<String> {
        let id_ok = !listing.id.is_empty()
            && listing
                .id
                .split('.')
                .all(|w| !w.is_empty() && w.bytes().all(|b| b.is_ascii_lowercase()));
        if id_ok {
            Vec::new()
        } else {
            vec!["id must be lowercase words separated by dots or dashes".into()]
        }
    }

    fn manifest(&self, package: &[u8]) -> Result<PackageManifest, String> {
        let value: serde_json::Value =
            serde_json::from_slice(package).map_err(|_| "Not a plugin: no manifest".to_owned())?;
        Ok(PackageManifest {
            id: value["id"].as_str().unwrap_or_default().into(),
            version: value["version"].as_str().unwrap_or_default().into(),
            permissions: serde_json::from_value(value["permissions"].clone()).unwrap_or_default(),
        })
    }

    fn install(
        &self,
        package: Vec<u8>,
        permissions: Vec<String>,
    ) -> impl Future<Output = Result<Installed, Failure>> + Send {
        std::future::ready(self.install_now(&package, permissions))
    }
}

impl FakeHost {
    fn install_now(&self, package: &[u8], permissions: Vec<String>) -> Result<Installed, Failure> {
        let manifest = self
            .manifest(package)
            .map_err(|detail| Failure::new("invalid_plugin", 422, &detail))?;
        let installed = Installed {
            name: manifest.id.clone(),
            id: manifest.id,
            version: manifest.version,
            description: String::new(),
            granted: permissions.clone(),
            active: true,
            sha256: Some(wordperch_crypto::tokens::to_hex(&Sha256::digest(package))),
        };
        self.installs.lock().unwrap().push((installed.id.clone(), permissions));
        let mut plugins = self.plugins.lock().unwrap();
        plugins.retain(|p| p.id != installed.id);
        plugins.push(installed.clone());
        Ok(installed)
    }
}

fn package(id: &str, version: &str, permissions: &[&str]) -> Vec<u8> {
    json!({"id": id, "version": version, "permissions": permissions})
        .to_string()
        .into_bytes()
}

fn entry(id: &str, version: &str, permissions: &[&str]) -> Entry {
    let mut entry = Entry::new(id, version, package(id, version, permissions));
    entry.permissions = permissions.iter().map(|p| (*p).to_owned()).collect();
    entry
}

/// A database with every migration Kotlin runs, and two readers.
fn database(dir: &TempDir) -> Arc<Store> {
    let path = dir.path().join(DATABASE_FILE);
    let db = Connection::open(&path).unwrap();
    db.execute_batch(
        "CREATE TABLE flyway_schema_history(installed_rank INT PRIMARY KEY, version TEXT, success BOOLEAN NOT NULL);",
    )
    .unwrap();
    for migration in migrations() {
        if migration.transactional {
            db.execute_batch(&format!("BEGIN;\n{}\nCOMMIT;", migration.sql))
                .unwrap();
        } else {
            db.execute_batch(migration.sql).unwrap();
        }
    }
    db.execute_batch(&format!(
        "INSERT INTO library_connection(id, generation, base_url) VALUES('5eef3000-c', 1, 'http://kavita.test');
         INSERT INTO library_reader(id, connection_id, upstream_id, name, key_ciphertext, active) VALUES('{ANN}','5eef3000-c',1,'Ann',x'01',1);
         INSERT INTO library_reader(id, connection_id, upstream_id, name, key_ciphertext, active) VALUES('{BOB}','5eef3000-c',2,'Bob',x'01',1);"
    ))
    .unwrap();
    drop(db);
    Arc::new(Store::open(&path).unwrap())
}

struct World {
    _dir: TempDir,
    store: Arc<Store>,
    registries: Registries,
    stand_in: Registry,
    id: String,
}

fn world(entries: Vec<Entry>) -> World {
    let dir = tempfile::tempdir().unwrap();
    let store = database(&dir);
    let registries = Registries::new(Arc::clone(&store))
        .unwrap()
        .with_clock(|| NOW)
        .allowing_loopback_http_for_tests();
    let stand_in = Registry::start(entries).unwrap();
    let id = registries
        .add(&RegistryInput {
            label: "Stand-in".into(),
            url: stand_in.index_url(),
            public_keys: vec![stand_in.public_key()],
        })
        .unwrap()
        .id;
    World {
        _dir: dir,
        store,
        registries,
        stand_in,
        id,
    }
}

fn refused<T: std::fmt::Debug>(result: Result<T, Error>) -> (&'static str, u16, String) {
    match result {
        Err(Error::Refused(failure)) => (failure.code, failure.status, failure.detail),
        other => panic!("expected a refusal, got {other:?}"),
    }
}

fn request(id: &str, version: &str, permissions: &[&str]) -> InstallRequest {
    InstallRequest {
        plugin: id.into(),
        version: version.into(),
        permissions: permissions.iter().map(|p| (*p).to_owned()).collect(),
    }
}

#[test]
fn registries_are_added_listed_and_removed_with_kotlins_checks() {
    let dir = tempfile::tempdir().unwrap();
    let registries = Registries::new(database(&dir)).unwrap().with_clock(|| NOW);
    let key = "11qYAYKxCrfVS/7TyWQHOg7hcvPapiMlrwIaaPcHURo=";
    let input = |label: &str, url: &str, keys: &[&str]| RegistryInput {
        label: label.into(),
        url: url.into(),
        public_keys: keys.iter().map(|k| (*k).to_owned()).collect(),
    };
    let url = "https://registry.example.org/index.json";
    let refusals = [
        (
            input("  ", url, &[key]),
            "invalid_registry",
            "Name the registry in 1 to 60 characters.",
        ),
        (
            input(&"x".repeat(61), url, &[key]),
            "invalid_registry",
            "Name the registry in 1 to 60 characters.",
        ),
        (
            input("Bell\u{7}", url, &[key]),
            "invalid_registry",
            "Name the registry in 1 to 60 characters.",
        ),
        (
            input("R", "http://127.0.0.1:9/index.json", &[key]),
            "invalid_registry",
            "The index address must start with https://.",
        ),
        (
            input("R", "https://u:p@registry.example.org/", &[key]),
            "invalid_registry",
            "The index address must start with https://.",
        ),
        (input("R", url, &[]), "invalid_registry", "Add one to five public keys."),
        (
            input("R", url, &[key; 6]),
            "invalid_registry",
            "Add one to five public keys.",
        ),
        (
            input("R", url, &["AAAA"]),
            "invalid_registry_key",
            "A public key is 32 bytes of ed25519, in base64.",
        ),
    ];
    for (input, code, detail) in refusals {
        assert_eq!(
            refused(registries.add(&input)),
            (code, 422, detail.to_owned()),
            "{}",
            input.label
        );
    }
    let added = registries
        .add(&input(" Fixture Registry ", url, &[key, &format!(" {key}\n")]))
        .unwrap();
    assert_eq!(added.label, "Fixture Registry");
    assert_eq!(added.id.len(), 12);
    assert_eq!(
        serde_json::to_value(&added.keys).unwrap(),
        json!([{"id": "21fe31dfa154a261", "addedAt": NOW}])
    );
    let again = registries.add(&input("Again", url, &[key]));
    assert_eq!(
        refused(again),
        ("registry_exists", 409, "That registry is already added.".into())
    );
    let list = serde_json::to_string(&registries.registries().unwrap()).unwrap();
    assert_eq!(
        list,
        format!(
            r#"{{"registries":[{{"id":"{}","label":"Fixture Registry","url":"{url}","keys":[{{"id":"21fe31dfa154a261","addedAt":{NOW}}}],"addedAt":{NOW}}}],"defaultKeys":0}}"#,
            added.id
        )
    );
    assert!(registries.remove(&added.id).unwrap());
    assert!(!registries.remove(&added.id).unwrap());
    assert_eq!(
        serde_json::to_string(&registries.registries().unwrap()).unwrap(),
        r#"{"registries":[],"defaultKeys":0}"#
    );
}

#[tokio::test]
async fn a_listing_says_what_may_be_installed_and_why_not() {
    let mut unsigned = entry("fixture.unsigned", "1.0.0", &[]);
    unsigned.signing = Signing::Unsigned;
    let mut foreign = entry("fixture.foreign", "1.0.0", &[]);
    foreign.signing = Signing::Foreign;
    let mut flipped = entry("fixture.flipped", "1.0.0", &[]);
    flipped.signing = Signing::Flipped;
    let mut old = entry("fixture.old", "1.0.0", &[]);
    old.api = ("1.0".into(), Some("1.9".into()));
    let mut nameless = entry("Fixture.Bad", "1.0.0", &[]);
    nameless.publisher = " ".into();
    let w = world(vec![
        entry("fixture.greeter", "1.0.0", &["storage"]),
        unsigned,
        foreign,
        flipped,
        old,
        nameless,
    ]);
    let listing = w.registries.listing(&w.id, &FakeHost::default()).await.unwrap();
    assert_eq!(listing.name.as_deref(), Some("Stand-in Registry"));
    let verdicts: Vec<_> = listing
        .plugins
        .iter()
        .map(|p| {
            (
                p.id.as_str(),
                p.action.as_str(),
                p.signed_by.is_some(),
                p.compatible,
                p.problem.as_deref(),
            )
        })
        .collect();
    let unsigned = Some("Not signed by a key you trust for this registry.");
    assert_eq!(
        verdicts,
        [
            ("fixture.greeter", "install", true, true, None),
            ("fixture.unsigned", "unavailable", false, true, unsigned),
            ("fixture.foreign", "unavailable", false, true, unsigned),
            ("fixture.flipped", "unavailable", false, true, unsigned),
            (
                "fixture.old",
                "unavailable",
                true,
                false,
                Some("Made for plugin API 1.0 to 1.9; this server has 2.0.")
            ),
            (
                "Fixture.Bad",
                "unavailable",
                true,
                true,
                Some("The listing is incomplete: id must be lowercase words separated by dots or dashes.")
            ),
        ]
    );
    assert_eq!(
        listing.plugins[0].signed_by.as_deref(),
        Some(w.stand_in.key_id().as_str())
    );
    let other = w.registries.listing("nope", &FakeHost::default()).await;
    assert_eq!(
        refused(other),
        ("registry_not_found", 404, "That registry isn't added.".into())
    );
}

#[tokio::test]
async fn an_unreadable_or_oversized_index_is_refused() {
    let w = world(Vec::new());
    let host = FakeHost::default();
    let cases: [(Vec<u8>, &str); 3] = [
        (b"not json".to_vec(), "The registry's index isn't readable."),
        (br#"{"format":"wordperch-registry-2","plugins":[]}"#.to_vec(), "The registry's index is in a format this server doesn't know."),
        (
            json!({"format": "wordperch-registry-1", "plugins": vec![json!({"id":"a","name":"a","version":"1.0.0","pluginApi":{"min":"2.0"},"package":{"url":"x","sha256":"0","size":1}}); 501]})
                .to_string()
                .into_bytes(),
            "The registry lists more than 500 packages.",
        ),
    ];
    for (raw, detail) in cases {
        w.stand_in.set_index(Some(raw));
        assert_eq!(
            refused(w.registries.listing(&w.id, &host).await),
            ("invalid_registry_index", 502, detail.into())
        );
    }
    w.stand_in.set_index(Some(vec![b' '; 1024 * 1024 + 1]));
    let too_large = (
        "registry_too_large",
        502,
        "The registry sent more than it listed.".into(),
    );
    assert_eq!(refused(w.registries.listing(&w.id, &host).await), too_large);
}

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
    let row: (String, String, String, String, String, String, String, i64) = w
        .store
        .read(|db| {
            db.query_row(
                "SELECT registry_id, registry_url, version, sha256, key_id, publisher, permissions_json, approved_at FROM plugin_registry_install WHERE plugin_id='fixture.greeter'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?)),
            )
            .map_err(wordperch_store::StoreError::from)
        })
        .unwrap();
    let digest = installed.sha256.clone().unwrap();
    assert_eq!(
        row,
        (
            w.id.clone(),
            w.stand_in.index_url(),
            "1.0.0".into(),
            digest,
            w.stand_in.key_id(),
            "Fixture Co".into(),
            r#"["library:read","network:api.example.org","storage"]"#.into(),
            NOW
        )
    );
    let again = w.registries.install(&w.id, &wanted, &host).await;
    assert_eq!(
        refused(again),
        ("plugin_installed", 409, "That version is already installed.".into())
    );
    let listing = w.registries.listing(&w.id, &host).await.unwrap();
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
    let mut moved = entry("fixture.moved", "1.0.0", &[]);
    moved.serving = Serving::Redirect;
    let mut missing = entry("fixture.missing", "1.0.0", &[]);
    missing.serving = Serving::Missing;
    let mut short = entry("fixture.short", "1.0.0", &[]);
    short.size = Some(3);
    let liar = Entry::new("fixture.liar", "1.0.0", package("fixture.liar", "9.9.9", &[]));
    let garbage = Entry::new("fixture.garbage", "1.0.0", b"\0asm not json".to_vec());
    let w = world(vec![
        tampered,
        moved,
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
            "fixture.moved",
            ("registry_unreachable", 502, "The registry answered 302."),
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
    assert!(
        !w.stand_in.requests().iter().any(|r| r.contains("/exact/")),
        "redirects are not followed"
    );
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
    let listing = w.registries.listing(&w.id, &host).await.unwrap();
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
    // The same id from another registry, or installed another way, is never replaced.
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
        sha256: None,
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
