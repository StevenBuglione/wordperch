#[path = "added.rs"]
mod added;
#[path = "covers.rs"]
mod covers;
#[path = "private_since.rs"]
mod private_since;
#[path = "rehearsal.rs"]
mod rehearsal;

use std::collections::BTreeMap;

use wordperch_crypto::tink::read_key;
use wordperch_crypto::tokens::to_hex;
use wordperch_store::{Migrator, migrations};
use wordperch_testkit::s3::{BUCKET, KEY_ID, REGION, S3, SECRET};

use super::*;
use crate::readers::Rows;
use crate::restored;

type Facts = BTreeMap<&'static str, Rows>;

const SEALED_AS: &[u8] = b"synthetic";
const PASSWORD: &str = "The sun sets at the airport.";

pub(super) struct Bucket {
    pub(super) s3: S3,
    _folder: tempfile::TempDir,
    _runtime: tokio::runtime::Runtime,
}

impl Bucket {
    pub(super) fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap();
        Self {
            s3: runtime.block_on(S3::start(folder.path())).unwrap(),
            _folder: folder,
            _runtime: runtime,
        }
    }

    pub(super) fn details(&self) -> Value {
        json!({
            "address": self.s3.address(), "bucket": BUCKET, "region": REGION, "keyId": KEY_ID, "secret": SECRET,
        })
    }
}

impl Server {
    pub(super) fn told(&self, method: &str, path: &str, body: &Value) -> Reply {
        self.ask(
            method,
            &format!("admin/backup-storage{path}"),
            Some(&self.owner),
            Some(body),
        )
    }

    pub(super) fn refuses(&self, method: &str, path: &str, body: &Value) -> String {
        let reply = self.told(method, path, body);
        assert!((400..500).contains(&reply.status), "{} {}", reply.status, reply.body);
        reply.body["code"].as_str().unwrap().to_owned()
    }

    pub(super) fn storage(&self) -> Value {
        self.as_owner("GET", "admin/backups").body["storage"].clone()
    }

    pub(super) fn copies_to(&self, storage: &Value) -> String {
        let saved = self.told("PUT", "", storage);
        assert_eq!(saved.status, 200, "{}", saved.body);
        let key = saved.body["recoveryKey"].as_str().unwrap().to_owned();
        self.confirms(&key);
        key
    }

    pub(super) fn confirms(&self, key: &str) {
        let end = key.get(key.len() - 4..).unwrap();
        let confirmed = self.told("POST", "/confirm", &json!({"end": end}));
        assert_eq!(confirmed.status, 200, "{}", confirmed.body);
        assert_eq!(confirmed.body["storage"]["on"], true);
    }

    pub(super) fn until_copied(&self, number: i64) -> Value {
        self.until("a copy is sent", || {
            let storage = self.storage();
            storage["last"]["number"].as_i64() >= Some(number) && storage["sending"].is_null()
        });
        self.storage()
    }

    pub(super) fn fetched(&self) -> Value {
        let mut left = Value::Null;
        self.until("the copy is fetched", || {
            self.try_ask("GET", "admin/backups", Some(&self.owner), None)
                .is_some_and(|reply| {
                    left = reply.body["fetching"].clone();
                    reply.status == 200 && (left.is_null() || !left["reason"].is_null())
                })
        });
        left
    }

    fn facts(&self) -> Facts {
        let db = Connection::open(self.state().join(DATABASE_FILE)).unwrap();
        db.busy_timeout(PATIENCE).unwrap();
        let mut facts = readers::read(&db, u64::MAX);
        forget_the_last_folder_scan(&mut facts);
        facts
    }
}

fn forget_the_last_folder_scan(facts: &mut BTreeMap<&'static str, Rows>) {
    for row in facts.get_mut("folder libraries").unwrap() {
        let [_, directory, writable, device, scanned_at, failure] = row.as_mut_slice() else {
            panic!("a folder library has six columns");
        };
        assert!([directory, writable, device].iter().all(|kept| kept.is_some()));
        (*scanned_at, *failure) = (None, None);
    }
}

#[test]
fn only_the_last_scan_of_a_folder_library_is_left_out_of_the_comparison() {
    let library = |directory: &str, scanned: Option<&str>, failure: Option<&str>| {
        let kept = ["native", directory, "1", "7"].map(|value| Some(value.to_owned()));
        let scan = [scanned, failure].map(|value| value.map(str::to_owned));
        let row: Vec<_> = kept.into_iter().chain(scan).collect();
        let mut facts = BTreeMap::from([("folder libraries", vec![row])]);
        forget_the_last_folder_scan(&mut facts);
        facts
    };
    let restored = library("/books", None, None);
    assert_eq!(restored, library("/books", Some("12"), Some("folder_unavailable")));
    assert_ne!(restored, library("/other", None, None));
}

fn lived_in(server: &Server) {
    let (state, assets) = (server.state(), server.root.join("assets"));
    for migration in migrations() {
        Migrator::new(&state, &assets).target(&migration.version).run().unwrap();
        let db = Connection::open(state.join(DATABASE_FILE)).unwrap();
        db.pragma_update(None, "foreign_keys", true).unwrap();
        readers::write(&db, migration.version.as_str().parse().unwrap());
    }
    let db = Connection::open(state.join(DATABASE_FILE)).unwrap();
    let recent = "UPDATE speech_receipt SET started_at=unixepoch()-60, last_at=unixepoch()";
    db.execute(recent, []).unwrap();
}

