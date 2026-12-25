use wordperch_plugins::package;

use super::upgraded::{Lived, PARTS};
use super::*;

const OLDER: &str = "0.9.0";

fn shipped(id: &str) -> (Vec<u8>, Value) {
    let file = plugin::shelf().join(format!("{id}.wasm"));
    let snapshot = plugin::shelf()
        .with_file_name("contract-fixtures")
        .join(format!("{id}.json"));
    let manifest = fs::read(snapshot).unwrap();
    (fs::read(file).unwrap(), serde_json::from_slice(&manifest).unwrap())
}

impl Server {
    fn had_an_older(&self, id: &str) {
        let (bytes, mut manifest) = shipped(id);
        manifest["version"] = json!(OLDER);
        let older = package::with_manifest(&bytes, &manifest.to_string());
        let mut placed = fs::File::create(self.state().join("plugins").join(format!("{id}.wasm"))).unwrap();
        placed.write_all(&older).unwrap();
        placed.set_modified(std::time::UNIX_EPOCH).unwrap();
        let digest = package::sha256(&older);
        self.sql(&format!(
            "UPDATE plugin_installation SET reviewed_sha256='{digest}',
               settings_json=CASE WHEN json_extract(settings_json,'$.providerDigest') IS NULL THEN settings_json
                 ELSE json_set(settings_json,'$.providerDigest','{digest}') END
             WHERE id='{id}'"
        ));
    }

    fn versions(&self) -> Vec<Value> {
        PARTS.iter().map(|id| self.plugin(id)["installed"].clone()).collect()
    }

    fn update(&self, id: &str) -> Value {
        let updates = self.as_owner("GET", "admin/plugin-updates").body;
        let mut available = updates["available"].as_array().unwrap().iter();
        available.find(|one| one["id"] == id).unwrap().clone()
    }

    fn updates(&self, id: &str) {
        let update = self.update(id);
        assert_eq!(
            (&update["from"], &update["asks"]),
            (&json!(OLDER), &json!([])),
            "{update}"
        );
        let asked = json!({"version": update["to"], "permissions": update["permissions"]});
        let path = format!("admin/plugin-updates/plugin/{id}/update");
        let updated = self.ask("POST", &path, Some(&self.owner), Some(&asked));
        assert!((200..300).contains(&updated.status), "{}", updated.body);
    }

    fn goes_back(&self, id: &str) {
        let back = self.as_owner("POST", &format!("admin/plugin-updates/plugin/{id}/back"));
        assert_eq!(back.status, 200, "{}", back.body);
        let last = &back.body["recent"][0];
        assert_eq!(
            (&last["id"], &last["how"], &last["to"]),
            (&json!(id), &json!("WENT_BACK"), &json!(OLDER))
        );
        assert_eq!(
            self.update(id)["rejected"],
            true,
            "the version left behind waits for the owner"
        );
    }
}

impl Lived {
    fn works(&self) {
        assert_eq!(self.library()["plugin"], Value::Null);
        self.voice_answers();
        self.server.copies_one_more();
    }

    fn fetches(&self, book: &str) {
        let opened = self.opens(book);
        assert_eq!(opened.status, 200, "the library answers: {}", opened.body);
    }
}

#[test]
fn storage_kavita_and_the_voice_service_update_and_go_back_and_keep_working() {
    let server = Server::begun(plugin::BUILT.into(), |_| {});
    for id in PARTS {
        server.adds(id);
    }
    let mut lived = Lived::in_use(server).with_a_voice();
    lived.server.until("the books are listed", || lived.books().len() > 2);
    let (books, kept) = (lived.books(), lived.kept());
    lived.server.stop();
    for id in PARTS {
        lived.server.had_an_older(id);
    }
    lived.server.start();
    assert_eq!(lived.server.versions(), [OLDER; 3]);
    lived.works();

    for id in PARTS {
        lived.server.updates(id);
    }
    let shelved = PARTS.map(|id| lived.server.plugin(id)["version"].clone());
    assert!(shelved.iter().all(|version| version != OLDER));
    assert_eq!(lived.server.versions(), shelved);
    assert_eq!((lived.books(), lived.kept()), (books.clone(), kept.clone()));
    lived.fetches(&books[0]);
    lived.works();

    for id in PARTS {
        lived.server.goes_back(id);
    }
    assert_eq!(lived.server.versions(), [OLDER; 3]);
    assert_eq!((lived.books(), lived.kept()), (books.clone(), kept.clone()));
    lived.fetches(&books[1]);
    lived.works();

    lived.server.stop();
    lived.server.start();
    assert_eq!(lived.server.versions(), [OLDER; 3], "a start changes no version");
    assert_eq!((lived.books(), lived.kept()), (books.clone(), kept));
    lived.fetches(&books[2]);
    lived.works();
}
