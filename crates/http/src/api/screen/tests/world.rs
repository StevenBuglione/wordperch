use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use axum::body::Body;
use axum::http::{Request, header};
use axum::response::Response;
use rusqlite::{Connection, params};
use serde_json::{Value, json};
use wordperch_content::helper::{Helper, Limits};
use wordperch_plugins_api::host::PluginVideo;
use wordperch_testkit::library::FakeKavita;
use wordperch_testkit::library::data::{OWNER, READER, RESTRICTED, SECTIONS};

use super::super::index;
use crate::Tested;
use crate::api::Api;
use crate::api::plugins::with_drafts;
use crate::api::served::tests::{api, migrated};

pub(super) const BOOK: &str = "work-lantern";
pub(super) const ANN: &str = "ann";
pub(super) const BOB: &str = "bob";
pub(super) const KIT: &str = "kit";
pub(super) const TV: &str = "tv";
pub(super) const FILES: &str = "hello-video";
pub(super) const TRAILER: &[u8] = b"a drawn trailer, one frame after another";
const ORIGIN: &str = "https://books.test";
const READS: &str = r#"#!/bin/sh
read -r asked
case $asked in *film-read*) ;; *) exit 1 ;; esac
films=
while case $asked in */proc/*) true ;; *) false ;; esac; do
  asked=${asked#*/proc/}
  films="$films${films:+,}{\"duration_ms\":6000,\"picture\":\"avc1.640028\",\"width\":96,\"height\":54,\"sounds\":[\"mp4a.40.2\"],\"marks\":[{\"start_ms\":0,\"title\":\"The Crossing\"},{\"start_ms\":4500,\"title\":null}]}"
done
printf '{"status":"done","result":{"kind":"films","films":[%s]}}' "$films"
"#;
const PATIENCE: Duration = Duration::from_secs(60);

pub(super) struct World {
    pub(super) api: Arc<Api<Tested>>,
    pub(super) db: Connection,
    _kavita: FakeKavita,
    _state: tempfile::TempDir,
}

fn token(who: &str) -> String {
    who.get(..1).unwrap().repeat(43)
}

fn seed(db: &Connection, base: &str, keys: [(&str, i64, Vec<u8>); 3]) {
    db.execute_batch(&format!(
        "INSERT INTO installation VALUES(1,'installation','owner');
         INSERT INTO library_connection(id,generation,base_url) VALUES('c1',1,'{base}');
         INSERT INTO library_active_source VALUES(1,'c1');
         INSERT INTO library_series(id) VALUES('{BOOK}');
         INSERT INTO library_copy VALUES('{BOOK}','{BOOK}','c1','10','101','origin',0,NULL);
         INSERT INTO catalog_series(connection_id,upstream_id,library_id,name,sort_name,added_at,changed_at,book_count,seen)
         VALUES('c1','10','{}','The Lantern','the lantern','2026-04-01','2026-04-01',1,1);
         INSERT INTO catalog_book(connection_id,upstream_series,upstream_chapter,copy_id,book_id,position,title,sort_title,
             added_at) VALUES('c1','10','101','{BOOK}','{BOOK}',0,'The Lantern','the lantern','2026-04-01');",
        SECTIONS[0].id
    ))
    .unwrap();
    let verifier = |who: &str| wordperch_crypto::tokens::verifier(&token(who));
    for (id, upstream, key) in keys {
        db.execute(
            "INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES(?1,'c1',?2,?1,?3,1)",
            params![id, upstream, key],
        )
        .unwrap();
        db.execute(
            "INSERT INTO reader_session(verifier,reader_id,expiry) VALUES(?,?,99999999999)",
            params![verifier(id).as_slice(), id],
        )
        .unwrap();
        db.execute(
            "INSERT INTO catalog_sync(principal_id,connection_id,started_at,finished_at,series_total,series_done)
             VALUES(?,'c1',4000000000,4000000000,1,1)",
            [id],
        )
        .unwrap();
    }
    db.execute(
        "INSERT INTO display_device(id,principal_id,name,verifier,expires_at,last_active_at)
         VALUES('00000000-0000-4000-8000-000000000001',?1,'Living room',?2,99999999999,5)",
        params![ANN, verifier(TV).as_slice()],
    )
    .unwrap();
    db.execute("INSERT INTO admin_account(principal_id,linked_at) VALUES(?,1)", [ANN])
        .unwrap();
    for (query, who) in [
        ("INSERT INTO admin_trusted_device(verifier,trusted_at) VALUES(?,1)", ANN),
        ("INSERT INTO admin_session VALUES(?,99999999999)", "owner"),
    ] {
        db.execute(query, [verifier(who).as_slice()]).unwrap();
    }
    db.execute(
        "INSERT INTO admin_session_device VALUES(?,?)",
        [verifier("owner").as_slice(), verifier(ANN).as_slice()],
    )
    .unwrap();
}

