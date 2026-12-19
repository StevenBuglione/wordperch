#![expect(clippy::expect_used, clippy::unwrap_used, reason = "tests fail by panicking")]

#[path = "registry/install.rs"]
mod install;

use std::sync::{Arc, Mutex};

use serde_json::json;
use sha2::{Digest, Sha256};
use tempfile::TempDir;
use wordperch_plugins::registry::wire::{InstallRequest, RegistryInput};
use wordperch_plugins::registry::{Error, Failure, Host, Installed, ListingFields, PackageManifest, Registries};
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

const KEY: &str = "11qYAYKxCrfVS/7TyWQHOg7hcvPapiMlrwIaaPcHURo=";
const INDEX: &str = "https://registry.example.org/index.json";

fn input(label: &str, url: &str, keys: &[&str]) -> RegistryInput {
    RegistryInput {
        label: label.into(),
        url: url.into(),
        public_keys: keys.iter().map(|k| (*k).to_owned()).collect(),
    }
}

#[test]
fn a_registry_is_checked_before_it_is_added() {
    let dir = tempfile::tempdir().unwrap();
    let registries = Registries::new(database(&dir)).unwrap().with_clock(|| NOW);
    let (key, url) = (KEY, INDEX);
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
}

#[test]
fn registries_are_added_listed_and_removed() {
    let dir = tempfile::tempdir().unwrap();
    let registries = Registries::new(database(&dir)).unwrap().with_clock(|| NOW);
    let (key, url) = (KEY, INDEX);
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
