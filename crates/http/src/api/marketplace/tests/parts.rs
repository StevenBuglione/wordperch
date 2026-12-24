use rusqlite::params;
use wordperch_plugins_api::host::{KAVITA, S3_STORAGE, VOICE_SERVICE};
use wordperch_testkit::library::FakeKavita;
use wordperch_testkit::library::data::OWNER;

use super::*;

const PARTS: [&str; 3] = [KAVITA, S3_STORAGE, VOICE_SERVICE];
const SUMMER: &str = "me/lists/5";
const ONLINE: &str = r#"{"address":"ws://127.0.0.1:9/v1","model":"voice-1","voices":["Ada"],"certificate":null}"#;

struct House {
    home: Home,
    reader: String,
    kavita: FakeKavita,
}

impl House {
    fn using_all_three() -> Self {
        let home = Home::new();
        let kavita = FakeKavita::start().unwrap();
        let keyset = wordperch_crypto::tink::Keyset::generate().unwrap();
        let account = OWNER.id.to_string();
        let sealed = keyset
            .aead()
            .unwrap()
            .encrypt(
                OWNER.secret.as_bytes(),
                &wordperch_crypto::aad::kavita_key("c1", "r1", &account),
            )
            .unwrap();
        keyset.write_new(&home.state.path().join("key")).unwrap();
        let base = kavita.base().trim_end_matches('/').to_owned();
        let db = &home.db;
        db.execute(
            "INSERT INTO library_connection(id,generation,base_url) VALUES('c1',1,?)",
            [base],
        )
        .unwrap();
        db.execute("INSERT INTO library_active_source VALUES(1,'c1')", [])
            .unwrap();
        db.execute(
            "INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active)
             VALUES('r1','c1',?,'owner',?,1)",
            params![account, sealed],
        )
        .unwrap();
        let token = "r".repeat(43);
        db.execute(
            "INSERT INTO reader_session(verifier,reader_id,expiry) VALUES(?,'r1',99999999999)",
            [verifier(&token).as_slice()],
        )
        .unwrap();
        db.execute(
            "INSERT INTO server_setting(name,value) VALUES('voice.service',?)",
            [ONLINE],
        )
        .unwrap();
        db.execute_batch(
            "INSERT INTO server_secret(name,ciphertext,updated_at) VALUES('voice.key',x'0102',1);
             INSERT INTO backup_storage(singleton,address,bucket,region,key_id,secret,set_id,set_key)
                 VALUES(1,'https://s3.example.test','home','synthetic-1','SYNTHETIC',x'03',
                        'b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0',x'04');",
        )
        .unwrap();
        Self {
            home,
            reader: format!("wordperch-reader={token}"),
            kavita,
        }
    }

    async fn started(&self, stock: Option<PathBuf>) -> Arc<Api<crate::Tested>> {
        let mut server = Arc::try_unwrap(self.home.server(stock, None)).ok().unwrap();
        server.config.identity.allow_http = true;
        let server = Arc::new(server);
        assert!(server.plugin_market().await.is_some());
        server
    }

    fn kept(&self) -> Vec<String> {
        [
            "SELECT id || coalesce(generation,'') || coalesce(base_url,'') FROM library_connection ORDER BY id",
            "SELECT id || upstream_id || active || hex(key_ciphertext) FROM library_reader ORDER BY id",
            "SELECT name || value FROM server_setting WHERE name LIKE 'voice.%'",
            "SELECT name || hex(ciphertext) FROM server_secret",
            "SELECT address || bucket || region || key_id || hex(secret) || set_id || hex(set_key) FROM backup_storage",
        ]
        .iter()
        .flat_map(|query| {
            let mut rows = self.home.db.prepare(query).unwrap();
            let found = rows.query_map([], |row| row.get(0)).unwrap();
            found.map(Result::unwrap).collect::<Vec<String>>()
        })
        .collect()
    }

    async fn asks(&self, server: &Arc<Api<crate::Tested>>, verb: &str, path: &str) -> (u16, Value) {
        send(server, verb, path, &self.home.owner, Value::Null).await
    }

    async fn reads(&self, server: &Arc<Api<crate::Tested>>) -> (u16, Value) {
        send(server, "GET", SUMMER, &self.reader, Value::Null).await
    }

    async fn states(&self, server: &Arc<Api<crate::Tested>>) -> [String; 3] {
        let (_, list) = self.asks(server, "GET", "admin/marketplace").await;
        let items = list["items"].as_array().unwrap();
        PARTS.map(|id| {
            let item = items.iter().find(|item| item["id"] == id).unwrap();
            state(item).to_owned()
        })
    }

    async fn first_library(&self, server: &Arc<Api<crate::Tested>>) -> Value {
        let (_, list) = self.asks(server, "GET", "admin/libraries").await;
        let libraries = list["libraries"].as_array().unwrap();
        libraries.iter().find(|one| one["first"] == true).unwrap().clone()
    }
}

