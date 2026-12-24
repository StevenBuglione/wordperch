use wordperch_testkit::library::FakeKavita;
use wordperch_testkit::library::data::{OWNER, READER as ADA};
use wordperch_testkit::voice::{KEY, VoiceServer};

use super::elsewhere::{Bucket, joined};
use super::*;

mod fresh;

pub(super) const PARTS: [&str; 3] = ["s3-storage", "wordperch-kavita", "wordperch-realtime"];

pub(super) struct Lived {
    pub(super) server: Server,
    bucket: Bucket,
    kavita: FakeKavita,
    voice: Option<VoiceServer>,
    runtime: tokio::runtime::Runtime,
    pub(super) reader: String,
    recovery: String,
}

impl Lived {
    pub(super) fn on(older: &str) -> Self {
        Self::in_use(Server::begun(older.into(), |_| {}))
    }

    pub(super) fn in_use(server: Server) -> Self {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .unwrap();
        let (bucket, kavita) = (Bucket::new(), FakeKavita::start().unwrap());
        let recovery = server.copies_to(&bucket.details());
        server.until_copied(1);
        let library = json!({
            "provider": "kavita", "location": kavita.base().trim_end_matches('/'), "name": "Upstairs",
            "credential": OWNER.secret, "readerAccounts": true,
        });
        let added = server.ask("POST", "admin/libraries", Some(&server.owner), Some(&library));
        assert_eq!(added.status, 201, "{}", added.body);
        let reader = joined(&server, "ada");
        let lived = Self {
            server,
            bucket,
            kavita,
            voice: None,
            runtime,
            reader,
            recovery,
        };
        let id = lived.library()["id"].as_str().unwrap().to_owned();
        let account = format!("me/libraries/{}", id.trim_start_matches("member-"));
        let linked = lived.reads("PUT", &account, &json!({"secret": ADA.secret}));
        assert_eq!(linked.status, 200, "{}", linked.body);
        lived
    }

    pub(super) fn with_a_voice(mut self) -> Self {
        let voice = self.runtime.block_on(VoiceServer::realtime()).unwrap();
        let service = json!({"address": format!("ws://{}/v1", voice.address()), "key": KEY, "voices": []});
        let saved = self
            .server
            .ask("PUT", "admin/voice", Some(&self.server.owner), Some(&service));
        assert_eq!(saved.status, 200, "{}", saved.body);
        self.voice = Some(voice);
        self
    }

    fn reads(&self, method: &str, path: &str, body: &Value) -> Reply {
        self.server.ask(method, path, Some(&self.reader), Some(body))
    }

    pub(super) fn library(&self) -> Value {
        let list = self.server.as_owner("GET", "admin/libraries").body;
        let mut libraries = list["libraries"].as_array().unwrap().iter();
        libraries.find(|one| one["name"] == "Upstairs").unwrap().clone()
    }

    pub(super) fn books(&self) -> Vec<String> {
        let page = self.server.ask("GET", "books", Some(&self.reader), None).body;
        let books = page["books"].as_array().unwrap().iter();
        books.map(|book| book["id"].as_str().unwrap().to_owned()).collect()
    }

    pub(super) fn opens(&self, book: &str) -> Reply {
        self.reads("POST", &format!("books/{book}/prepare"), &json!({}))
    }

    fn states(&self) -> Vec<String> {
        let list = self.server.as_owner("GET", "admin/marketplace").body;
        let items = list["items"].as_array().unwrap();
        let state = |id: &&str| items.iter().find(|item| item["id"] == *id).unwrap()["state"].clone();
        PARTS
            .iter()
            .map(state)
            .map(|state| state.as_str().unwrap().to_owned())
            .collect()
    }

    pub(super) fn voice_answers(&self) {
        let tested = self
            .server
            .ask("POST", "admin/voice/test", Some(&self.server.owner), Some(&json!({})));
        assert_eq!(tested.status, 200, "{}", tested.body);
    }

    pub(super) fn kept(&self) -> Vec<String> {
        [
            "SELECT address || bucket || region || key_id || hex(secret) || set_id || hex(set_key) FROM backup_storage",
            "SELECT id || base_url FROM library_connection ORDER BY id",
            "SELECT handle || provider || hex(ciphertext) FROM reader_credential ORDER BY handle",
            "SELECT name || value FROM server_setting WHERE name LIKE 'voice.%' ORDER BY name",
            "SELECT name || hex(ciphertext) FROM server_secret ORDER BY name",
        ]
        .iter()
        .flat_map(|sql| self.server.list(sql))
        .collect()
    }

    fn removes(&self, id: &str) {
        let removed = self
            .server
            .as_owner("DELETE", &format!("admin/marketplace/{id}?signIns=keep"));
        assert!((200..300).contains(&removed.status), "{}", removed.body);
    }
}

#[test]
#[ignore = "WORDPERCH_OLDER_SERVER names a server from before #349, and the content helper is beside both"]
fn an_older_server_that_used_all_three_keeps_working() {
    let older = std::env::var("WORDPERCH_OLDER_SERVER").unwrap();
    let mut lived = Lived::on(&older).with_a_voice();
    lived.server.until("the books are listed", || lived.books().len() > 2);
    let (books, kept) = (lived.books(), lived.kept());
    let opened = lived.opens(&books[0]);
    assert_eq!(opened.status, 200, "{}", opened.body);

    lived.server.stop();
    lived.server.program = plugin::BUILT.into();
    lived.server.start();
    assert_eq!(lived.states(), ["INSTALLED"; 3]);
    assert_eq!((lived.books(), lived.kept()), (books.clone(), kept.clone()));
    assert_eq!(lived.library()["plugin"], Value::Null);
    let second = lived.opens(&books[1]);
    assert_eq!(
        second.status, 200,
        "a book is fetched through the plugin: {}",
        second.body
    );
    lived.voice_answers();
    lived.server.copy_now();
    assert_eq!(lived.server.until_copied(2)["problem"], Value::Null);
    let copies = lived.server.found(&lived.bucket.details(), &lived.recovery);
    assert_eq!(copies.as_array().unwrap().len(), 2);

    lived.server.stop();
    lived.server.start();
    assert_eq!(
        (lived.states(), lived.kept()),
        (vec!["INSTALLED".to_owned(); 3], kept.clone())
    );
    for id in PARTS {
        lived.removes(id);
    }
    lived.server.stop();
    lived.server.start();
    assert_eq!((lived.states(), lived.kept()), (vec!["GET".to_owned(); 3], kept));
    assert_eq!(lived.library()["plugin"]["name"], "Kavita");
    assert_eq!(lived.library()["location"], lived.kavita.base().trim_end_matches('/'));
}

#[test]
#[ignore = "WORDPERCH_OLDER_SERVER names a server from before #349"]
fn an_older_server_that_used_none_is_only_offered_them() {
    let older = std::env::var("WORDPERCH_OLDER_SERVER").unwrap();
    let mut server = Server::begun(older.into(), |_| {});
    server.stop();
    server.program = plugin::BUILT.into();
    server.start();
    let list = server.as_owner("GET", "admin/plugins").body;
    assert_eq!(list["plugins"], json!([]));
}