async fn until_read(api: &Arc<Api<Tested>>, plugin: &PluginVideo) {
    while index::look(Arc::clone(api), plugin.clone()).await.is_err() {
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

impl World {
    pub(super) async fn new() -> Self {
        let state = tempfile::tempdir().unwrap();
        let db = migrated(state.path());
        let kavita = FakeKavita::start().unwrap();
        let mut server = api(state.path(), true, None);
        let key = server.aead().unwrap();
        let sealed = |id: &str, upstream: i64, secret: &str| {
            let aad = wordperch_crypto::aad::kavita_key("c1", id, &upstream.to_string());
            key.encrypt(secret.as_bytes(), &aad).unwrap()
        };
        let (ann, bob, kit) = (i64::from(READER.id), i64::from(OWNER.id), i64::from(RESTRICTED.id));
        let keys = [
            (ANN, ann, sealed(ANN, ann, READER.secret)),
            (BOB, bob, sealed(BOB, bob, OWNER.secret)),
            (KIT, kit, sealed(KIT, kit, RESTRICTED.secret)),
        ];
        seed(&db, kavita.base().trim_end_matches('/'), keys);
        server.config.identity.allow_http = true;
        let program = state.path().join("reads");
        std::fs::write(&program, READS).unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        server.prepare.helper = Some(Helper::new(program, Limits::default()));
        server.config.plugins.folder = state.path().join("plugins");
        server.config.origins = vec![ORIGIN.to_owned()];
        let api = Arc::new(server);
        Box::pin(with_drafts(&api)).await;
        Self {
            api,
            db,
            _kavita: kavita,
            _state: state,
        }
    }

    pub(super) async fn with_films() -> Self {
        Self::having(&[
            ("Tide (2020).mp4", b"a drawn film"),
            ("Tide (2020)-trailer.mp4", TRAILER),
        ])
        .await
    }

    pub(super) async fn having(files: &[(&str, &[u8])]) -> Self {
        let world = Box::pin(Self::new()).await;
        for (name, bytes) in files {
            world.put(name, bytes);
        }
        world.install().await;
        world.choose().await;
        world.look().await;
        world
    }

    pub(super) fn films(&self) -> PathBuf {
        self.api.config.shared.join("Films")
    }

    pub(super) fn put(&self, name: &str, bytes: &[u8]) {
        std::fs::create_dir_all(self.films()).unwrap();
        std::fs::write(self.films().join(name), bytes).unwrap();
    }

    pub(super) async fn install(&self) {
        self.install_from(FILES, "samples/hello-video/hello-video.wasm").await;
    }

    pub(super) async fn install_from(&self, id: &str, package: &str) {
        let package = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../plugins")
            .join(package);
        let host = self.api.plugin_host().await.unwrap();
        host.set_developer(true).await.unwrap();
        host.install(std::fs::read(package).unwrap().into()).await.unwrap();
        let asked = ["folders:read".to_owned(), "storage".to_owned()];
        host.approve(id, &asked).await.unwrap();
    }

    pub(super) async fn choose(&self) -> Value {
        let folder = json!({"directory": "Films"});
        self.ok(ANN, "POST", &format!("admin/plugins/{FILES}/folders"), &folder)
            .await
    }

    pub(super) async fn look(&self) {
        let there = std::fs::read_dir(self.films()).unwrap().count();
        let path = format!("admin/plugins/{FILES}/folders");
        let done = async {
            while self.get(ANN, &path).await["folders"][0]["ready"] != json!(there) {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        };
        tokio::time::timeout(PATIENCE, done).await.unwrap();
        self.index().await;
    }

    pub(super) async fn index(&self) {
        for (_, plugin) in index::plugins(&self.api, true).await.ok().unwrap() {
            let read = until_read(&self.api, &plugin);
            tokio::time::timeout(PATIENCE, read).await.unwrap();
        }
    }

    pub(super) async fn reply(
        &self,
        who: &str,
        verb: &str,
        path: &str,
        body: &Value,
        headers: &[(&str, &str)],
    ) -> Response {
        let cookies = match who {
            ANN => format!("wordperch-reader={}; wordperch-owner={}", token(ANN), token("owner")),
            TV => format!("wordperch-display={}", token(TV)),
            "" => String::new(),
            _ => format!("wordperch-reader={}", token(who)),
        };
        let mut request = Request::builder()
            .method(verb)
            .uri(format!("/api/v2/{path}"))
            .header(header::ORIGIN, ORIGIN)
            .header(header::CONTENT_TYPE, "application/json");
        if !cookies.is_empty() {
            request = request.header(header::COOKIE, cookies);
        }
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        let body = if body.is_null() {
            Body::empty()
        } else {
            Body::from(body.to_string())
        };
        Box::pin(self.api.serve(request.body(body).unwrap())).await.unwrap()
    }

    pub(super) async fn send(&self, who: &str, verb: &str, path: &str, body: &Value) -> (u16, Value) {
        let reply = self.reply(who, verb, path, body, &[]).await;
        let status = reply.status().as_u16();
        let bytes = axum::body::to_bytes(reply.into_body(), usize::MAX).await.unwrap();
        (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
    }

    pub(super) async fn ok(&self, who: &str, verb: &str, path: &str, body: &Value) -> Value {
        let (status, answer) = self.send(who, verb, path, body).await;
        assert!((200..300).contains(&status), "{verb} {path}: {status} {answer}");
        answer
    }

    pub(super) async fn get(&self, who: &str, path: &str) -> Value {
        self.ok(who, "GET", path, &Value::Null).await
    }

    pub(super) async fn refused(&self, who: &str, verb: &str, path: &str, body: &Value) -> (u16, String) {
        let (status, answer) = self.send(who, verb, path, body).await;
        (status, answer["code"].as_str().unwrap_or_default().to_owned())
    }
}
