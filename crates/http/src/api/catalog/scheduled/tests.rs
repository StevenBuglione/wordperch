use std::fs;
use std::sync::Arc;

use serde_json::{Value, json};
use wordperch_crypto::aad::kavita_key;
use wordperch_folders_api::Folders as _;
use wordperch_library_api::members::Members as _;
use wordperch_store::now;
use wordperch_testkit::apns::Apple;
use wordperch_testkit::book;
use wordperch_testkit::library::FakeKavita;
use wordperch_testkit::library::data::Account;

use crate::api::signed_in::tests::{From, House};
use crate::{Services, Tested};

mod agents;
mod automations;
mod household;
mod left;
mod lending;
mod opening;
mod reopening;
mod taken;

const PHONE: From<'static> = From::App("phone", "Phone");
const RELAY_TOKEN: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

pub(in crate::api) struct Shelves {
    pub(in crate::api) house: House,
    pub(in crate::api) relay: Apple,
}

impl Shelves {
    pub(in crate::api) fn new() -> Self {
        Self::reaching(|_| ()).0
    }

    pub(in crate::api) fn reaching<K>(connect: impl FnOnce(&mut House) -> K) -> (Self, K) {
        let mut house = House::new();
        let connected = connect(&mut house);
        let relay = Apple::start().unwrap();
        let config = &mut Arc::get_mut(&mut house.server).unwrap().config;
        config.push.relay = Some(relay.base());
        config.push.relay_secret = Some("relay".into());
        config.automation.export_root = Some(config.state.join("exports"));
        (Self { house, relay }, connected)
    }

    pub(in crate::api) fn library(&self, name: &str, title: &str, owner: Option<&str>) -> String {
        let about = format!("<dc:title>{title}</dc:title><dc:creator>Mara Ellison</dc:creator>");
        let words = format!("The lamp of {title} is lit at dusk. ").repeat(40);
        self.shelved(name, &book::epub(&about, &words), owner)
    }

    pub(in crate::api) fn shelved(&self, name: &str, file: &[u8], owner: Option<&str>) -> String {
        let store = self.house.server.store().unwrap();
        let files = self.house.server.library_files();
        let folder = files.root.join(name);
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("book.epub"), file).unwrap();
        let id = store
            .write(|tx| {
                let id = <Tested as Services>::LibraryMembers::register(tx, name, name, "folder", now())?;
                <Tested as Services>::Folders::connect(tx, files.job(&id), name, false)?;
                Ok::<_, wordperch_store::Error>(id)
            })
            .unwrap();
        let scanned = <Tested as Services>::Folders::scan(&store, files.job(&id), 10, now()).unwrap();
        assert_eq!(scanned.indexed, 1, "{name}");
        if let Some(owner) = owner {
            self.change(
                "UPDATE library_member SET provider='added' WHERE connection_id=?",
                [&id],
            );
            self.change(
                "INSERT INTO added_library(connection_id,owner_id,shared) VALUES(?,?,0)",
                [id.as_str(), owner],
            );
        }
        id
    }

    pub(in crate::api) fn keeps_the_file_of(&self, name: &str, library: &str) {
        let digest: String = self
            .house
            .db
            .query_row(
                "SELECT digest FROM folder_entry WHERE connection_id=?",
                [library],
                |row| row.get(0),
            )
            .unwrap();
        let files = self.house.server.library_files();
        fs::create_dir_all(&files.originals).unwrap();
        let kept = files.originals.join(format!("{digest}.epub"));
        fs::copy(files.root.join(name).join("book.epub"), kept).unwrap();
    }

    pub(in crate::api) async fn enroll(&self, name: &str) -> String {
        self.house.enroll(name, PHONE).await
    }

    pub(in crate::api) fn id(&self, name: &str) -> String {
        self.house
            .db
            .query_row(
                "SELECT principal_id FROM reader_account WHERE username=?",
                [name],
                |row| row.get(0),
            )
            .unwrap()
    }

    pub(in crate::api) async fn phone(&self, name: &str, cookie: &str) {
        let phone = json!({ "name": "Phone", "transport": "relay", "endpoint": RELAY_TOKEN, "form": "phone" });
        let saved = self
            .house
            .call("PUT", &format!("me/push/phone-of-{name}"), cookie, phone)
            .await;
        assert_eq!(saved.status, 204, "{}", saved.body);
        self.house
            .db
            .execute("UPDATE push_device SET pushed_through=0", [])
            .unwrap();
        for (setting, value) in [("notify.newBooks", "phone"), ("notify.quiet", "off")] {
            self.house
                .db
                .execute(
                    "INSERT INTO reader_preference(principal_id,name,value,updated_at) VALUES(?,?,?,1)",
                    [self.id(name).as_str(), setting, value],
                )
                .unwrap();
        }
    }

    pub(in crate::api) fn phones(&self) -> i64 {
        self.house.count("SELECT count(*) FROM push_device")
    }

    pub(in crate::api) async fn books(&self, cookie: &str) -> Vec<(String, String)> {
        let reply = self.house.call("GET", "books", cookie, Value::Null).await;
        assert_eq!(reply.status, 200, "{}", reply.body);
        let text = |book: &Value, name: &str| book[name].as_str().unwrap().to_owned();
        let books = reply.body["books"].as_array().unwrap();
        books
            .iter()
            .map(|book| (text(book, "title"), text(book, "id")))
            .collect()
    }

    pub(in crate::api) fn change(&self, sql: &str, args: impl rusqlite::Params) {
        self.house.db.execute(sql, args).unwrap();
    }

    pub(in crate::api) fn only_sees(&self, name: &str, libraries: &[&str]) {
        self.change(
            "INSERT INTO reader_permission(principal_id,libraries,updated_at) VALUES(?,?,1)
             ON CONFLICT(principal_id) DO UPDATE SET libraries=excluded.libraries",
            [self.id(name), json!(libraries).to_string()],
        );
    }

    pub(in crate::api) fn turn_off(&self, name: &str) {
        let id = self.id(name);
        self.change("UPDATE library_reader SET active=0 WHERE id=?", [&id]);
        self.change("DELETE FROM reader_account WHERE principal_id=?", [&id]);
    }

    pub(in crate::api) fn main_library(&self, name: &str, kavita: &FakeKavita, theirs: &Account) {
        self.change(
            "INSERT OR IGNORE INTO library_connection(id,base_url) VALUES('c1',?)",
            [kavita.base().trim_end_matches('/')],
        );
        self.change("INSERT OR IGNORE INTO library_active_source VALUES(1,'c1')", []);
        let (id, upstream) = (self.id(name), theirs.id.to_string());
        let aead = self.house.server.aead().unwrap();
        let sealed = aead
            .encrypt(theirs.secret.as_bytes(), &kavita_key("c1", &id, &upstream))
            .unwrap();
        self.change(
            "UPDATE library_reader SET connection_id='c1',upstream_id=?,key_ciphertext=?,key_in_vault=0 WHERE id=?",
            rusqlite::params![upstream, sealed, id],
        );
    }

    pub(in crate::api) fn rate(&self, title: &str, rating: i64) {
        let rated = self
            .house
            .db
            .execute(
                "UPDATE catalog_book SET age_rating=? WHERE title=?",
                rusqlite::params![rating, title],
            )
            .unwrap();
        assert_eq!(rated, 1, "{title}");
    }
}
