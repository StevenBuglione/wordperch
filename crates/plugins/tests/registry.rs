#![expect(
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    reason = "tests fail by panicking"
)]

#[path = "registry/channel.rs"]
mod channel;
#[path = "registry/history.rs"]
mod history;
#[path = "registry/install.rs"]
mod install;
#[path = "registry/policy.rs"]
mod policy;
#[path = "registry/private.rs"]
mod private;
#[path = "registry/programs.rs"]
mod programs;
#[path = "registry/recovery.rs"]
mod recovery;
#[path = "registry/signed.rs"]
mod signed;

use std::sync::{Arc, Mutex};
use wordperch_core::language::Language;

use serde_json::json;
use tempfile::TempDir;
use wordperch_plugins::registry::wire::{InstallRequest, RegistryInput};
use wordperch_plugins::registry::{
    Consent, Error, Failure, Host, Installed, ListingFields, PackageManifest, Registries,
};
use wordperch_store::{Connection, DATABASE_FILE, Store, migrations};
use wordperch_testkit::registry::{Entry, Registry, Signing};

const NOW: i64 = 1_766_000_000;
const ANN: &str = "5eef3000-0000-4000-8000-000000000001";
const BOB: &str = "5eef3000-0000-4000-8000-000000000002";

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
            id: value
                .get("id")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default()
                .into(),
            version: value
                .get("version")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default()
                .into(),
            permissions: serde_json::from_value(value.get("permissions").cloned().unwrap_or_default())
                .unwrap_or_default(),
        })
    }

    fn install(
        &self,
        package: Vec<u8>,
        permissions: Vec<String>,
        _reviewed: bool,
        _: Consent,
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
    dir: TempDir,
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
            channel: None,
            access: None,
            label: "Stand-in".into(),
            url: stand_in.address(),
            public_keys: vec![stand_in.public_key()],
        })
        .unwrap()
        .id;
    World {
        dir,
        store,
        registries,
        stand_in,
        id,
    }
}

fn refused<T: std::fmt::Debug>(result: Result<T, Error>) -> (&'static str, u16, String) {
    let failure = match result {
        Err(Error::Refused(failure)) => Ok(failure),
        other => Err(other),
    }
    .expect("expected a refusal");
    (failure.code, failure.status, failure.detail)
}

fn request(id: &str, version: &str, permissions: &[&str]) -> InstallRequest {
    InstallRequest {
        plugin: id.into(),
        version: version.into(),
        permissions: permissions.iter().map(|p| (*p).to_owned()).collect(),
    }
}

const KEY: &str = include_str!("../../../tests/fixtures/plugins/cosign/cosign.pub");
const KEY_ID: &str = "45fd1a91b53601f6";
const ADDRESS: &str = "ghcr.io/example/plugins";

fn input(label: &str, url: &str, keys: &[&str]) -> RegistryInput {
    RegistryInput {
        channel: None,
        access: None,
        label: label.into(),
        url: url.into(),
        public_keys: keys.iter().map(|k| (*k).to_owned()).collect(),
    }
}

#[test]
fn a_registry_is_checked_before_it_is_added() {
    let dir = tempfile::tempdir().unwrap();
    let registries = Registries::new(database(&dir)).unwrap().with_clock(|| NOW);
    let (key, url) = (KEY, ADDRESS);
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
            input("R", "https://registry.example.org/index.json", &[key]),
            "invalid_registry",
            "Enter the registry's address, such as ghcr.io/example/plugins.",
        ),
        (
            input("R", "example/plugins", &[key]),
            "invalid_registry",
            "Enter the registry's address, such as ghcr.io/example/plugins.",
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
            "Paste the publisher's cosign public key, a P-256 key in PEM.",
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
}