#[tokio::test]
async fn every_part_in_use_becomes_a_plugin_once_and_keeps_its_settings_and_keys() {
    let house = House::using_all_three();
    let kept = house.kept();
    assert_eq!(kept.len(), 6);
    let server = house.started(None).await;
    assert_eq!(server.plugin_host().await.unwrap().list().unwrap(), []);
    assert_eq!(house.kept(), kept, "a missing shelf loses nothing");

    let server = house.started(Some(shelf())).await;
    assert_eq!(house.states(&server).await, ["INSTALLED"; 3]);
    assert_eq!(house.kept(), kept);
    let (status, summer) = house.reads(&server).await;
    assert_eq!((status, &summer["title"]), (200, &json!("Summer")), "{summer}");
    let (_, voice) = house.asks(&server, "GET", "admin/voice").await;
    assert_eq!((&voice["plugin"], &voice["hasKey"]), (&Value::Null, &json!(true)));

    let again = house.started(Some(shelf())).await;
    assert_eq!(house.states(&again).await, ["INSTALLED"; 3]);
    for id in PARTS {
        let (status, _) = house
            .asks(&again, "DELETE", &format!("admin/marketplace/{id}?signIns=keep"))
            .await;
        assert!((200..300).contains(&status));
    }
    let later = house.started(Some(shelf())).await;
    assert_eq!(house.states(&later).await, ["GET"; 3], "a removed plugin stays removed");
    assert_eq!(
        house.kept(),
        kept,
        "removing one asks nothing about its settings and keeps them"
    );
}

#[tokio::test]
async fn a_part_nobody_uses_is_only_offered() {
    let home = Home::new();
    let server = home.server(Some(shelf()), None);
    let (_, list) = send(&server, "GET", "admin/marketplace", &home.owner, Value::Null).await;
    for id in PARTS {
        let items = list["items"].as_array().unwrap();
        let item = items.iter().find(|item| item["id"] == id).unwrap();
        assert_eq!(state(item), "GET");
        assert!(!item["sees"].as_array().unwrap().is_empty(), "{id} says what it sees");
    }
    let (_, backups) = send(&server, "GET", "admin/backups", &home.owner, Value::Null).await;
    assert_eq!(backups["storagePlugin"]["name"], "S3 storage");
    let details = json!({"address": "https://s3.example.test", "bucket": "home", "keyId": "A", "secret": "b"});
    let (status, refused) = send(&server, "PUT", "admin/backup-storage", &home.owner, details).await;
    assert_eq!((status, &refused["code"]), (422, &json!("storage_plugin_needed")));
    let library = json!({"origin": "https://kavita.example.test", "authKey": "0123456789abcdef"});
    let (status, refused) = send(&server, "POST", "admin/library", &home.owner, library).await;
    assert_eq!(
        (status, &refused["code"]),
        (409, &json!("library_plugin_off")),
        "{refused}"
    );
    let voice = json!({"address": "wss://voice.example.test/v1", "voices": []});
    let (status, refused) = send(&server, "PUT", "admin/voice", &home.owner, voice).await;
    assert_eq!(
        (status, &refused["code"]),
        (409, &json!("voice_plugin_needed")),
        "{refused}"
    );
}

#[tokio::test]
async fn a_library_whose_plugin_is_away_says_so_and_opens_again_once_it_is_back() {
    let house = House::using_all_three();
    let server = house.started(Some(shelf())).await;
    assert_eq!(house.first_library(&server).await["plugin"], Value::Null);
    let remove = format!("admin/marketplace/{KAVITA}?signIns=keep");
    let asked = json!({"version": "1.1.0", "permissions": ["library:provide", "library:write"]});
    for (away, verb, back) in [
        (
            format!("admin/plugins/{KAVITA}/disable"),
            "POST",
            format!("admin/plugins/{KAVITA}/enable"),
        ),
        (remove, "DELETE", format!("admin/marketplace/{KAVITA}/get")),
    ] {
        assert!(house.asks(&server, verb, &away).await.0 < 300);
        let library = house.first_library(&server).await;
        assert_eq!(library["plugin"]["name"], "Kavita");
        assert_eq!(library["state"], "unavailable");
        assert_eq!(library["location"], house.kavita.base().trim_end_matches('/'));
        let (status, refused) = house.reads(&server).await;
        assert_eq!(status, 503);
        assert_eq!(
            refused,
            json!({"code": "upstream_unavailable", "because": "library_plugin_off"}),
            "apps from before #349 say that the library is offline"
        );

        let (status, answer) = send(&server, "POST", &back, &house.home.owner, asked.clone()).await;
        assert!([200, 202].contains(&status), "{answer}");
        assert_eq!(house.first_library(&server).await["plugin"], Value::Null);
        assert_eq!(house.reads(&server).await.0, 200, "the account is still linked");
    }
}
