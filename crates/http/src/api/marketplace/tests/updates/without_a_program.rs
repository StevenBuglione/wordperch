use wordperch_plugins_api::host::{KAVITA, S3_STORAGE, VOICE_SERVICE};

use super::*;

const PARTS: [(&str, &str); 3] = [
    (
        KAVITA,
        include_str!("../../../../../../../plugins/contract-fixtures/wordperch-kavita.json"),
    ),
    (
        S3_STORAGE,
        include_str!("../../../../../../../plugins/contract-fixtures/s3-storage.json"),
    ),
    (
        VOICE_SERVICE,
        include_str!("../../../../../../../plugins/contract-fixtures/wordperch-realtime.json"),
    ),
];

const OLDER: &str = "0.9.0";

struct Owner {
    server: Arc<Api<crate::Tested>>,
    cookie: String,
}

impl Owner {
    async fn ok(&self, verb: &str, path: &str, body: Value) -> Value {
        let (status, answer) = send(&self.server, verb, path, &self.cookie, body).await;
        assert!((200..300).contains(&status), "{verb} {path}: {status} {answer}");
        answer
    }

    async fn item(&self, id: &str) -> Value {
        let list = self.ok("GET", "admin/marketplace", Value::Null).await;
        let items = list["items"].as_array().unwrap();
        items.iter().find(|item| item["id"] == id).unwrap().clone()
    }

    async fn is_on(&self, id: &str, version: &Value) {
        let item = self.item(id).await;
        let expected = if version == OLDER { "UPDATE" } else { "INSTALLED" };
        assert_eq!((state(&item), &item["installed"]), (expected, version), "{item}");
        assert!(item["progress"].is_null() && item["program"].is_null(), "{item}");
    }

    async fn updates_goes_back_and_installs(&self, id: &str, manifest: &str) {
        let newest = serde_json::from_str::<Value>(manifest).unwrap()["version"].clone();
        let older = json!(OLDER);
        self.is_on(id, &older).await;
        let path = format!("admin/plugin-updates/plugin/{id}");
        let updates = self.ok("GET", "admin/plugin-updates", Value::Null).await;
        let rows = updates["available"].as_array().unwrap();
        let row = rows.iter().find(|row| row["id"] == id).unwrap();
        assert!(row["terms"].is_null() && row["to"] == newest, "{row}");

        let asked = json!({"version": row["to"], "permissions": row["permissions"], "allow": true});
        let done = self.ok("POST", &format!("{path}/update"), asked).await;
        let waits = |updates: &Value| {
            updates["available"]
                .as_array()
                .unwrap()
                .iter()
                .any(|row| row["id"] == id)
        };
        assert!(!waits(&done), "it is done at once: {done}");
        self.is_on(id, &newest).await;

        self.ok("POST", &format!("{path}/back"), Value::Null).await;
        self.is_on(id, &older).await;

        let market = format!("admin/marketplace/{id}");
        self.ok("DELETE", &format!("{market}?signIns=keep"), Value::Null).await;
        let item = self.item(id).await;
        assert_eq!(state(&item), "GET");
        let asked = json!({"version": item["version"], "permissions": item["permissions"]});
        self.ok("POST", &format!("{market}/get"), asked).await;
        self.is_on(id, &newest).await;
    }
}

fn with_older_parts() -> Home {
    let home = Home::new();
    for (id, manifest) in PARTS {
        from_an_older_release(&home, id, OLDER, manifest);
    }
    home
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_plugin_without_a_program_never_asks_the_ai_programs_for_anything() {
    let world = World::at(with_older_parts(), passing()).await;
    let owner = Owner {
        server: Arc::clone(&world.server),
        cookie: world.home.owner.clone(),
    };
    owner.item(KAVITA).await;
    let made = world.engine.created().len();
    let fetched = world.vendor.registry.requests().len();
    for (id, manifest) in PARTS {
        owner.updates_goes_back_and_installs(id, manifest).await;
    }
    assert_eq!(world.engine.created().len(), made, "nothing was prepared again");
    assert_eq!(world.vendor.registry.requests().len(), fetched);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_plugin_without_a_program_changes_on_a_server_that_runs_no_ai_programs() {
    let home = with_older_parts();
    let owner = Owner {
        server: home.server(Some(shelf()), None),
        cookie: home.owner.clone(),
    };
    for (id, manifest) in PARTS {
        owner.updates_goes_back_and_installs(id, manifest).await;
    }
}
