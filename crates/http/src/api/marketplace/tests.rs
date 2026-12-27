#[path = "../../../../testkit/tests/vendor/mod.rs"]
mod vendor;

mod every_kind;
mod flow;
mod parts;
mod removal;
pub(in crate::api) mod shelf;
mod trial;
mod updates;
mod upgrade;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use axum::body::{Body, to_bytes};
use axum::http::{Request, header};
use serde_json::{Value, json};
use tokio::sync::Semaphore;
use wordperch_agents::host::AgentHost;
use wordperch_agents::images::SmokeFn;
use wordperch_agents::sha256;
use wordperch_crypto::tokens::verifier;
use wordperch_plugins_api::market::ShelfSource;
use wordperch_store::now;
use wordperch_testkit::engine::FakeEngine;

use crate::api::Api;
use crate::api::served::tests::{api, migrated};
use vendor::{PROGRAM, Vendor};

const ORIGIN: &str = "https://reader.example.test";
const CLAUDE: &str = "wordperch-claude";
const CHATGPT: &str = "wordperch-codex";
const DOWNLOAD: &str = "/vendor/claude";

fn shelf() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../plugins")
        .join("shelf")
}

fn passing() -> SmokeFn {
    Arc::new(|_| Box::pin(async { Vec::new() }))
}

fn waiting_for(gate: &Arc<Semaphore>) -> SmokeFn {
    let gate = Arc::clone(gate);
    Arc::new(move |_| {
        let gate = Arc::clone(&gate);
        Box::pin(async move {
            gate.acquire().await.unwrap().forget();
            Vec::new()
        })
    })
}

struct Home {
    state: tempfile::TempDir,
    owner: String,
    db: rusqlite::Connection,
}

impl Home {
    fn new() -> Self {
        let state = tempfile::tempdir().unwrap();
        let db = migrated(state.path());
        let token = "a".repeat(43);
        db.execute("INSERT INTO installation VALUES(1,'installation','owner')", [])
            .unwrap();
        db.execute_batch(
            "INSERT INTO library_connection(id, generation, base_url) VALUES('shelf', NULL, 'folder:/srv/books');
             INSERT INTO library_member(connection_id,key,name,provider,position,enabled,owner_link,added_at)
                 VALUES('shelf', 'shelf', 'Shelf', 'folder', 1, 1, X'5E5E', 1700001600);",
        )
        .unwrap();
        db.execute(
            "INSERT INTO admin_session VALUES(?,?)",
            rusqlite::params![verifier(&token).as_slice(), now() + 3600],
        )
        .unwrap();
        Self {
            state,
            owner: format!("wordperch-owner={token}"),
            db,
        }
    }

    fn server(&self, stock: Option<PathBuf>, host: Option<Arc<AgentHost>>) -> Arc<Api<crate::Tested>> {
        self.offering(stock, host, &[])
    }

    fn offering(
        &self,
        stock: Option<PathBuf>,
        host: Option<Arc<AgentHost>>,
        turned_on: &[&str],
    ) -> Arc<Api<crate::Tested>> {
        let mut server = api(self.state.path(), true, None);
        server.config.origins.push(ORIGIN.to_owned());
        server.config.plugins.folder = self.state.path().join("plugins");
        server.config.plugins.shelf = ShelfSource {
            folder: stock,
            turned_on: turned_on.iter().map(|id| (*id).to_owned()).collect(),
        };
        if let Some(host) = host {
            server.agent_host = crate::api::agents::Agents::holding(host);
        }
        Arc::new(server)
    }
}

struct World {
    home: Home,
    server: Arc<Api<crate::Tested>>,
    vendor: Vendor,
    engine: FakeEngine,
    host: Arc<AgentHost>,
}

impl World {
    async fn new(smoke: SmokeFn) -> Self {
        Self::at(Home::new(), smoke).await
    }

    async fn at(home: Home, smoke: SmokeFn) -> Self {
        let recipes = vendor::open(home.state.path());
        Self::following(home, Vendor::start(), smoke, recipes).await
    }

    async fn reviewed() -> Self {
        let (home, vendor) = (Home::new(), Vendor::start());
        let recipes = vendor::open_reviewed(home.state.path(), &vendor);
        Self::following(home, vendor, passing(), recipes).await
    }

    async fn following(
        home: Home,
        vendor: Vendor,
        smoke: SmokeFn,
        recipes: wordperch_agents::recipes::book::Recipes,
    ) -> Self {
        vendor.publish("9.0.0", &sha256(PROGRAM));
        let (engine, host) = vendor::hosted_with(home.state.path(), &vendor, smoke, recipes).await;
        Self::hosting(home, vendor, engine, host)
    }