#[test]
fn registries_are_added_listed_and_removed() {
    let dir = tempfile::tempdir().unwrap();
    let registries = Registries::new(database(&dir)).unwrap().with_clock(|| NOW);
    let (key, url) = (KEY, ADDRESS);
    let added = registries
        .add(&input(" Fixture Registry ", url, &[key, &format!(" {key}\n")]))
        .unwrap();
    assert_eq!(added.label, "Fixture Registry");
    assert_eq!(added.id.len(), 12);
    assert_eq!(
        serde_json::to_value(&added.keys).unwrap(),
        json!([{"id": KEY_ID, "addedAt": NOW}])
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
            r#"{{"registries":[{{"id":"{}","label":"Fixture Registry","url":"{url}","keys":[{{"id":"{KEY_ID}","addedAt":{NOW}}}],"addedAt":{NOW}}}],"defaultKeys":0}}"#,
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
    let mut old = entry("fixture.old", "1.0.0", &[]);
    old.api = ("1.0".into(), Some("1.9".into()));
    let mut nameless = entry("Fixture.Bad", "1.0.0", &[]);
    nameless.publisher = " ".into();
    let w = world(vec![entry("fixture.greeter", "1.0.0", &["storage"]), old, nameless]);
    let listing = w
        .registries
        .listing(&w.id, &FakeHost::default(), Language::English)
        .await
        .unwrap();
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
    assert_eq!(
        verdicts,
        [
            ("fixture.greeter", "install", true, true, None),
            (
                "fixture.old",
                "unavailable",
                true,
                false,
                Some("Made for plugin API 1.0 to 1.9; this server has 2.10.")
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
    let other = w
        .registries
        .listing("nope", &FakeHost::default(), Language::English)
        .await;
    assert_eq!(
        refused(other),
        ("registry_not_found", 404, "That registry isn't added.".into())
    );
}

#[tokio::test]
async fn an_unreadable_or_oversized_catalog_is_refused() {
    let w = world(Vec::new());
    let host = FakeHost::default();
    let listed = json!({
        "id": "a", "name": "a", "version": "1.0.0", "pluginApi": {"min": "2.0"},
        "package": {"repository": "x", "digest": "0", "size": 1},
    });
    let cases = [
        (b"not json".to_vec(), "The registry's catalog isn't readable."),
        (
            json!({"plugins": vec![listed; 501]}).to_string().into_bytes(),
            "The registry lists more than 500 packages.",
        ),
    ];
    for (raw, detail) in cases {
        w.stand_in.set_catalog(Some(raw));
        assert_eq!(
            refused(w.registries.listing(&w.id, &host, Language::English).await),
            ("invalid_registry_index", 502, detail.into())
        );
    }
    w.stand_in.set_catalog(Some(vec![b' '; 1024 * 1024 + 1]));
    let too_large = (
        "registry_too_large",
        502,
        "The registry sent more than it listed.".into(),
    );
    assert_eq!(
        refused(w.registries.listing(&w.id, &host, Language::English).await),
        too_large
    );
}

#[tokio::test]
async fn a_catalog_needs_a_signature_from_a_trusted_key() {
    let w = world(vec![entry("fixture.greeter", "1.0.0", &[])]);
    let host = FakeHost::default();
    for signing in [Signing::Unsigned, Signing::Foreign, Signing::Flipped, Signing::Another] {
        w.stand_in.sign_catalog(signing);
        let unsigned = (
            "registry_unsigned",
            422,
            "The registry's catalog isn't signed by a key you trust for it.".to_owned(),
        );
        assert_eq!(
            refused(w.registries.listing(&w.id, &host, Language::English).await),
            unsigned,
            "{signing:?}"
        );
        let wanted = request("fixture.greeter", "1.0.0", &[]);
        let install = w.registries.install(&w.id, &wanted, &host).await;
        assert_eq!(refused(install), unsigned, "{signing:?}");
    }
    assert!(host.plugins().is_empty(), "nothing was installed");
}

#[tokio::test]
async fn a_registry_that_hands_out_anonymous_tokens_is_read() {
    let w = world(vec![entry("fixture.greeter", "1.0.0", &[])]);
    w.stand_in.require_token();
    let host = FakeHost::default();
    let listing = w.registries.listing(&w.id, &host, Language::English).await.unwrap();
    assert_eq!(listing.plugins.len(), 1);
    assert!(w.stand_in.requests().contains(&"GET /token".to_owned()));
}

#[tokio::test]
async fn a_registry_added_before_oci_says_what_to_do() {
    let w = world(Vec::new());
    w.store
        .write(|db| {
            db.execute(
                "UPDATE plugin_registry SET url='https://registry.example.org/index.json'",
                [],
            )
            .map_err(wordperch_store::StoreError::from)
        })
        .unwrap();
    assert_eq!(w.registries.registries().unwrap().registries.len(), 1, "still listed");
    let old = w
        .registries
        .listing(&w.id, &FakeHost::default(), Language::English)
        .await;
    assert_eq!(
        refused(old),
        (
            "invalid_registry",
            422,
            "This registry's address isn't an OCI registry. Remove it and add its new address.".into()
        )
    );
}
