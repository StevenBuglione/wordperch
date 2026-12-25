use std::path::Path;
use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, header};
use axum::response::Response;
use rusqlite::{Connection, params};
use serde_json::{Value, json};
use wordperch_testkit::library::FakeKavita;
use wordperch_testkit::library::data::{OWNER, READER};
use wordperch_testkit::music::{KEY, MusicService};

use crate::Tested;
use crate::api::Api;
use crate::api::served::tests::{api, migrated};

pub(super) const BOOK: &str = "work-lantern";
pub(super) const ANN: &str = "ann";
pub(super) const BOB: &str = "bob";
pub(super) const TV: &str = "tv";
pub(super) const FILES: &str = "wordperch-music-files";
const ORIGIN: &str = "https://books.test";

pub(super) struct World {
    pub(super) api: Arc<Api<Tested>>,
    pub(super) service: MusicService,
    _kavita: FakeKavita,
    _state: tempfile::TempDir,
}

fn token(who: &str) -> String {
    who.get(..1).unwrap().repeat(43)
}

fn seed(db: &Connection, base: &str, keys: [(&str, i64, Vec<u8>); 2]) {
    db.execute_batch(&format!(
        "INSERT INTO installation VALUES(1,'installation','owner');
         INSERT INTO library_connection(id,generation,base_url) VALUES('c1',1,'{base}');
         INSERT INTO library_active_source VALUES(1,'c1');
         INSERT INTO library_series(id) VALUES('{BOOK}');
         INSERT INTO library_copy VALUES('{BOOK}','{BOOK}','c1','10','101','origin',0,NULL);
         INSERT INTO reading_edition(id,series_id,source_sha256,text_version) VALUES('e1','{BOOK}','s','v');
         INSERT INTO reading_resource VALUES('e1','one','One.','x'),('e1','two','Two.','x'),('e1','three','Three.','x');"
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
    }
    db.execute(
        "INSERT INTO display_device(id,principal_id,name,verifier,expires_at,last_active_at)
         VALUES('00000000-0000-4000-8000-000000000001',?1,'Living room',?2,99999999999,5)",
        params![ANN, verifier(TV).as_slice()],
    )
    .unwrap();
    db.execute(
        "INSERT INTO admin_session VALUES(?,99999999999)",
        [verifier("owner").as_slice()],
    )
    .unwrap();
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
        let (ann, bob) = (i64::from(READER.id), i64::from(OWNER.id));
        let keys = [
            (ANN, ann, sealed(ANN, ann, READER.secret)),
            (BOB, bob, sealed(BOB, bob, OWNER.secret)),
        ];
        seed(&db, kavita.base().trim_end_matches('/'), keys);
        server.config.identity.allow_http = true;
        server.config.plugins.folder = state.path().join("plugins");
        server.config.origins = vec![ORIGIN.to_owned()];
        Self {
            api: Arc::new(server),
            service: MusicService::start().await.unwrap(),
            _kavita: kavita,
            _state: state,
        }
    }

    pub(super) async fn with(sample: &str, readers: &[&str]) -> Self {
        let world = Self::new().await;
        Box::pin(world.install(sample)).await;
        let path = format!("admin/music/sources/{sample}/readers");
        world.ok("owner", "PUT", &path, &json!({"readers": readers})).await;
        world
    }

    pub(super) async fn install(&self, sample: &str) {
        let package = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../plugins/samples")
            .join(format!("{sample}/{sample}.wasm"));
        let host = self.api.plugin_host().await.unwrap();
        host.set_developer(true).await.unwrap();
        host.install(std::fs::read(package).unwrap().into()).await.unwrap();
        let settings = [
            (
                wordperch_plugins::SERVICE_ADDRESS.to_owned(),
                self.service.address().to_owned(),
            ),
            (wordperch_plugins::SERVICE_KEY.to_owned(), KEY.to_owned()),
        ];
        host.configure(sample, &settings).await.unwrap();
        host.approve(sample, &["network:service".to_owned()]).await.unwrap();
    }

    pub(super) async fn with_files() -> Self {
        let world = Self::new().await;
        let package =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins/music-files/wordperch-music-files.wasm");
        let host = world.api.plugin_host().await.unwrap();
        host.set_developer(true).await.unwrap();
        host.install(std::fs::read(package).unwrap().into()).await.unwrap();
        let asked = ["folders:read".to_owned(), "storage".to_owned()];
        host.approve(FILES, &asked).await.unwrap();
        world
    }

    async fn ask(
        &self,
        who: &str,
        verb: &str,
        path: &str,
        body: &Value,
        range: &[(&str, &str)],
    ) -> Result<Response, Request<Body>> {
        let cookie = match who {
            "owner" => "wordperch-owner",
            TV => "wordperch-display",
            _ => "wordperch-reader",
        };
        let mut request = Request::builder()
            .method(verb)
            .uri(format!("/api/v2/{path}"))
            .header(header::ORIGIN, ORIGIN)
            .header(header::CONTENT_TYPE, "application/json");
        if !who.is_empty() {
            request = request.header(header::COOKIE, format!("{cookie}={}", token(who)));
        }
        for (name, value) in range {
            request = request.header(*name, *value);
        }
        let body = if body.is_null() {
            Body::empty()
        } else {
            Body::from(body.to_string())
        };
        Box::pin(self.api.serve(request.body(body).unwrap())).await
    }

    pub(super) async fn reply(
        &self,
        who: &str,
        verb: &str,
        path: &str,
        body: &Value,
        range: &[(&str, &str)],
    ) -> Response {
        self.ask(who, verb, path, body, range).await.unwrap()
    }

    pub(super) async fn offers(&self, who: &str, verb: &str, path: &str) -> bool {
        self.ask(who, verb, path, &Value::Null, &[])
            .await
            .is_ok_and(|reply| ![404, 405].contains(&reply.status().as_u16()))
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

    pub(super) async fn first(&self, source: &str, view: &str) -> String {
        let page = self.get(ANN, &format!("me/music/{source}/items?view={view}")).await;
        page["items"][0]["id"].as_str().unwrap().to_owned()
    }
}