pub(super) fn joined(server: &Server, name: &str) -> String {
    let invited = server.ask(
        "POST",
        "admin/account-invitations",
        Some(&server.owner),
        Some(&json!({"username": name})),
    );
    assert_eq!(invited.status, 200, "{}", invited.body);
    let joined = server.ask(
        "POST",
        "auth/enroll",
        None,
        Some(&json!({"username": name, "password": PASSWORD, "invitation": invited.body["code"]})),
    );
    assert!([200, 201].contains(&joined.status), "{}", joined.body);
    let set = joined
        .head
        .lines()
        .find_map(|line| line.split_once("wordperch-reader="));
    let value = set.unwrap().1.split(';').next().unwrap();
    format!("wordperch-reader={value}")
}

#[test]
fn a_copy_brings_everything_back_on_a_new_empty_server() {
    let bucket = Bucket::new();
    there_and_back(&bucket.details());
}

fn chosen_by_the_owner(mut facts: Facts) -> Facts {
    let seen_while_running = [
        ("plugins", 4),
        ("the folders the owner lets a plugin read", 4),
        ("folder libraries", 5),
    ];
    for (name, columns) in seen_while_running {
        for row in facts.get_mut(name).unwrap() {
            row.truncate(columns);
        }
    }
    facts
}

fn nothing_is_lost(before: Facts, mut after: Facts) {
    let already = before["recent plugin updates"].len();
    let put_back = after.get_mut("recent plugin updates").unwrap().split_off(already);
    assert!(
        put_back
            .iter()
            .any(|row| row.contains(&Some("wordperch-kavita".to_owned()))),
        "a plugin that was on is installed again: {put_back:?}"
    );
    let settings = after.get_mut("server settings").unwrap();
    let all = settings.len();
    settings.retain(|row| !row.contains(&Some("backups.storage_lost".to_owned())));
    assert_eq!(
        settings.len(),
        all - 1,
        "the new server knows that copying has to be set up again"
    );
    let (expected, after) = (
        restored::after_a_restore(chosen_by_the_owner(before)),
        chosen_by_the_owner(after),
    );
    let lost = expected.iter().filter(|(name, rows)| after.get(*name) != Some(rows));
    let lost: Vec<_> = lost.map(|(name, _)| *name).collect();
    assert_eq!(
        lost,
        ["block lists already seen"],
        "a new server asks its registries for these itself"
    );
}

pub(super) fn there_and_back(place: &Value) {
    let mut old = Server::begun(plugin::BUILT.into(), lived_in);
    old.adds_storage();
    joined(&old, "eve");
    let books = [BOOK, LATER_BOOK];
    for (id, book) in ["harbor-e", "night-e"].into_iter().zip(books) {
        let digest = old.keep_book(book);
        old.sql(&format!(
            "UPDATE reading_edition SET source_sha256='{digest}' WHERE id='{id}'; UPDATE folder_entry SET digest='{digest}' \
             WHERE id='entry-diary'"
        ));
    }
    let sealed = read_key(&old.root.join("key"))
        .unwrap()
        .encrypt(b"kept from the old server", SEALED_AS)
        .unwrap();
    old.sql(&format!(
        "INSERT INTO server_secret(name,ciphertext,updated_at) VALUES('synthetic',x'{}',1)",
        to_hex(&sealed)
    ));
    let key = old.copies_to(place);
    let storage = old.until_copied(1);
    assert_eq!(storage["problem"], Value::Null);
    old.stop();
    let before = old.facts();
    let empty = before.iter().filter(|(_, rows)| rows.is_empty());
    let empty: Vec<_> = empty.map(|(name, _)| *name).collect();
    assert_eq!(
        empty,
        ["push devices", "the language a device gets its notifications in"],
        "the server forgets the seeded ones as it starts"
    );

    let mut new = Server::empty();
    let search = json!({"storage": place, "recoveryKey": key.to_lowercase().replace('-', " ")});
    let found = new.told("POST", "/find", &search);
    assert_eq!(found.status, 200, "{}", found.body);
    let copies = found.body["copies"].as_array().unwrap();
    assert_eq!(copies.len(), 1);
    assert_eq!((&copies[0]["complete"], &copies[0]["books"]), (&json!(true), &json!(2)));
    let chosen = json!({"storage": place, "recoveryKey": key, "copy": copies[0]["copy"]});
    let begun = new.told("POST", "/restore", &chosen);
    assert_eq!(begun.status, 202, "{}", begun.body);
    assert_eq!(new.fetched(), Value::Null);
    assert_eq!(new.restored()["state"], "done");

    assert_eq!(
        read_key(&new.root.join("key"))
            .unwrap()
            .decrypt(&sealed, SEALED_AS)
            .unwrap(),
        b"kept from the old server"
    );
    nothing_is_lost(before, new.facts());
    for book in books {
        assert_eq!(fs::read(new.book(book)).unwrap(), book);
    }
    let signed_in = new.ask(
        "POST",
        "auth/wordperch",
        None,
        Some(&json!({"username": "eve", "password": PASSWORD})),
    );
    assert_eq!(signed_in.status, 200, "{}", signed_in.body);
    assert_eq!(
        new.storage(),
        Value::Null,
        "the new server doesn't copy until it is set up"
    );
    new.stop();
}
