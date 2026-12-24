#![expect(clippy::expect_used, reason = "a bench that cannot start fails the test")]

mod common;

use bytes::Bytes;
use common::Lab;
use serde_json::{Value, json};
use wordperch_backup_storage_api::{Failure, Place, Storage, Upload, contract};
use wordperch_plugins::PluginStorage;
use wordperch_plugins_api::host::S3_STORAGE;
use wordperch_testkit::s3::{BUCKET, KEY_ID, REGION, S3, SECRET, Trouble};

const NAME: &str = "wordperch-backups/a/books/b";

fn package(path: &str) -> Vec<u8> {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../plugins");
    std::fs::read(format!("{root}/{path}")).expect("a package")
}

fn place(address: &str) -> Place {
    Place {
        address: address.to_owned(),
        bucket: BUCKET.to_owned(),
        region: REGION.to_owned(),
        key_id: KEY_ID.to_owned(),
        secret: SECRET.to_owned(),
    }
}

struct Bench {
    lab: Lab,
    s3: S3,
    storage: PluginStorage,
}

async fn bench() -> Bench {
    let lab = Lab::new(|_| {});
    lab.stock("s3-storage/s3-storage.wasm").await;
    let s3 = S3::start(&lab.dir.path().join("s3")).await.expect("a storage service");
    let storage = lab
        .host
        .plugin_storage(S3_STORAGE, &place(s3.address()))
        .expect("the S3 plugin");
    Bench { lab, s3, storage }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_s3_plugin_keeps_every_rule() {
    let bench = bench().await;
    contract::every_rule(&bench.storage, 5 * 1024 * 1024).await;
    assert_eq!(bench.s3.uploads(), Vec::<String>::new());
}

async fn keeps_every_rule_on(server: &str) {
    let told = std::env::var("WORDPERCH_TEST_STORAGES").expect("where the servers are");
    let places: Value = serde_json::from_slice(&std::fs::read(told).expect("a file")).expect("JSON");
    let text = |name: &str| {
        let told = places.pointer(&format!("/{server}/{name}"));
        told.and_then(Value::as_str).expect("text").to_owned()
    };
    let place = Place {
        address: text("address"),
        bucket: text("bucket"),
        region: text("region"),
        key_id: text("keyId"),
        secret: text("secret"),
    };
    let lab = Lab::new(|_| {});
    lab.stock("s3-storage/s3-storage.wasm").await;
    let storage = lab.host.plugin_storage(S3_STORAGE, &place).expect("the S3 plugin");
    contract::every_rule(&storage, 5 * 1024 * 1024).await;
}

mod real {
    use super::keeps_every_rule_on;

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    #[ignore = "tests/integration/test_storage_servers.py starts the servers it needs"]
    async fn garage_keeps_every_rule() {
        keeps_every_rule_on("garage").await;
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    #[ignore = "tests/integration/test_storage_servers.py starts the servers it needs"]
    async fn versity_keeps_every_rule() {
        keeps_every_rule_on("versity").await;
    }
}

#[tokio::test]
async fn what_goes_wrong_is_told_apart() {
    let bench = bench().await;
    bench
        .storage
        .store(NAME, Bytes::from_static(b"kept"))
        .await
        .expect("stored");
    for (trouble, expected) in [
        (Trouble::KeyRefused, Failure::KeyRefused),
        (Trouble::Full, Failure::NoSpace),
        (Trouble::Busy, Failure::Busy(None)),
        (Trouble::Broken, Failure::Unreachable),
        (Trouble::Cut, Failure::Unreachable),
    ] {
        bench.s3.suffers(move |_| Some(trouble));
        assert_eq!(
            bench.storage.read(NAME, 0, 4).await,
            Err(expected.clone()),
            "{trouble:?}"
        );
        assert_eq!(bench.storage.list(NAME, None, 4).await, Err(expected), "{trouble:?}");
    }
    let elsewhere = |change: fn(&mut Place)| {
        let mut place = place(bench.s3.address());
        change(&mut place);
        place
    };
    bench.s3.recovers();
    for (place, expected) in [
        (
            elsewhere(|place| place.secret = "another".to_owned()),
            Failure::KeyRefused,
        ),
        (
            elsewhere(|place| place.key_id = "ANOTHER".to_owned()),
            Failure::KeyRefused,
        ),
        (
            elsewhere(|place| place.bucket = "another".to_owned()),
            Failure::Failed("The storage has no bucket of that name.".to_owned()),
        ),
        (
            elsewhere(|place| place.region = "another".to_owned()),
            Failure::Failed("The bucket is in another region. Check the region.".to_owned()),
        ),
        (
            elsewhere(|place| place.address = "http://127.0.0.1:9".to_owned()),
            Failure::Unreachable,
        ),
    ] {
        let storage = bench
            .lab
            .host
            .plugin_storage(S3_STORAGE, &place)
            .expect("the S3 plugin");
        assert_eq!(storage.read(NAME, 0, 4).await, Err(expected.clone()));
        assert_eq!(storage.delete(NAME).await, Err(expected));
    }
    let wrong = elsewhere(|place| place.address = "ftp://example.com".to_owned());
    assert!(matches!(
        bench.lab.host.plugin_storage(S3_STORAGE, &wrong),
        Err(Failure::Failed(_))
    ));
}

#[tokio::test]
async fn nothing_secret_is_logged_or_printed() {
    let bench = bench().await;
    bench.s3.suffers(|_| Some(Trouble::KeyRefused));
    drop(bench.storage.store(NAME, Bytes::from_static(b"x")).await);
    let printed = format!("{:?} {:?} {:?}", bench.storage, place("x"), bench.lab.logged());
    assert!(!printed.contains(SECRET) && !printed.contains(KEY_ID), "{printed}");
}

#[tokio::test]
async fn a_plugin_made_with_the_kit_is_installed_like_any_other() {
    let lab = Lab::new(|_| {});
    let own = |lab: &Lab| lab.host.plugin_storage("hello-storage", &place("http://127.0.0.1:9"));
    assert!(own(&lab).is_err());
    let hello = package("samples/hello-storage/hello-storage.wasm");
    let info = lab.host.install(hello.into()).await.expect("installed");
    assert!(own(&lab).is_err(), "the owner hasn't approved it");
    let asked = ["network:service".to_owned()];
    lab.host.approve(&info.id, &asked).await.expect("approved");
    let storage = own(&lab).expect("approved");
    assert_eq!(storage.begin(NAME).await, Err(Failure::Unreachable));
    let missing = Upload {
        name: "holiday/photo.jpg".to_owned(),
        id: "1".to_owned(),
    };
    assert!(matches!(storage.give_up(&missing).await, Err(Failure::Failed(_))));
}

#[tokio::test]
async fn a_storage_plugin_that_asks_for_more_is_refused() {
    let lab = Lab::new(|_| {});
    let sample = package("samples/hello-storage/hello-storage.wasm");
    let manifest: Value = serde_json::from_slice(&package("samples/hello-storage/plugin.json")).expect("a manifest");
    for (field, value) in [
        ("permissions", json!(["network:service", "library:read"])),
        ("permissions", json!(["network:service", "network:elsewhere.example"])),
        ("settings", json!([{"key": "secret", "label": "Secret"}])),
    ] {
        let mut changed = manifest.clone();
        changed[field] = value;
        let changed = wordperch_plugins::package::with_manifest(&sample, &changed.to_string());
        let refused = lab.host.install(changed.into()).await.expect_err("refused").to_string();
        assert!(refused.contains("a storage plugin asks for"), "{field}: {refused}");
    }
    let mut changed: Value = serde_json::from_slice(&package("samples/hello-music/plugin.json")).expect("a manifest");
    for field in ["provides", "backupStorage", "apiMinor"] {
        changed[field] = manifest[field].clone();
    }
    for field in ["music", "service"] {
        changed.as_object_mut().expect("an object").remove(field);
    }
    let music = package("samples/hello-music/hello-music.wasm");
    let changed = wordperch_plugins::package::with_manifest(&music, &changed.to_string());
    let refused = lab.host.install(changed.into()).await.expect_err("refused").to_string();
    assert!(
        refused.contains("does not export wordperch:plugin/backup-storage@2.0.0"),
        "{refused}"
    );
}

#[test]
fn the_host_tells_a_storage_plugin_only_about_files() {
    let wit = String::from_utf8(package("wit/plugin.wit")).expect("text");
    let part = wit
        .split("\ninterface ")
        .find(|part| part.starts_with("backup-storage "));
    let part = part.and_then(|part| part.split("\n}").next()).expect("the interface");
    let mut told: Vec<&str> = part
        .lines()
        .filter_map(|line| line.split_once(": func(")?.1.split_once(") ->"))
        .flat_map(|(inputs, _)| inputs.split(", "))
        .collect();
    told.sort_unstable();
    told.dedup();
    let expected = [
        "after: option<string>",
        "content: borrow<content>",
        "into: borrow<receiver>",
        "length: u64",
        "limit: u32",
        "name: string",
        "offset: u64",
        "part: u32",
        "prefix: string",
        "receipts: list<string>",
        "upload: string",
    ];
    assert_eq!(
        told, expected,
        "say in backup-storage.md why a plugin needs to be told more"
    );
}