    async fn with_chatgpt() -> Self {
        let (home, vendor) = (Home::new(), Vendor::start());
        vendor.publish_chatgpt("9.0.0");
        let state = home.state.path();
        let (engine, host) = vendor::hosted_for("codex", state, &vendor, passing(), vendor::open(state)).await;
        Self::hosting(home, vendor, engine, host)
    }

    fn hosting(home: Home, vendor: Vendor, engine: FakeEngine, host: AgentHost) -> Self {
        let host = Arc::new(host);
        let server = home.server(Some(shelf()), Some(Arc::clone(&host)));
        Self {
            home,
            server,
            vendor,
            engine,
            host,
        }
    }

    async fn send(&self, verb: &str, path: &str, body: Value) -> (u16, Value) {
        send(&self.server, verb, path, &self.home.owner, body).await
    }

    async fn ok(&self, verb: &str, path: &str, body: Value) -> Value {
        let (status, answer) = self.send(verb, path, body).await;
        assert!((200..300).contains(&status), "{verb} {path}: {status} {answer}");
        answer
    }

    async fn item(&self, id: &str) -> Value {
        let list = self.ok("GET", "admin/marketplace", Value::Null).await;
        let items = list["items"].as_array().unwrap();
        items.iter().find(|item| item["id"] == id).unwrap().clone()
    }

    async fn item_in_spanish(&self, id: &str) -> Value {
        let sent = Request::builder()
            .uri("/api/v2/admin/marketplace")
            .header(header::COOKIE, &self.home.owner)
            .header(header::ACCEPT_LANGUAGE, "es")
            .body(Body::empty())
            .unwrap();
        let reply = Box::pin(self.server.serve(sent)).await.unwrap();
        let bytes = to_bytes(reply.into_body(), 1 << 20).await.unwrap();
        let list: Value = serde_json::from_slice(&bytes).unwrap();
        let items = list["items"].as_array().unwrap();
        items.iter().find(|item| item["id"] == id).unwrap().clone()
    }

    async fn asked(&self, id: &str) -> Value {
        let item = self.item(id).await;
        json!({
            "version": item["version"],
            "permissions": item["permissions"],
            "terms": item["program"]["terms"],
        })
    }

    async fn until(&self, id: &str, wanted: impl Fn(&Value) -> bool) -> Value {
        for _ in 0..600 {
            let item = self.item(id).await;
            if wanted(&item) {
                return item;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("{}", self.item(id).await);
    }

    async fn get(&self, id: &str) -> Value {
        let asked = self.asked(id).await;
        self.ok("POST", &format!("admin/marketplace/{id}/get"), asked).await
    }

    async fn reader(&self, name: &str) -> String {
        let password = "A barge drifts along the canal";
        let invited = self
            .ok("POST", "admin/account-invitations", json!({"username": name}))
            .await;
        let enroll = json!({"username": name, "password": password, "invitation": invited["code"]});
        let reply = reply(&self.server, "POST", "auth/enroll", "", enroll).await;
        assert_eq!(reply.status(), 200);
        let set = reply.headers().get(header::SET_COOKIE).unwrap().to_str().unwrap();
        set.split(';').next().unwrap().to_owned()
    }

    async fn offered(&self, cookie: &str) -> Vec<String> {
        let (status, answer) = send(&self.server, "GET", "me/ai", cookie, Value::Null).await;
        assert_eq!(status, 200, "{answer}");
        let connections = answer["connections"].as_array().unwrap();
        connections
            .iter()
            .map(|one| one["provider"].as_str().unwrap().to_owned())
            .collect()
    }
}

async fn reply(
    server: &Arc<Api<crate::Tested>>,
    verb: &str,
    path: &str,
    cookie: &str,
    body: Value,
) -> axum::response::Response {
    let sent = Request::builder()
        .method(verb)
        .uri(format!("/api/v2/{path}"))
        .header(header::ORIGIN, ORIGIN)
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::COOKIE, cookie)
        .body(Body::from(body.to_string()))
        .unwrap();
    Box::pin(server.serve(sent)).await.unwrap()
}

async fn send(server: &Arc<Api<crate::Tested>>, verb: &str, path: &str, cookie: &str, body: Value) -> (u16, Value) {
    let reply = reply(server, verb, path, cookie, body).await;
    let status = reply.status().as_u16();
    let bytes = to_bytes(reply.into_body(), 1 << 20).await.unwrap();
    (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

fn state(item: &Value) -> &str {
    item["state"].as_str().unwrap()
}

fn step<'a>(item: &'a Value, name: &str) -> &'a str {
    let steps = item["progress"]["steps"].as_array().unwrap();
    let step = steps.iter().find(|step| step["step"] == name).unwrap();
    step["state"].as_str().unwrap()
}
